use crate::*;
use crate::osc::*;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

fn osc_values_match(left: &OscValue, right: &OscValue) -> bool {
    match (left, right) {
        (OscValue::Int(a), OscValue::Int(b)) => a == b,
        (OscValue::Float(a), OscValue::Float(b)) => (a - b).abs() <= 0.003,
        (OscValue::String(a), OscValue::String(b)) => a == b,
        _ => false,
    }
}

pub(super) fn request_initial_state(socket: &UdpSocket, mixer: SocketAddr, events: &Sender<Event>) {
    send_packet(socket, mixer, "/xinfo", None);
    send_packet(socket, mixer, "/xremote", None);
    request_all_state(socket, mixer);
    for path in [
        "/config/solo/level",
        "/config/solo/dim",
        "/config/solo/mono",
        "/config/solo/mute",
        "/config/talk/A/level",
        "/config/talk/A/dim",
        "/config/talk/A/latch",
        "/config/talk/A/destmap",
        "/config/talk/B/level",
        "/config/talk/B/dim",
        "/config/talk/B/latch",
        "/config/talk/B/destmap",
    ] {
        send_packet(socket, mixer, path, None);
    }
    send_packet(socket, mixer, "/-prefs/rta/source", None);
    for slot in 1..=FX_ENGINES { request_fx_slot(socket, mixer, slot); }
    send_meter_subscription(socket, mixer, "/meters/0");
    send_meter_subscription(socket, mixer, "/meters/1");
    send_meter_subscription(socket, mixer, "/meters/2");
    let _ = events.send(Event::Status(
        "Sincronizando controles y medidores…".into(),
        false,
    ));
}

