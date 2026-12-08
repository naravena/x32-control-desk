use crate::{
    codec,
    state::{Control, Error, Parameter, Setting, State, Target},
};
use serde::{Deserialize, Serialize};
use std::{net::SocketAddr, time::Duration};
use tokio::{
    net::UdpSocket,
    sync::{mpsc, oneshot, watch},
    time::{Instant, interval},
};
fn fresh_id() -> Result<String, Error> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|_| Error::Unknown)?;
    Ok(u64::from_le_bytes(bytes).to_string())
}
type MeterMap = std::collections::BTreeMap<u16, Vec<u8>>;
struct RuntimeChannels {
    actions: mpsc::Receiver<Action>,
    fx_actions: mpsc::Receiver<FxAction>,
    show_requests: mpsc::Receiver<ShowQuery>,
    cancelled: watch::Receiver<bool>,
    meters: watch::Sender<MeterMap>,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Real,
    Demo,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub mode: Mode,
    pub session_id: String,
    pub revision: u64,
    pub connected: bool,
    pub controls: Vec<Control>,
    pub fx: Vec<crate::fx::FxSlot>,
    pub scenes: Vec<crate::show::SceneInfo>,
    pub highlighted_scene: Option<i32>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Write {
    pub session_id: String,
    pub target: Target,
    pub parameter: Parameter,
    pub value: Setting,
}
struct Action {
    write: Write,
    reply: oneshot::Sender<Result<(), Error>>,
}
struct FxAction {
    write: crate::fx::FxWrite,
    reply: oneshot::Sender<Result<(), Error>>,
}
struct ShowQuery {
    session_id: String,
    reply: oneshot::Sender<Result<(), Error>>,
}
#[derive(Clone)]
pub struct Session {
    commands: mpsc::Sender<Action>,
    pub snapshots: watch::Receiver<Snapshot>,
    cancel: watch::Sender<bool>,
    fx_commands: mpsc::Sender<FxAction>,
    show_queries: mpsc::Sender<ShowQuery>,
    pub meters: watch::Receiver<MeterMap>,
}
impl Session {
    pub async fn connect(endpoint: SocketAddr) -> Result<Self, Error> {
        Self::connect_mode(endpoint, Mode::Real).await
    }
    pub async fn connect_demo(endpoint: SocketAddr) -> Result<Self, Error> {
        Self::connect_mode(endpoint, Mode::Demo).await
    }
    async fn connect_mode(endpoint: SocketAddr, mode: Mode) -> Result<Self, Error> {
        let socket = UdpSocket::bind(if endpoint.is_ipv4() {
            "0.0.0.0:0"
        } else {
            "[::]:0"
        })
        .await?;
        socket.connect(endpoint).await?;
        let state = State::default();
        let id = fresh_id()?;
        let (snapshots, receiver) = watch::channel(Snapshot {
            mode,
            session_id: id,
            revision: 0,
            connected: false,
            controls: state.controls.clone(),
            fx: crate::fx::Rack::default().slots,
            scenes: vec![],
            highlighted_scene: None,
        });
        let (commands, actions) = mpsc::channel(64);
        let (cancel, cancelled) = watch::channel(false);
        let (fx_commands, fx_actions) = mpsc::channel(16);
        let (show_queries, show_requests) = mpsc::channel(4);
        let (meter_sender, meters) = watch::channel(MeterMap::new());
        tokio::spawn(run(
            socket,
            state,
            snapshots,
            RuntimeChannels {
                actions,
                fx_actions,
                show_requests,
                cancelled,
                meters: meter_sender,
            },
        ));
        Ok(Self {
            commands,
            snapshots: receiver,
            cancel,
            fx_commands,
            show_queries,
            meters,
        })
    }
    pub async fn write(&self, write: Write) -> Result<(), Error> {
        let (reply, response) = oneshot::channel();
        self.commands
            .try_send(Action { write, reply })
            .map_err(|_| Error::Queue)?;
        response.await.map_err(|_| Error::Queue)?
    }
    pub fn close(&self) {
        let _ = self.cancel.send(true);
    }
    pub async fn read_show(&self, session_id: String) -> Result<(), Error> {
        let (reply, response) = oneshot::channel();
        self.show_queries
            .try_send(ShowQuery { session_id, reply })
            .map_err(|_| Error::Queue)?;
        response.await.map_err(|_| Error::Queue)?
    }
    pub async fn write_fx(&self, write: crate::fx::FxWrite) -> Result<(), Error> {
        let (reply, response) = oneshot::channel();
        self.fx_commands
            .try_send(FxAction { write, reply })
            .map_err(|_| Error::Queue)?;
        response.await.map_err(|_| Error::Queue)?
    }
}
async fn run(
    mut socket: UdpSocket,
    mut state: State,
    snapshots: watch::Sender<Snapshot>,
    channels: RuntimeChannels,
) {
    let RuntimeChannels {
        mut actions,
        mut fx_actions,
        mut show_requests,
        mut cancelled,
        meters,
    } = channels;
    let mut meter_sequence = 0u32;
    let queries: Vec<String> = state
        .queries()
        .map(str::to_owned)
        .chain(crate::fx::Rack::queries())
        .collect();
    let mut fx = crate::fx::Rack::default();
    let mut next = 0;
    let mut pace = interval(Duration::from_millis(3));
    let mut heartbeat = interval(Duration::from_secs(4));
    let mut health = interval(Duration::from_millis(250));
    let mut last_response = Instant::now();
    let mut buffer = vec![0u8; 65536];
    loop {
        tokio::select! { biased;
            _=cancelled.changed()=>break,
            query=show_requests.recv()=>{let Some(query)=query else{break};let result=if query.session_id!=snapshots.borrow().session_id{Err(Error::StaleSession)}else{
                async {for path in ["/showdump","/-show/prepos/current"]{socket.send(&codec::encode(path,&[])?).await?;}Ok(())}.await
            };let _=query.reply.send(result);},
            action=fx_actions.recv()=>{
                let Some(action)=action else{break};let current=snapshots.borrow().clone();
                let result=if action.write.session_id!=current.session_id{Err(Error::StaleSession)}else if !current.connected{Err(Error::Unknown)}else{match fx.prepare(&action.write){Ok(message)=>match codec::encode(&message.address,&message.values){Ok(packet)=>socket.send(&packet).await.map(|_|()).map_err(Error::from),Err(error)=>Err(error)},Err(error)=>Err(error)}};
                let _=action.reply.send(result);
            },
            action=actions.recv()=>{
                let Some(action)=action else{break};
                let current=snapshots.borrow().clone();
                let result=if action.write.session_id!=current.session_id{Err(Error::StaleSession)}else if !current.connected{Err(Error::Unknown)}else{
                    match state.prepare(&action.write.target,action.write.parameter,action.write.value){
                        Ok(message)=>match codec::encode(&message.address,&message.values){Ok(packet)=>socket.send(&packet).await.map(|_|()).map_err(Error::from),Err(error)=>Err(error)},Err(error)=>Err(error)
                    }
                };
                if result.is_ok(){snapshots.send_modify(|s|{s.controls=state.controls.clone();s.revision+=1;});}
                let _=action.reply.send(result);
            },
            result=socket.recv(&mut buffer)=>{
                if let Ok(len)=result && let Ok(message)=codec::decode(&buffer[..len]) && let Some(number)=message.address.strip_prefix("/meters/") && let Ok(block)=number.parse::<u16>() && let [crate::codec::Value::Blob(blob)]=message.values.as_slice() && let Ok(session)=snapshots.borrow().session_id.parse::<u64>() && let Ok(packets)=crate::meters::blocks(block,blob,meter_sequence,session){
                    meter_sequence=meter_sequence.wrapping_add(1);meters.send_modify(|current|{current.extend(packets);});last_response=Instant::now();
                }
                if let Ok(len)=result && let Ok(message)=codec::decode(&buffer[..len]) {
                    if message.address=="node" && let [crate::codec::Value::Text(payload)]=message.values.as_slice(){let (_,scenes)=crate::show::parse_showdump_node(payload);snapshots.send_modify(|s|{for scene in scenes {if let Some(current)=s.scenes.iter_mut().find(|c|c.index==scene.index){*current=scene;}else{s.scenes.push(scene);}}s.scenes.sort_by_key(|scene|scene.index);s.revision+=1;});}
                    if message.address=="/-show/prepos/current" && let [crate::codec::Value::Int(index)]=message.values.as_slice() && (0..100).contains(index){snapshots.send_modify(|s|{s.highlighted_scene=Some(*index);s.revision+=1;});}
                }
                if let Ok(len)=result && let Ok(message)=codec::decode(&buffer[..len]) && (state.observe(&message)||fx.observe(&message)||message.address=="/xinfo") {

                        last_response=Instant::now();snapshots.send_modify(|s|{s.connected=true;s.controls=state.controls.clone();s.fx=fx.slots.clone();s.revision+=1;});
                }
            },
            _=pace.tick(),if next<queries.len()=>{
                if let Ok(packet)=codec::encode(&queries[next],&[]){let _=socket.send(&packet).await;}next+=1;
            },
            _=heartbeat.tick()=>{ next=0;
                for block in [1,2]{if let Ok(packet)=codec::encode("/meters",&[crate::codec::Value::Text(format!("/meters/{block}")),crate::codec::Value::Int(2)]){let _=socket.send(&packet).await;}}
                for path in ["/xremote","/xinfo"] {if let Ok(packet)=codec::encode(path,&[]){let _=socket.send(&packet).await;}}
            },
            _=health.tick()=>{
                if last_response.elapsed()>Duration::from_secs(5){
                    // A fresh local port prevents replies queued for the previous epoch
                    // from restoring obsolete observations after reconnect.
                    if let Ok(peer)=socket.peer_addr() && let Ok(fresh)=UdpSocket::bind(if peer.is_ipv4(){"0.0.0.0:0"}else{"[::]:0"}).await && fresh.connect(peer).await.is_ok(){socket=fresh;}
                    let Ok(new_id)=fresh_id() else{break};state=State::default();fx=crate::fx::Rack::default();next=0;last_response=Instant::now();
                    meters.send_modify(|current|current.clear());
                    while let Ok(action)=fx_actions.try_recv(){let _=action.reply.send(Err(Error::StaleSession));}
                    while let Ok(action)=actions.try_recv(){let _=action.reply.send(Err(Error::StaleSession));}
                    snapshots.send_modify(|s|{s.session_id=new_id;s.connected=false;s.controls=state.controls.clone();s.fx=fx.slots.clone();s.scenes.clear();s.highlighted_scene=None;s.revision+=1;});
                }
            }
        }
    }
    snapshots.send_modify(|s| {
        s.connected = false;
        s.controls = Vec::new();
        s.session_id = String::new();
        s.revision += 1;
    });
    meters.send_modify(|current| current.clear());
}
