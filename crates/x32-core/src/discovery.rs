//! Explicit, bounded, read-only discovery. Does not create or alter a session.
use crate::{
    codec::{self, Value},
    state::Error,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, net::SocketAddr, time::Duration};
use tokio::{
    net::UdpSocket,
    sync::watch,
    time::{Instant, sleep_until},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mixer {
    pub endpoint: String,
    pub name: String,
    pub model: String,
    pub firmware: String,
}

pub async fn discover(
    destination: SocketAddr,
    duration: Duration,
    mut cancelled: watch::Receiver<bool>,
) -> Result<Vec<Mixer>, Error> {
    if duration > Duration::from_secs(3) || duration.is_zero() {
        return Err(Error::Range);
    }
    if *cancelled.borrow() {
        return Ok(vec![]);
    }
    let socket = UdpSocket::bind(if destination.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    })
    .await?;
    if destination.ip().is_unspecified() {
        return Err(Error::Range);
    }
    if destination.is_ipv4() {
        socket.set_broadcast(true)?;
    }
    socket
        .send_to(&codec::encode("/xinfo", &[])?, destination)
        .await?;
    let deadline = Instant::now() + duration;
    let mut buffer = vec![0u8; 4096];
    let mut found = BTreeMap::new();
    loop {
        tokio::select! {biased;
            _=cancelled.changed()=>break,
            _=sleep_until(deadline)=>break,
            received=socket.recv_from(&mut buffer)=>{
                let (length,peer)=received?;
                if !matches!(destination.ip(),std::net::IpAddr::V4(ip) if ip.is_broadcast()) && peer!=destination {continue;}
                let Ok(message)=codec::decode(&buffer[..length]) else {continue};
                if message.address!="/xinfo" {continue;}
                let [Value::Text(_),Value::Text(name),Value::Text(model),Value::Text(firmware)]=message.values.as_slice() else {continue};
                if [name,model,firmware].iter().any(|text|text.is_empty() || text.len()>128 || text.chars().any(char::is_control)) {continue;}
                if found.len()<32 || found.contains_key(&peer) {found.insert(peer,Mixer{endpoint:peer.to_string(),name:name.clone(),model:model.clone(),firmware:firmware.clone()});}
            }
        }
    }
    Ok(found.into_values().collect())
}
