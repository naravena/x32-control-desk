//! Synthetic loopback-only mixer; OSC paths and domain projection live in core.
use std::net::SocketAddr;
use tokio::{net::UdpSocket, sync::watch};
use x32_core::{codec, emulator::Emulator, state::Error};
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
            let mut domain = Emulator::default();
            let mut buffer = vec![0u8; 65536];
            let mut received = 0usize;
            let mut held = None;
            loop {
                let result = tokio::select! { _ = cancelled.changed() => break, result = socket.recv_from(&mut buffer) => result };
                let Ok((len, peer)) = result else { continue };
                let Ok(query) = codec::decode(&buffer[..len]) else {
                    continue;
                };
                received = received.wrapping_add(1);
                let Some(reply) = domain.reply(&query) else {
                    continue;
                };
                if reply.wrote {
                    count.send_modify(|value| *value += 1);
                }
                if faults.drop_every > 0 && received.is_multiple_of(faults.drop_every) {
                    continue;
                }
                let Ok(packet) = codec::encode(&reply.message.address, &reply.message.values)
                else {
                    continue;
                };
                if faults.reorder && held.is_none() {
                    held = Some((packet, peer));
                    continue;
                }
                let _ = socket.send_to(&packet, peer).await;
                if faults.duplicate_every > 0 && received.is_multiple_of(faults.duplicate_every) {
                    let _ = socket.send_to(&packet, peer).await;
                }
                if let Some((packet, peer)) = held.take() {
                    let _ = socket.send_to(&packet, peer).await;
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
