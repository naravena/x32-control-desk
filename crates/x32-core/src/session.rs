use crate::{
    codec,
    state::{Control, Error, Parameter, Setting, State, Target},
};
use serde::{Deserialize, Serialize};
use std::{
    net::SocketAddr,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
use tokio::{
    net::UdpSocket,
    sync::{mpsc, oneshot, watch},
    time::{Instant, interval},
};
static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub session_id: String,
    pub revision: u64,
    pub connected: bool,
    pub controls: Vec<Control>,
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
#[derive(Clone)]
pub struct Session {
    commands: mpsc::Sender<Action>,
    pub snapshots: watch::Receiver<Snapshot>,
    cancel: watch::Sender<bool>,
}
impl Session {
    pub async fn connect(endpoint: SocketAddr) -> Result<Self, Error> {
        let socket = UdpSocket::bind(if endpoint.is_ipv4() {
            "0.0.0.0:0"
        } else {
            "[::]:0"
        })
        .await?;
        socket.connect(endpoint).await?;
        let state = State::default();
        let id = NEXT_SESSION.fetch_add(1, Ordering::Relaxed).to_string();
        let (snapshots, receiver) = watch::channel(Snapshot {
            session_id: id,
            revision: 0,
            connected: false,
            controls: state.controls.clone(),
        });
        let (commands, actions) = mpsc::channel(64);
        let (cancel, cancelled) = watch::channel(false);
        tokio::spawn(run(socket, state, snapshots, actions, cancelled));
        Ok(Self {
            commands,
            snapshots: receiver,
            cancel,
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
}
async fn run(
    mut socket: UdpSocket,
    mut state: State,
    snapshots: watch::Sender<Snapshot>,
    mut actions: mpsc::Receiver<Action>,
    mut cancelled: watch::Receiver<bool>,
) {
    let queries: Vec<String> = state.queries().map(str::to_owned).collect();
    let mut next = 0;
    let mut pace = interval(Duration::from_millis(3));
    let mut heartbeat = interval(Duration::from_secs(4));
    let mut health = interval(Duration::from_millis(250));
    let mut last_response = Instant::now();
    let mut buffer = vec![0u8; 65536];
    loop {
        tokio::select! { biased;
            _=cancelled.changed()=>break,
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
                if let Ok(len)=result && let Ok(message)=codec::decode(&buffer[..len]) && (state.observe(&message)||message.address=="/xinfo") {

                        last_response=Instant::now();snapshots.send_modify(|s|{s.connected=true;s.controls=state.controls.clone();s.revision+=1;});
                }
            },
            _=pace.tick(),if next<queries.len()=>{
                if let Ok(packet)=codec::encode(&queries[next],&[]){let _=socket.send(&packet).await;}next+=1;
            },
            _=heartbeat.tick()=>{ next=0;
                for path in ["/xremote","/xinfo"] {if let Ok(packet)=codec::encode(path,&[]){let _=socket.send(&packet).await;}}
            },
            _=health.tick()=>{
                if last_response.elapsed()>Duration::from_secs(5){
                    // A fresh local port prevents replies queued for the previous epoch
                    // from restoring obsolete observations after reconnect.
                    if let Ok(peer)=socket.peer_addr() && let Ok(fresh)=UdpSocket::bind(if peer.is_ipv4(){"0.0.0.0:0"}else{"[::]:0"}).await && fresh.connect(peer).await.is_ok(){socket=fresh;}
                    state=State::default();next=0;last_response=Instant::now();
                    while let Ok(action)=actions.try_recv(){let _=action.reply.send(Err(Error::StaleSession));}
                    snapshots.send_modify(|s|{s.session_id=NEXT_SESSION.fetch_add(1,Ordering::Relaxed).to_string();s.connected=false;s.controls=state.controls.clone();s.revision+=1;});
                }
            }
        }
    }
    snapshots.send_modify(|s| {
        s.connected = false;
        s.controls = Vec::new();
        s.session_id = NEXT_SESSION.fetch_add(1, Ordering::Relaxed).to_string();
        s.revision += 1;
    });
}
