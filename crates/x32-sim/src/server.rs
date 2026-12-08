//! Synthetic loopback-only mixer. Never represents hardware verification.
use std::{collections::BTreeMap, net::SocketAddr};
use tokio::{net::UdpSocket, sync::watch};
use x32_core::{
    codec::{self, Value},
    state::{Error, Parameter, Setting, State, address, to_value},
};
#[derive(Default, Clone, Copy)]
pub struct Faults {
    pub drop_every: usize,
    pub duplicate_every: usize,
    pub reorder: bool,
}
pub struct Simulator {
    pub address: SocketAddr,
    stop: watch::Sender<bool>,
    pub writes: watch::Receiver<usize>,
}
impl Simulator {
    pub async fn start(faults: Faults) -> Result<Self, Error> {
        let socket = UdpSocket::bind("127.0.0.1:0").await?;
        let endpoint = socket.local_addr()?;
        let (stop, mut cancelled) = watch::channel(false);
        let (count, writes) = watch::channel(0);
        tokio::spawn(async move {
            let mut values = BTreeMap::new();
            for control in State::default().controls {
                let initial = match control.parameter {
                    Parameter::Fader => Setting::Number(-10.0),
                    Parameter::Name => Setting::Text("DEMO".into()),
                    Parameter::Color => Setting::Number(0.0),
                    Parameter::Level => Setting::Number(0.5),
                    _ => Setting::Bool(false),
                };
                if let (Ok(path), Ok(value)) = (
                    address(&control.target, control.parameter),
                    to_value(&control.target, control.parameter, &initial),
                ) {
                    values.insert(path, value);
                }
            }
            let mut buffer = vec![0u8; 65536];
            for slot in 1..=4 {
                values.insert(format!("/fx/{slot:02}/type"), Value::Int(0));
                for index in 1..=12 {
                    values.insert(format!("/fx/{slot:02}/par/{index:02}"), Value::Float(0.5));
                }
            }
            let mut received = 0;
            let mut held = None;
            loop {
                tokio::select! {
                                    _=cancelled.changed()=>break,
                                    result=socket.recv_from(&mut buffer)=>{if let Ok((len,peer))=result&& let Ok(message)=codec::decode(&buffer[..len]){
                                        received+=1;
                if message.address=="/meters" && let [Value::Text(path),Value::Int(_)]=message.values.as_slice(){let count=match path.as_str(){"/meters/1"=>96,"/meters/2"=>49,_=>0};if count>0 {let mut blob=(count as u32).to_le_bytes().to_vec();for index in 0..count{let ratio=if index<if count==96{32}else{25}{0.1f32}else{1.0f32};blob.extend_from_slice(&ratio.to_le_bytes());}if let Ok(packet)=codec::encode(path,&[Value::Blob(blob)]){let _=socket.send_to(&packet,peer).await;}}continue;}
                                        let reply=if message.address=="/showdump" {Some(vec![Value::Text("/-show/showfile/scene/000 \"DEMO sintética\" \"No es hardware\"".into())])}else if message.address=="/-show/prepos/current" {Some(vec![Value::Int(0)])}else if message.address=="/xinfo" {Some(vec![Value::Text("127.0.0.1".into()),Value::Text("DEMO SYNTHETIC".into()),Value::Text("X32".into()),Value::Text("synthetic".into())])}else if let Some(value)=values.get_mut(&message.address){
                                            if let [new]=message.values.as_slice(){*value=new.clone();count.send_modify(|n|*n+=1);}
                                            Some(vec![value.clone()])
                                        }else{None};
                                        if faults.drop_every>0&&received%faults.drop_every==0{continue;}
                                        if let Some(reply)=reply&& let Ok(packet)=codec::encode(if message.address=="/showdump" {"node"}else{&message.address},&reply){
                                            if faults.reorder&&held.is_none(){held=Some((packet,peer));continue;}
                                            let _=socket.send_to(&packet,peer).await;
                                            if faults.duplicate_every>0&&received%faults.duplicate_every==0{let _=socket.send_to(&packet,peer).await;}
                                            if let Some((packet,peer))=held.take(){let _=socket.send_to(&packet,peer).await;}
                                        }
                                    }}
                                }
            }
        });
        Ok(Self {
            address: endpoint,
            stop,
            writes,
        })
    }
    pub fn close(&self) {
        let _ = self.stop.send(true);
    }
}
