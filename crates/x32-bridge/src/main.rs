use std::{net::SocketAddr, path::PathBuf};
use x32_bridge::{Config, Role};
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.iter().any(|a| a == "--serve") {
        println!(
            "Bridge apagado. Activar: --serve [--listen IP:PUERTO --allow-lan --origin ORIGEN] [--iem-bus N] [--mixer IP:PUERTO]"
        );
        return Ok(());
    }
    let option = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
    };
    let listen: SocketAddr = option("--listen").unwrap_or("127.0.0.1:8080").parse()?;
    if !listen.ip().is_loopback()
        && (!args.iter().any(|a| a == "--allow-lan") || option("--origin").is_none())
    {
        return Err("LAN requiere --allow-lan y --origin explícitos".into());
    }
    let origin = option("--origin")
        .map(str::to_owned)
        .unwrap_or_else(|| format!("http://{listen}"));
    let parsed: axum::http::Uri = origin.parse()?;
    if !matches!(parsed.scheme_str(), Some("http" | "https"))
        || parsed.authority().is_none()
        || parsed.path() != "/"
        || parsed.query().is_some()
    {
        return Err("Origen inválido".into());
    }
    let role = if let Some(bus) = option("--iem-bus") {
        let bus: u8 = bus.parse()?;
        if !(1..=16).contains(&bus) {
            return Err("Bus inválido".into());
        }
        Role::Iem(bus)
    } else {
        Role::Foh
    };
    let code = x32_bridge::token()?;
    // Ephemeral pairing code displayed only to the local operator; never in a URL.
    println!("Emparejamiento temporal (5 minutos): {code}");
    let session = if let Some(endpoint) = option("--mixer") {
        Some(x32_core::session::Session::connect(endpoint.parse()?).await?)
    } else {
        None
    };
    let listener = tokio::net::TcpListener::bind(listen).await?;
    let router = x32_bridge::router_with_session(
        Config {
            origin,
            role,
            dist: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ui/dist"),
            pairing_code: code,
        },
        session,
    );
    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
