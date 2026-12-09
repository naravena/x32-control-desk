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
    detail_actions: mpsc::Receiver<DetailAction>,
    events: std::sync::Arc<std::sync::Mutex<crate::events::Log>>,
    rta_lease: watch::Receiver<Option<Instant>>,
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
    pub discrete_cursor: String,
    pub connected: bool,
    pub write_supported: bool,
    pub identity: Option<MixerIdentity>,
    pub controls: Vec<Control>,
    pub fx: Vec<crate::fx::FxSlot>,
    pub scenes: Vec<crate::show::SceneInfo>,
    pub highlighted_scene: Option<i32>,
    pub details: Option<crate::details::DetailView>,
    pub meter_bindings: Vec<crate::meters::Binding>,
    pub rta_sources: Vec<crate::rta::Source>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MixerIdentity {
    pub name: String,
    pub model: String,
    pub firmware: String,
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
enum DetailAction {
    Read {
        session_id: String,
        target: Target,
        reply: oneshot::Sender<Result<(), Error>>,
    },
    Write {
        command: crate::details::DetailWrite,
        reply: oneshot::Sender<Result<(), Error>>,
    },
}
#[derive(Clone)]
pub struct Session {
    commands: mpsc::Sender<Action>,
    pub snapshots: watch::Receiver<Snapshot>,
    cancel: watch::Sender<bool>,
    fx_commands: mpsc::Sender<FxAction>,
    show_queries: mpsc::Sender<ShowQuery>,
    pub meters: watch::Receiver<MeterMap>,
    detail_commands: mpsc::Sender<DetailAction>,
    rta_lease: watch::Sender<Option<Instant>>,
    events: std::sync::Arc<std::sync::Mutex<crate::events::Log>>,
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
            discrete_cursor: "0".into(),
            connected: false,
            write_supported: false,
            identity: None,
            controls: state.controls.clone(),
            fx: crate::fx::Rack::default().slots,
            scenes: vec![],
            highlighted_scene: None,
            details: None,
            meter_bindings: crate::meters::bindings(),
            rta_sources: crate::rta::sources(),
        });
        let (commands, actions) = mpsc::channel(64);
        let (cancel, cancelled) = watch::channel(false);
        let (fx_commands, fx_actions) = mpsc::channel(16);
        let (show_queries, show_requests) = mpsc::channel(4);
        let (meter_sender, meters) = watch::channel(MeterMap::new());
        let (detail_commands, detail_actions) = mpsc::channel(16);
        let events = std::sync::Arc::new(std::sync::Mutex::new(crate::events::Log::default()));
        let (rta_lease, rta_receiver) = watch::channel(None);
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
                detail_actions,
                events: events.clone(),
                rta_lease: rta_receiver,
            },
        ));
        Ok(Self {
            commands,
            snapshots: receiver,
            cancel,
            fx_commands,
            show_queries,
            meters,
            detail_commands,
            rta_lease,
            events,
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
    pub fn set_rta(&self, session_id: &str, active: bool) -> Result<(), Error> {
        let snapshot = self.snapshots.borrow();
        if snapshot.session_id != session_id {
            return Err(Error::StaleSession);
        }
        if active && (!snapshot.connected || !snapshot.write_supported) {
            return Err(Error::Unknown);
        }
        self.rta_lease
            .send(if active {
                Some(Instant::now() + Duration::from_secs(3))
            } else {
                None
            })
            .map_err(|_| Error::Queue)
    }
    pub fn discrete(&self, session_id: &str, after: &str) -> Result<crate::events::Batch, Error> {
        let snapshot = self.snapshots.borrow();
        if snapshot.session_id != session_id {
            return Err(Error::StaleSession);
        }
        self.events
            .lock()
            .map_err(|_| Error::Queue)?
            .batch(session_id.into(), after)
    }
    pub fn state_since(
        &self,
        session_id: &str,
        after: &str,
    ) -> Result<crate::events::StateBatch, Error> {
        let snapshot = self.snapshots.borrow();
        if snapshot.session_id != session_id {
            return Err(Error::StaleSession);
        }
        let upto = snapshot
            .discrete_cursor
            .parse::<u64>()
            .map_err(|_| Error::Range)?;
        let after_number = after.parse::<u64>().map_err(|_| Error::Range)?;
        if after_number > upto {
            return Err(Error::Range);
        }
        let mut batch = self
            .events
            .lock()
            .map_err(|_| Error::Queue)?
            .batch(session_id.into(), after)?;
        batch.events.retain(|event| {
            event
                .sequence
                .parse::<u64>()
                .is_ok_and(|sequence| sequence <= upto)
        });
        batch.cursor = snapshot.discrete_cursor.clone();
        Ok(crate::events::StateBatch {
            snapshot: snapshot.clone(),
            batch,
        })
    }
    pub async fn apply_preset(
        &self,
        request: crate::presets::ApplyPreset,
    ) -> Result<crate::presets::ApplyResult, Error> {
        if !request.confirmed || request.values.is_empty() || request.values.len() > 64 {
            return Err(Error::Permission);
        }
        let current = self.snapshots.borrow().clone();
        if current.session_id != request.session_id {
            return Err(Error::StaleSession);
        }
        let detail =
            crate::details::Details::from_view(current.details.as_ref().ok_or(Error::Unknown)?)?;
        let commands: Vec<_> = request
            .values
            .into_iter()
            .map(|(key, value)| crate::details::DetailWrite {
                session_id: request.session_id.clone(),
                target: request.target.clone(),
                key,
                value,
                physical: false,
            })
            .collect();
        // Validate the entire selection before the first send; revalidate each field in the actor.
        for command in &commands {
            detail.prepare(command)?;
        }
        let total = commands.len();
        let mut sent = 0;
        for command in commands {
            if let Err(error) = self.write_detail(command).await {
                return Ok(crate::presets::ApplyResult {
                    total,
                    sent,
                    outcome: if sent == 0 {
                        crate::safety::ApplyOutcome::Rejected
                    } else {
                        crate::safety::ApplyOutcome::Unknown
                    },
                    message: format!("Resultado parcial/no confirmado: {error}"),
                });
            }
            sent += 1;
        }
        Ok(crate::presets::ApplyResult {
            total,
            sent,
            outcome: crate::safety::ApplyOutcome::Pending,
            message:
                "UDP enviado; aplicación pendiente de observación, sin transacción ni reintentos"
                    .into(),
        })
    }
    pub async fn read_details(&self, session_id: String, target: Target) -> Result<(), Error> {
        let (reply, response) = oneshot::channel();
        self.detail_commands
            .try_send(DetailAction::Read {
                session_id,
                target,
                reply,
            })
            .map_err(|_| Error::Queue)?;
        response.await.map_err(|_| Error::Queue)?
    }
    pub async fn write_detail(&self, command: crate::details::DetailWrite) -> Result<(), Error> {
        let (reply, response) = oneshot::channel();
        self.detail_commands
            .try_send(DetailAction::Write { command, reply })
            .map_err(|_| Error::Queue)?;
        response.await.map_err(|_| Error::Queue)?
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
        mut detail_actions,
        events,
        mut rta_lease,
    } = channels;
    let mut meter_sequence = 0u32;
    let mut meter_seen = std::collections::BTreeMap::<u16, Instant>::new();
    let mut details: Option<crate::details::Details> = None;
    let mut detail_queries = std::collections::VecDeque::new();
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
            _=rta_lease.changed()=>{let active=rta_lease.borrow().is_some_and(|deadline|deadline>Instant::now());if active && let Ok(packet)=codec::encode("/meters",&[crate::codec::Value::Text("/meters/15".into()),crate::codec::Value::Int(2)]){let _=socket.send(&packet).await;}else{meters.send_modify(|current|{current.remove(&6);});}},
            action=detail_actions.recv()=>{let Some(action)=action else{break};let current=snapshots.borrow().clone();match action{
                DetailAction::Read{session_id,target,reply}=>{let result=if session_id!=current.session_id{Err(Error::StaleSession)}else{match crate::details::Details::new(target){Ok(detail)=>{detail_queries=detail.queries().into();snapshots.send_modify(|s|{s.details=Some(detail.view.clone());if let Ok(log)=events.lock(){s.discrete_cursor=log.cursor();}s.revision+=1;});details=Some(detail);Ok(())},Err(error)=>Err(error)}};let _=reply.send(result);},
                DetailAction::Write{command,reply}=>{let result=if command.session_id!=current.session_id{Err(Error::StaleSession)}else if !current.connected || !current.write_supported{Err(Error::Unknown)}else{async{let message=details.as_ref().ok_or(Error::Unknown)?.prepare(&command)?;socket.send(&codec::encode(&message.address,&message.values)?).await?;Ok(())}.await};let _=reply.send(result);}
            }},
            query=show_requests.recv()=>{let Some(query)=query else{break};let result=if query.session_id!=snapshots.borrow().session_id{Err(Error::StaleSession)}else{
                async {for path in ["/showdump","/-show/prepos/current"]{socket.send(&codec::encode(path,&[])?).await?;}Ok(())}.await
            };let _=query.reply.send(result);},
            action=fx_actions.recv()=>{
                let Some(action)=action else{break};let current=snapshots.borrow().clone();
                let result=if action.write.session_id!=current.session_id{Err(Error::StaleSession)}else if !current.connected || !current.write_supported{Err(Error::Unknown)}else{match fx.prepare(&action.write){Ok(message)=>match codec::encode(&message.address,&message.values){Ok(packet)=>socket.send(&packet).await.map(|_|()).map_err(Error::from),Err(error)=>Err(error)},Err(error)=>Err(error)}};
                let _=action.reply.send(result);
            },
            action=actions.recv()=>{
                let Some(action)=action else{break};
                let current=snapshots.borrow().clone();
                let result=if action.write.session_id!=current.session_id{Err(Error::StaleSession)}else if !current.connected || !current.write_supported{Err(Error::Unknown)}else{
                    match state.prepare(&action.write.target,action.write.parameter,action.write.value){
                        Ok(message)=>match codec::encode(&message.address,&message.values){Ok(packet)=>socket.send(&packet).await.map(|_|()).map_err(Error::from),Err(error)=>Err(error)},Err(error)=>Err(error)
                    }
                };
                if result.is_ok(){snapshots.send_modify(|s|{s.controls=state.controls.clone();s.revision+=1;});}
                let _=action.reply.send(result);
            },
            result=socket.recv(&mut buffer)=>{
                if let Ok(len)=result && let Ok(message)=codec::decode(&buffer[..len]) && let Some(number)=message.address.strip_prefix("/meters/") && let Ok(block)=number.parse::<u16>() && let [crate::codec::Value::Blob(blob)]=message.values.as_slice() && let Ok(session)=snapshots.borrow().session_id.parse::<u64>() && let Ok(packets)=crate::meters::blocks(block,blob,meter_sequence,session){
                    meter_sequence=meter_sequence.wrapping_add(1);for (number,_) in &packets{meter_seen.insert(*number,Instant::now());}meters.send_modify(|current|{current.extend(packets);});last_response=Instant::now();
                }
                if let Ok(len)=result && let Ok(message)=codec::decode(&buffer[..len]) {
                    if message.address=="/xinfo" && let [crate::codec::Value::Text(_),crate::codec::Value::Text(name),crate::codec::Value::Text(model),crate::codec::Value::Text(firmware)]=message.values.as_slice() && !firmware.is_empty() && [name,model,firmware].iter().all(|text|text.len()<=128){snapshots.send_modify(|s|{s.identity=Some(MixerIdentity{name:name.clone(),model:model.clone(),firmware:firmware.clone()});s.write_supported=matches!(model.to_ascii_uppercase().as_str(),"X32"|"X32RACK"|"X32 RACK"|"X32COMPACT"|"X32PRODUCER"|"M32"|"M32R");s.revision+=1;});}
                    if let Some(detail)=details.as_mut() && detail.observe(&message){if matches!(message.values.as_slice(),[crate::codec::Value::Int(_)]) && let Ok(mut log)=events.lock(){log.push(crate::events::Change::Details{view:detail.view.clone()});}snapshots.send_modify(|s|{s.details=Some(detail.view.clone());if let Ok(log)=events.lock(){s.discrete_cursor=log.cursor();}s.revision+=1;});last_response=Instant::now();}
                    if message.address=="node" && let [crate::codec::Value::Text(payload)]=message.values.as_slice(){let (_,scenes)=crate::show::parse_showdump_node(payload);snapshots.send_modify(|s|{for scene in scenes {if let Some(current)=s.scenes.iter_mut().find(|c|c.index==scene.index){*current=scene;}else{s.scenes.push(scene);}}s.scenes.sort_by_key(|scene|scene.index);s.revision+=1;});}
                    if message.address=="/-show/prepos/current" && let [crate::codec::Value::Int(index)]=message.values.as_slice() && (0..100).contains(index){snapshots.send_modify(|s|{s.highlighted_scene=Some(*index);s.revision+=1;});}
                }
                if let Ok(len)=result && let Ok(message)=codec::decode(&buffer[..len]) && (state.observe(&message)||fx.observe(&message)||message.address=="/xinfo") {

                        if matches!(message.values.as_slice(),[crate::codec::Value::Int(_)]|[crate::codec::Value::Text(_)]) && let Ok(mut log)=events.lock(){if let Some(control)=state.control_at(&message.address){log.push(crate::events::Change::Control{control:control.clone()});}else if message.address.starts_with("/fx/"){log.push(crate::events::Change::Fx{slots:fx.slots.clone()});}}
                        last_response=Instant::now();snapshots.send_modify(|s|{s.connected=true;if let Ok(log)=events.lock(){s.discrete_cursor=log.cursor();}s.controls=state.controls.clone();s.fx=fx.slots.clone();s.revision+=1;});
                }
            },
            _=pace.tick(),if next<queries.len()||!detail_queries.is_empty()=>{
                if let Some(query)=detail_queries.pop_front(){if let Ok(packet)=codec::encode(&query,&[]){let _=socket.send(&packet).await;}}else{if let Ok(packet)=codec::encode(&queries[next],&[]){let _=socket.send(&packet).await;}next+=1;}
            },
            _=heartbeat.tick()=>{ if next>=queries.len(){next=0;}
                let active=rta_lease.borrow().is_some_and(|deadline|deadline>Instant::now());if active && let Ok(packet)=codec::encode("/meters",&[crate::codec::Value::Text("/meters/15".into()),crate::codec::Value::Int(2)]){let _=socket.send(&packet).await;}
                for block in [1,2]{if let Ok(packet)=codec::encode("/meters",&[crate::codec::Value::Text(format!("/meters/{block}")),crate::codec::Value::Int(2)]){let _=socket.send(&packet).await;}}
                for path in ["/xremote","/xinfo"] {if let Ok(packet)=codec::encode(path,&[]){let _=socket.send(&packet).await;}}
            },
            _=health.tick()=>{
                let expired=state.expire_pending(std::time::Instant::now());if !expired.is_empty(){if let Ok(mut log)=events.lock(){for control in expired {log.push(crate::events::Change::Control{control});}}snapshots.send_modify(|s|{s.controls=state.controls.clone();if let Ok(log)=events.lock(){s.discrete_cursor=log.cursor();}s.revision+=1;});}
                meter_seen.retain(|_,seen|seen.elapsed()<Duration::from_millis(2500));meters.send_modify(|current|current.retain(|number,_|meter_seen.contains_key(number)));
                let expired=rta_lease.borrow().is_none_or(|deadline|deadline<=Instant::now());if expired{meters.send_modify(|current|{current.remove(&6);});}
                if last_response.elapsed()>Duration::from_secs(5){
                    // A fresh local port prevents replies queued for the previous epoch
                    // from restoring obsolete observations after reconnect.
                    if let Ok(peer)=socket.peer_addr() && let Ok(fresh)=UdpSocket::bind(if peer.is_ipv4(){"0.0.0.0:0"}else{"[::]:0"}).await && fresh.connect(peer).await.is_ok(){socket=fresh;}
                    let Ok(new_id)=fresh_id() else{break};state=State::default();fx=crate::fx::Rack::default();next=0;last_response=Instant::now();
                    meters.send_modify(|current|current.clear());meter_seen.clear();details=None;detail_queries.clear();if let Ok(mut log)=events.lock(){*log=crate::events::Log::default();}
                    while let Ok(action)=fx_actions.try_recv(){let _=action.reply.send(Err(Error::StaleSession));}
                    while let Ok(action)=actions.try_recv(){let _=action.reply.send(Err(Error::StaleSession));}
                    snapshots.send_modify(|s|{s.session_id=new_id;s.discrete_cursor="0".into();s.connected=false;s.write_supported=false;s.identity=None;s.controls=state.controls.clone();s.fx=fx.slots.clone();s.scenes.clear();s.highlighted_scene=None;s.details=None;s.revision+=1;});
                }
            }
        }
    }
    snapshots.send_modify(|s| {
        s.connected = false;
        s.write_supported = false;
        s.identity = None;
        s.controls = Vec::new();
        s.session_id = String::new();
        s.revision += 1;
    });
    meters.send_modify(|current| current.clear());
}
