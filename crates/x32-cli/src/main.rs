use std::{net::SocketAddr, path::Path, time::Duration};
use x32_core::{codec, state::Error};
#[tokio::main]
async fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("--probe") {
        println!("Uso: x32-cli --probe IP:PUERTO [--capture archivo.osc] (solo lectura)");
        return Ok(());
    }
    let destination: SocketAddr = args
        .get(1)
        .ok_or(Error::Range)?
        .parse()
        .map_err(|_| Error::Range)?;
    let capture = if args.len() == 4 && args[2] == "--capture" {
        Some(Path::new(&args[3]))
    } else if args.len() == 2 {
        None
    } else {
        return Err(Error::Range);
    };
    let socket = tokio::net::UdpSocket::bind(if destination.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    })
    .await?;
    socket.connect(destination).await?;
    socket.send(&codec::encode("/xinfo", &[])?).await?;
    let mut buffer = vec![0u8; 65536];
    let len = tokio::time::timeout(Duration::from_secs(3), socket.recv(&mut buffer))
        .await
        .map_err(|_| Error::Unknown)??;
    let message = codec::decode(&buffer[..len])?;
    if message.address != "/xinfo" {
        return Err(Error::Packet);
    }
    println!(
        "Respuesta OSC /xinfo: {:?} (no acredita hardware)",
        message.values
    );
    if let Some(path) = capture {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        file.write_all(&buffer[..len])?;
    }
    Ok(())
}