pub(crate) fn network_worker(commands: Receiver<Command>, events: Sender<Event>) {
    let mut socket: Option<UdpSocket> = None;
    let mut mixer: Option<SocketAddr> = None;
    let mut last_heartbeat = Instant::now();
    let mut last_meter_subscribe = Instant::now();
    let mut rta_subscribed = false;
    let mut last_rta_subscribe = Instant::now();
    let mut external_changes_suppressed_until = Instant::now() + Duration::from_secs(3);
    let mut recent_local_writes: HashMap<String, VecDeque<(OscValue, Instant)>> = HashMap::new();
    let mut last_full_sync = Instant::now();
    let mut waiting_since: Option<Instant> = None;
    let mut last_response: Option<Instant> = None;
    let mut reconnecting = false;
    let mut last_reconnect_attempt: Option<Instant> = None;
    let mut discovery: Option<(UdpSocket, Instant, Vec<MixerInfo>)> = None;
    let mut buffer = [0_u8; 2048];

    loop {
        match commands.recv_timeout(Duration::from_millis(35)) {
            Ok(Command::Connect(host, port)) => {
                recent_local_writes.clear();
                let address = format!("{host}:{port}")
                    .to_socket_addrs()
                    .ok()
                    .and_then(|mut items| items.find(SocketAddr::is_ipv4));
                match (address, UdpSocket::bind("0.0.0.0:0")) {
                    (Some(address), Ok(new_socket)) => {
                        let _ = new_socket.set_nonblocking(true);
                        socket = Some(new_socket);
                        mixer = Some(address);
                        last_heartbeat = Instant::now();
                        last_meter_subscribe = Instant::now();
                        last_full_sync = Instant::now();
                        external_changes_suppressed_until = Instant::now() + Duration::from_secs(3);
                        waiting_since = Some(Instant::now());
                        last_response = None;
                        reconnecting = false;
                        last_reconnect_attempt = None;
                        if let Some(sock) = socket.as_ref() {
                            request_initial_state(sock, address, &events);
                        }
                    }
                    (None, _) => {
                        socket = None;
                        mixer = None;
                        waiting_since = None;
                        last_response = None;
                        reconnecting = false;
                        last_reconnect_attempt = None;
                        let _ = events.send(Event::Status("IP de la mesa no válida".into(), false));
                    }
                    (_, Err(error)) => {
                        socket = None;
                        mixer = None;
                        waiting_since = None;
                        last_response = None;
                        reconnecting = false;
                        last_reconnect_attempt = None;
                        let _ = events.send(Event::Status(
                            format!("No se pudo abrir UDP: {error}"),
                            false,
                        ));
                    }
                }
            }
            Ok(Command::Disconnect) => {
                recent_local_writes.clear();
                socket = None;
                mixer = None;
                rta_subscribed = false;
                waiting_since = None;
                last_response = None;
                reconnecting = false;
                last_reconnect_attempt = None;
                let _ = events.send(Event::Status("Desconectada".into(), false));
            }
            Ok(Command::Discover) => match UdpSocket::bind("0.0.0.0:0") {
                Ok(discovery_socket) => {
                    let _ = discovery_socket.set_nonblocking(true);
                    match discovery_socket.set_broadcast(true) {
                        Ok(()) => {
                            let destination = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::BROADCAST, DEFAULT_PORT));
                            let packet = encode_osc_args("/xinfo", &[]);
                            match discovery_socket.send_to(&packet, destination) {
                                Ok(_) => discovery = Some((discovery_socket, Instant::now(), Vec::new())),
                                Err(error) => {
                                    let _ = events.send(Event::Status(format!("No se pudo buscar mesas: {error}"), mixer.is_some()));
                                }
                            }
                        }
                        Err(error) => {
                            let _ = events.send(Event::Status(format!("No se pudo activar broadcast UDP: {error}"), mixer.is_some()));
                        }
                    }
                }
                Err(error) => {
                    let _ = events.send(Event::Status(format!("No se pudo abrir UDP para buscar: {error}"), mixer.is_some()));
                }
            },
            Ok(Command::RequestBusSends(bus)) => {
                if (1..=BUSES).contains(&bus) {
                    if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
                        request_bus_sends(sock, address, bus);
                    }
                }
            }
            Ok(Command::RequestEq(channel)) => {
                if (1..=CHANNELS).contains(&channel) {
                    if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
                        request_channel_eq(sock, address, channel);
                    }
                }
            }
            Ok(Command::RequestChannelProcessing(channel)) => {
                if (1..=CHANNELS).contains(&channel) {
                    if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
                        request_channel_processing(sock, address, channel);
                    }
                }
            }
            Ok(Command::RequestBusEq(bus)) => {
                if (1..=BUSES).contains(&bus) {
                    if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
                        request_bus_eq(sock, address, bus);
                    }
                }
            }
            Ok(Command::RequestFx(slot)) => {
                if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
                    request_fx_slot(sock, address, slot);
                }
            }
            Ok(Command::RequestScenes) => {
                if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
                    // Read-only: list show metadata and request the highlighted index.
                    send_packet(sock, address, "/showdump", None);
                    send_packet(sock, address, "/-show/prepos/current", None);
                }
            }
            Ok(Command::SetRtaSubscription(enabled)) => {
                rta_subscribed = enabled;
                if enabled {
                    if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
                        send_meter_subscription(sock, address, "/meters/15");
                        last_rta_subscribe = Instant::now();
                    }
                }
            }
            Ok(Command::SetFxType(slot, effect_type)) => {
                if (1..=FX_ENGINES).contains(&slot) {
                    if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
                        send_packet(sock, address, &format!("/fx/{slot:02}/type"), Some(OscValue::Int(effect_type)));
                        thread::sleep(Duration::from_millis(80));
                        request_fx_slot(sock, address, slot);
                    }
                }
            }
            Ok(Command::Send(path, value)) => {
                if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
                    let writes = recent_local_writes.entry(path.clone()).or_default();
                    writes.push_back((value.clone(), Instant::now()));
                    while writes.len() > 48 { writes.pop_front(); }
                    send_packet(sock, address, &path, Some(value));
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }

        if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
            loop {
                match sock.recv_from(&mut buffer) {
                    Ok((length, source)) => {
                        if let Some(info) = decode_xinfo(&buffer[..length], &source.ip().to_string()) {
                            let _ = events.send(Event::MixerInfo(info));
                        }
                        let decoded = decode_osc(&buffer[..length]).or_else(|| {
                            decode_x32_node(&buffer[..length])
                                .map(|payload| ("node".to_owned(), OscValue::String(payload)))
                        });
                        if let Some((path, value)) = decoded {
                            waiting_since = None;
                            last_response = Some(Instant::now());
                            if reconnecting {
                                request_initial_state(sock, address, &events);
                                external_changes_suppressed_until = Instant::now() + Duration::from_secs(3);
                                if rta_subscribed {
                                    send_meter_subscription(sock, address, "/meters/15");
                                    last_rta_subscribe = Instant::now();
                                }
                                reconnecting = false;
                                last_full_sync = Instant::now();
                                last_meter_subscribe = Instant::now();
                            }
                            let now = Instant::now();
                            recent_local_writes.retain(|_, writes| {
                                while writes.front().is_some_and(|(_, sent)| now.duration_since(*sent) > Duration::from_millis(750)) { writes.pop_front(); }
                                !writes.is_empty()
                            });
                            let local_echo = recent_local_writes.get_mut(&path).is_some_and(|writes| {
                                if let Some(position) = writes.iter().position(|(sent, _)| osc_values_match(sent, &value)) {
                                    writes.remove(position);
                                    true
                                } else { false }
                            });
                            let external_change = !local_echo && now >= external_changes_suppressed_until;
                            let _ = events.send(Event::Message(path, value, external_change));
                            let _ =
                                events.send(Event::Status(format!("Conectada · {address}"), true));
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(_) => break,
                }
            }
            if last_heartbeat.elapsed() >= Duration::from_secs(8) {
                send_packet(sock, address, "/xremote", None);
                last_heartbeat = Instant::now();
            }
            if last_meter_subscribe.elapsed() >= Duration::from_secs(8) {
                send_meter_subscription(sock, address, "/meters/0");
                send_meter_subscription(sock, address, "/meters/1");
                send_meter_subscription(sock, address, "/meters/2");
                last_meter_subscribe = Instant::now();
            }
            if rta_subscribed && last_rta_subscribe.elapsed() >= Duration::from_secs(8) {
                send_meter_subscription(sock, address, "/meters/15");
                last_rta_subscribe = Instant::now();
            }
            if last_full_sync.elapsed() >= Duration::from_secs(30) {
                request_all_state(sock, address);
                external_changes_suppressed_until = Instant::now() + Duration::from_secs(2);
                last_full_sync = Instant::now();
            }
            let timed_out = waiting_since.is_some_and(|start| start.elapsed() >= Duration::from_secs(5))
                || last_response.is_some_and(|time| time.elapsed() >= Duration::from_secs(5));
            if timed_out && !reconnecting {
                reconnecting = true;
                waiting_since = None;
                last_reconnect_attempt = Some(Instant::now());
                let _ = events.send(Event::Status("Sin respuesta · intentando reconectar".into(), false));
                // /xinfo solo consulta identificación; no escribe parámetros de mezcla.
                send_packet(sock, address, "/xinfo", None);
            } else if reconnecting && last_reconnect_attempt.is_some_and(|time| time.elapsed() >= Duration::from_secs(3)) {
                send_packet(sock, address, "/xinfo", None);
                last_reconnect_attempt = Some(Instant::now());
            }
        }

        if let Some((discovery_socket, started, found)) = discovery.as_mut() {
            loop {
                match discovery_socket.recv_from(&mut buffer) {
                    Ok((length, source)) => {
                        if let Some(info) = decode_xinfo(&buffer[..length], &source.ip().to_string()) {
                            if !found.iter().any(|candidate| candidate.ip == info.ip) {
                                found.push(info);
                            }
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(_) => break,
                }
            }
            if started.elapsed() >= Duration::from_secs(2) {
                let results = std::mem::take(found);
                discovery = None;
                let _ = events.send(Event::Discovered(results));
            }
        }
    }
}


