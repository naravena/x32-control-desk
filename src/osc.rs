use crate::*;
use std::io::ErrorKind;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};
pub(super) fn apply_strip_message(strip: &mut Strip, path: &str, value: &OscValue) -> bool {
    let matched = if path == strip.name_path() {
        if let OscValue::String(name) = value {
            strip.name = name.trim().chars().take(12).collect();
        }
        true
    } else if path == strip.color_path() {
        if let OscValue::Int(color) = value {
            strip.color = (*color).clamp(0, 15);
        }
        true
    } else if path == strip.fader_path() {
        if let OscValue::Float(level) = value {
            strip.fader = level.clamp(0.0, 1.0);
        }
        true
    } else if path == strip.on_path() {
        if let OscValue::Int(on) = value {
            strip.on = *on != 0;
        }
        true
    } else if strip.solo_path().as_deref() == Some(path) {
        if let OscValue::Int(solo) = value {
            strip.solo = *solo != 0;
        }
        true
    } else {
        false
    };
    if matched {
        strip.seen = true;
    }
    matched
}

pub(super) fn osc_string(text: &str, output: &mut Vec<u8>) {
    output.extend_from_slice(text.as_bytes());
    output.push(0);
    while output.len() % 4 != 0 {
        output.push(0);
    }
}

pub(super) fn encode_osc_args(address: &str, values: &[OscValue]) -> Vec<u8> {
    let mut packet = Vec::with_capacity(64);
    osc_string(address, &mut packet);
    let mut tags = String::from(",");
    for value in values {
        tags.push(match value {
            OscValue::Int(_) => 'i',
            OscValue::Float(_) => 'f',
            OscValue::String(_) => 's',
            OscValue::Meters(_) => 'b',
        });
    }
    osc_string(&tags, &mut packet);
    for value in values {
        match value {
            OscValue::Int(number) => packet.extend_from_slice(&number.to_be_bytes()),
            OscValue::Float(number) => packet.extend_from_slice(&number.to_be_bytes()),
            OscValue::String(text) => osc_string(text, &mut packet),
            OscValue::Meters(values) => {
                let mut blob = Vec::with_capacity(4 + values.len() * 4);
                blob.extend_from_slice(&(values.len() as u32).to_le_bytes());
                for value in values {
                    blob.extend_from_slice(&value.to_le_bytes());
                }
                packet.extend_from_slice(&(blob.len() as u32).to_be_bytes());
                packet.extend_from_slice(&blob);
                while packet.len() % 4 != 0 {
                    packet.push(0);
                }
            }
        }
    }
    packet
}

pub(super) fn encode_osc(address: &str, value: Option<OscValue>) -> Vec<u8> {
    encode_osc_args(address, &value.into_iter().collect::<Vec<_>>())
}

pub(super) fn read_osc_string(packet: &[u8], offset: &mut usize) -> Option<String> {
    if *offset >= packet.len() {
        return None;
    }
    let end = packet[*offset..].iter().position(|byte| *byte == 0)? + *offset;
    let value = String::from_utf8_lossy(&packet[*offset..end]).to_string();
    *offset = (end + 4) & !3;
    Some(value)
}

pub(super) fn decode_osc(packet: &[u8]) -> Option<(String, OscValue)> {
    let mut offset = 0;
    let address = read_osc_string(packet, &mut offset)?;
    if !address.starts_with('/') {
        return None;
    }
    let tags = read_osc_string(packet, &mut offset)?;
    let first_tag = tags.chars().nth(1)?;
    let value = match first_tag {
        'i' if offset + 4 <= packet.len() => OscValue::Int(i32::from_be_bytes(
            packet[offset..offset + 4].try_into().ok()?,
        )),
        'f' if offset + 4 <= packet.len() => OscValue::Float(f32::from_be_bytes(
            packet[offset..offset + 4].try_into().ok()?,
        )),
        's' => OscValue::String(read_osc_string(packet, &mut offset)?),
        'b' if offset + 4 <= packet.len() => {
            let length = u32::from_be_bytes(packet[offset..offset + 4].try_into().ok()?) as usize;
            offset += 4;
            let blob = packet.get(offset..offset.checked_add(length)?)?;
            if blob.len() < 4 {
                return None;
            }
            let count = u32::from_le_bytes(blob[0..4].try_into().ok()?) as usize;
            if count > (blob.len() - 4) / 4 {
                return None;
            }
            let mut values = Vec::with_capacity(count);
            for chunk in blob[4..4 + count * 4].chunks_exact(4) {
                values.push(f32::from_le_bytes(chunk.try_into().ok()?));
            }
            OscValue::Meters(values)
        }
        'T' => OscValue::Int(1),
        'F' => OscValue::Int(0),
        _ => return None,
    };
    Some((address, value))
}

pub(super) fn send_packet(socket: &UdpSocket, mixer: SocketAddr, address: &str, value: Option<OscValue>) {
    let _ = socket.send_to(&encode_osc(address, value), mixer);
}

pub(super) fn send_meter_subscription(socket: &UdpSocket, mixer: SocketAddr, page: &str) {
    let packet = encode_osc_args(
        "/meters",
        &[OscValue::String(page.into()), OscValue::Int(2)],
    );
    let _ = socket.send_to(&packet, mixer);
}

pub(super) fn probe_mixer(host: &str, port: u16) -> Result<(), String> {
    let mixer = format!("{host}:{port}")
        .to_socket_addrs()
        .map_err(|error| error.to_string())?
        .find(SocketAddr::is_ipv4)
        .ok_or_else(|| "No se pudo resolver la IP de la mesa".to_string())?;
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|error| error.to_string())?;
    socket
        .set_read_timeout(Some(Duration::from_millis(250)))
        .map_err(|error| error.to_string())?;
    println!(
        "Sondeando {mixer} desde {} (solo lectura)…",
        socket.local_addr().map_err(|error| error.to_string())?
    );
    for path in ["/info", "/status", "/ch/01/mix/fader"] {
        send_packet(&socket, mixer, path, None);
    }
    send_meter_subscription(&socket, mixer, "/meters/0");
    send_meter_subscription(&socket, mixer, "/meters/2");
    let until = Instant::now() + Duration::from_secs(3);
    let mut buffer = [0_u8; 2048];
    let mut replies = 0;
    while Instant::now() < until {
        match socket.recv_from(&mut buffer) {
            Ok((length, sender)) => {
                if let Some((path, value)) = decode_osc(&buffer[..length]) {
                    match &value {
                        OscValue::Meters(levels) => println!(
                            "Respuesta de {sender}: {path} = {} valores de medidor (CH1..3: {:?})",
                            levels.len(),
                            levels.iter().take(3).collect::<Vec<_>>()
                        ),
                        _ => println!("Respuesta de {sender}: {path} = {value:?}"),
                    }
                    replies += 1;
                }
            }
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(error) => return Err(format!("Error recibiendo OSC: {error}")),
        }
    }
    if replies == 0 {
        Err("La mesa no respondió. Comprueba que X32 Edit siga conectada, la red y el permiso de entrada UDP en el Firewall de Windows.".into())
    } else {
        println!("Prueba completada: {replies} respuesta(s) OSC. No se modificó ningún parámetro.");
        Ok(())
    }
}

pub(super) fn request_all_state(socket: &UdpSocket, mixer: SocketAddr) {
    for strip in all_strips() {
        for path in [
            strip.name_path(),
            strip.color_path(),
            strip.fader_path(),
            strip.on_path(),
        ] {
            send_packet(socket, mixer, &path, None);
        }
        if let Some(path) = strip.solo_path() {
            send_packet(socket, mixer, &path, None);
        }
        thread::sleep(Duration::from_millis(2));
    }
    for route in all_routes() {
        for path in [route.source_path(), route.tap_path(), route.invert_path()] {
            send_packet(socket, mixer, &path, None);
        }
        thread::sleep(Duration::from_millis(2));
    }
}

pub(super) fn request_bus_sends(socket: &UdpSocket, mixer: SocketAddr, bus: usize) {
    for channel in 1..=CHANNELS {
        for path in [
            format!("/ch/{channel:02}/mix/{bus:02}/level"),
            format!("/ch/{channel:02}/mix/{bus:02}/on"),
        ] {
            send_packet(socket, mixer, &path, None);
        }
        thread::sleep(Duration::from_millis(2));
    }
}

pub(super) fn request_channel_eq(socket: &UdpSocket, mixer: SocketAddr, channel: usize) {
    let prefix = format!("/ch/{channel:02}");
    for path in [
        format!("{prefix}/eq/on"),
        format!("{prefix}/preamp/hpon"),
        format!("{prefix}/preamp/hpf"),
    ] {
        send_packet(socket, mixer, &path, None);
    }
    for band in 1..=4 {
        for parameter in ["on", "type", "f", "g", "q"] {
            let path = format!("{prefix}/eq/{band}/{parameter}");
            send_packet(socket, mixer, &path, None);
        }
    }
}

pub(super) fn request_bus_eq(socket: &UdpSocket, mixer: SocketAddr, bus: usize) {
    let prefix = format!("/bus/{bus:02}/eq");
    send_packet(socket, mixer, &format!("{prefix}/on"), None);
    for band in 1..=6 {
        for parameter in ["on", "type", "f", "g", "q"] {
            send_packet(socket, mixer, &format!("{prefix}/{band}/{parameter}"), None);
        }
    }
}

pub(super) fn apply_bus_eq_message(states: &mut [BusEq], bus: usize, path: &str, value: &OscValue) -> bool {
    let Some(state) = bus.checked_sub(1).and_then(|index| states.get_mut(index)) else {
        return false;
    };
    let prefix = format!("/bus/{bus:02}/eq/");
    let Some(relative) = path.strip_prefix(&prefix) else {
        return false;
    };
    let matched = if relative == "on" {
        if let OscValue::Int(on) = value {
            state.on = *on != 0;
        }
        true
    } else {
        let mut parts = relative.split('/');
        let Some(index) = parts
            .next()
            .and_then(|part| part.parse::<usize>().ok())
            .and_then(|n| n.checked_sub(1))
        else {
            return false;
        };
        let Some(parameter) = parts.next() else {
            return false;
        };
        if parts.next().is_some() {
            return false;
        }
        let Some(band) = state.bands.get_mut(index) else {
            return false;
        };
        match parameter {
            "on" => {
                if let OscValue::Int(on) = value {
                    band.on = *on != 0;
                }
                true
            }
            "type" => {
                if let OscValue::Int(kind) = value {
                    band.kind = (*kind).clamp(0, 5);
                }
                true
            }
            "f" => {
                if let OscValue::Float(raw) = value {
                    band.frequency = raw.clamp(0.0, 1.0);
                }
                true
            }
            "g" => {
                if let OscValue::Float(raw) = value {
                    band.gain = raw.clamp(0.0, 1.0);
                }
                true
            }
            "q" => {
                if let OscValue::Float(raw) = value {
                    band.q = raw.clamp(0.0, 1.0);
                }
                true
            }
            _ => false,
        }
    };
    if matched {
        state.seen = true;
    }
    matched
}

pub(super) fn request_fx_slot(socket: &UdpSocket, mixer: SocketAddr, slot: usize) {
    if !(1..=FX_ENGINES).contains(&slot) { return; }
    let prefix = format!("/fx/{slot:02}");
    for path in [format!("{prefix}/type"), format!("{prefix}/source/l"), format!("{prefix}/source/r")] {
        send_packet(socket, mixer, &path, None);
    }
    for parameter in 1..=12 {
        send_packet(socket, mixer, &format!("{prefix}/par/{parameter:02}"), None);
    }
}

pub(super) fn apply_fx_message(slots: &mut [FxSlot], path: &str, value: &OscValue) -> bool {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    if parts.len() < 3 || parts[0] != "fx" { return false; }
    let Some(slot_index) = parts[1].parse::<usize>().ok().and_then(|slot| slot.checked_sub(1)) else { return false; };
    let Some(slot) = slots.get_mut(slot_index).filter(|_| slot_index < FX_ENGINES) else { return false; };
    match parts.as_slice() {
        ["fx", _, "type"] => {
            if let OscValue::Int(effect_type) = value {
                if slot.effect_type != *effect_type { slot.parameters_seen = [false; 12]; }
                slot.effect_type = *effect_type;
                slot.type_seen = true;
                true
            } else { false }
        }
        ["fx", _, "source", "l"] => {
            if let OscValue::Int(source) = value { slot.source_left = (*source).clamp(0, 17); slot.source_seen = true; true } else { false }
        }
        ["fx", _, "source", "r"] => {
            if let OscValue::Int(source) = value { slot.source_right = (*source).clamp(0, 17); slot.source_seen = true; true } else { false }
        }
        ["fx", _, "par", parameter] => {
            let Some(index) = parameter.parse::<usize>().ok().and_then(|number| number.checked_sub(1)).filter(|index| *index < 12) else { return false; };
            match value {
                OscValue::Int(raw) => { slot.parameters[index] = *raw as f32; slot.parameter_int[index] = true; }
                OscValue::Float(raw) => { slot.parameters[index] = *raw; slot.parameter_int[index] = false; }
                _ => return false,
            }
            slot.parameters_seen[index] = true;
            true
        }
        _ => false,
    }
}

pub(super) fn request_channel_processing(socket: &UdpSocket, mixer: SocketAddr, channel: usize) {
    let prefix = format!("/ch/{channel:02}");
    for path in [
        "preamp/trim",
        "preamp/invert",
        "mix/pan",
        "grp/dca",
        "grp/mute",
        "gate/on",
        "gate/mode",
        "gate/thr",
        "gate/range",
        "gate/attack",
        "gate/hold",
        "gate/release",
        "dyn/on",
        "dyn/mode",
        "dyn/det",
        "dyn/env",
        "dyn/thr",
        "dyn/ratio",
        "dyn/knee",
        "dyn/mgain",
        "dyn/attack",
        "dyn/hold",
        "dyn/release",
        "dyn/mix",
        "dyn/auto",
    ] {
        send_packet(socket, mixer, &format!("{prefix}/{path}"), None);
    }
}

pub(super) fn apply_channel_processing_message(
    states: &mut [ChannelProcessing],
    channel: usize,
    path: &str,
    value: &OscValue,
) -> bool {
    let Some(state) = channel
        .checked_sub(1)
        .and_then(|index| states.get_mut(index))
    else {
        return false;
    };
    let prefix = format!("/ch/{channel:02}/");
    let Some(relative) = path.strip_prefix(&prefix) else {
        return false;
    };
    let matched = match relative {
        "preamp/trim" => {
            if let OscValue::Float(raw) = value {
                state.trim = raw.clamp(0.0, 1.0);
            }
            true
        }
        "preamp/invert" => {
            if let OscValue::Int(on) = value {
                state.invert = *on != 0;
            }
            true
        }
        "mix/pan" => {
            if let OscValue::Float(raw) = value {
                state.pan = raw.clamp(0.0, 1.0);
            }
            true
        }
        "grp/dca" => {
            if let OscValue::Int(mask) = value {
                state.dca_mask = *mask & 0xff;
            }
            true
        }
        "grp/mute" => {
            if let OscValue::Int(mask) = value {
                state.mute_mask = *mask & 0x3f;
            }
            true
        }
        "gate/on" => {
            if let OscValue::Int(on) = value {
                state.gate.on = *on != 0;
            }
            true
        }
        "gate/mode" => {
            if let OscValue::Int(mode) = value {
                state.gate.mode = (*mode).clamp(0, 4);
            }
            true
        }
        "gate/thr" => {
            if let OscValue::Float(raw) = value {
                state.gate.threshold = raw.clamp(0.0, 1.0);
            }
            true
        }
        "gate/range" => {
            if let OscValue::Float(raw) = value {
                state.gate.range = raw.clamp(0.0, 1.0);
            }
            true
        }
        "gate/attack" => {
            if let OscValue::Float(raw) = value {
                state.gate.attack = raw.clamp(0.0, 1.0);
            }
            true
        }
        "gate/hold" => {
            if let OscValue::Float(raw) = value {
                state.gate.hold = raw.clamp(0.0, 1.0);
            }
            true
        }
        "gate/release" => {
            if let OscValue::Float(raw) = value {
                state.gate.release = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/on" => {
            if let OscValue::Int(on) = value {
                state.dynamics.on = *on != 0;
            }
            true
        }
        "dyn/mode" => {
            if let OscValue::Int(mode) = value {
                state.dynamics.mode = (*mode).clamp(0, 1);
            }
            true
        }
        "dyn/det" => {
            if let OscValue::Int(detector) = value {
                state.dynamics.detector = (*detector).clamp(0, 1);
            }
            true
        }
        "dyn/env" => {
            if let OscValue::Int(envelope) = value {
                state.dynamics.envelope = (*envelope).clamp(0, 1);
            }
            true
        }
        "dyn/thr" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.threshold = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/ratio" => {
            if let OscValue::Int(ratio) = value {
                state.dynamics.ratio = (*ratio).clamp(0, 11);
            }
            true
        }
        "dyn/knee" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.knee = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/mgain" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.makeup = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/attack" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.attack = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/hold" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.hold = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/release" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.release = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/mix" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.mix = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/auto" => {
            if let OscValue::Int(on) = value {
                state.dynamics.auto = *on != 0;
            }
            true
        }
        _ => false,
    };
    if matched {
        state.seen = true;
    }
    matched
}

pub(super) fn linear_from_raw(raw: f32, minimum: f32, maximum: f32) -> f32 {
    minimum + raw.clamp(0.0, 1.0) * (maximum - minimum)
}

pub(super) fn linear_to_raw(value: f32, minimum: f32, maximum: f32) -> f32 {
    ((value.clamp(minimum, maximum) - minimum) / (maximum - minimum)).clamp(0.0, 1.0)
}

pub(super) fn logarithmic_from_raw(raw: f32, minimum: f32, maximum: f32) -> f32 {
    minimum * (maximum / minimum).powf(raw.clamp(0.0, 1.0))
}

pub(super) fn logarithmic_to_raw(value: f32, minimum: f32, maximum: f32) -> f32 {
    (value.clamp(minimum, maximum) / minimum).ln() / (maximum / minimum).ln()
}

pub(super) fn channel_eq_messages(channel: usize, state: &ChannelEq) -> Vec<(String, OscValue)> {
    let prefix = format!("/ch/{channel:02}");
    let mut messages = vec![
        (
            format!("{prefix}/eq/on"),
            OscValue::Int(i32::from(state.eq_on)),
        ),
        (
            format!("{prefix}/preamp/hpon"),
            OscValue::Int(i32::from(state.hpf_on)),
        ),
        (
            format!("{prefix}/preamp/hpf"),
            OscValue::Float(state.hpf.clamp(0.0, 1.0)),
        ),
    ];
    for (index, band) in state.bands.iter().enumerate() {
        let band_prefix = format!("{prefix}/eq/{}", index + 1);
        messages.extend([
            (
                format!("{band_prefix}/on"),
                OscValue::Int(i32::from(band.on)),
            ),
            (
                format!("{band_prefix}/type"),
                OscValue::Int(band.kind.clamp(0, 5)),
            ),
            (
                format!("{band_prefix}/f"),
                OscValue::Float(band.frequency.clamp(0.0, 1.0)),
            ),
            (
                format!("{band_prefix}/g"),
                OscValue::Float(band.gain.clamp(0.0, 1.0)),
            ),
            (
                format!("{band_prefix}/q"),
                OscValue::Float(band.q.clamp(0.0, 1.0)),
            ),
        ]);
    }
    messages
}

pub(super) fn channel_processing_messages(
    channel: usize,
    state: &ChannelProcessing,
) -> Vec<(String, OscValue)> {
    let prefix = format!("/ch/{channel:02}");
    vec![
        (format!("{prefix}/preamp/trim"), OscValue::Float(state.trim)),
        (
            format!("{prefix}/preamp/invert"),
            OscValue::Int(i32::from(state.invert)),
        ),
        (format!("{prefix}/mix/pan"), OscValue::Float(state.pan)),
        (format!("{prefix}/grp/dca"), OscValue::Int(state.dca_mask)),
        (format!("{prefix}/grp/mute"), OscValue::Int(state.mute_mask)),
        (
            format!("{prefix}/gate/on"),
            OscValue::Int(i32::from(state.gate.on)),
        ),
        (
            format!("{prefix}/gate/mode"),
            OscValue::Int(state.gate.mode),
        ),
        (
            format!("{prefix}/gate/thr"),
            OscValue::Float(state.gate.threshold),
        ),
        (
            format!("{prefix}/gate/range"),
            OscValue::Float(state.gate.range),
        ),
        (
            format!("{prefix}/gate/attack"),
            OscValue::Float(state.gate.attack),
        ),
        (
            format!("{prefix}/gate/hold"),
            OscValue::Float(state.gate.hold),
        ),
        (
            format!("{prefix}/gate/release"),
            OscValue::Float(state.gate.release),
        ),
        (
            format!("{prefix}/dyn/on"),
            OscValue::Int(i32::from(state.dynamics.on)),
        ),
        (
            format!("{prefix}/dyn/mode"),
            OscValue::Int(state.dynamics.mode),
        ),
        (
            format!("{prefix}/dyn/det"),
            OscValue::Int(state.dynamics.detector),
        ),
        (
            format!("{prefix}/dyn/env"),
            OscValue::Int(state.dynamics.envelope),
        ),
        (
            format!("{prefix}/dyn/thr"),
            OscValue::Float(state.dynamics.threshold),
        ),
        (
            format!("{prefix}/dyn/ratio"),
            OscValue::Int(state.dynamics.ratio),
        ),
        (
            format!("{prefix}/dyn/knee"),
            OscValue::Float(state.dynamics.knee),
        ),
        (
            format!("{prefix}/dyn/mgain"),
            OscValue::Float(state.dynamics.makeup),
        ),
        (
            format!("{prefix}/dyn/attack"),
            OscValue::Float(state.dynamics.attack),
        ),
        (
            format!("{prefix}/dyn/hold"),
            OscValue::Float(state.dynamics.hold),
        ),
        (
            format!("{prefix}/dyn/release"),
            OscValue::Float(state.dynamics.release),
        ),
        (
            format!("{prefix}/dyn/mix"),
            OscValue::Float(state.dynamics.mix),
        ),
        (
            format!("{prefix}/dyn/auto"),
            OscValue::Int(i32::from(state.dynamics.auto)),
        ),
    ]
}

pub(super) fn apply_channel_eq_message(
    states: &mut [ChannelEq],
    channel: usize,
    path: &str,
    value: &OscValue,
) -> bool {
    let Some(state) = channel
        .checked_sub(1)
        .and_then(|index| states.get_mut(index))
    else {
        return false;
    };
    let prefix = format!("/ch/{channel:02}/");
    let Some(relative) = path.strip_prefix(&prefix) else {
        return false;
    };
    let matched = match relative {
        "eq/on" => {
            if let OscValue::Int(on) = value {
                state.eq_on = *on != 0;
            }
            true
        }
        "preamp/hpon" => {
            if let OscValue::Int(on) = value {
                state.hpf_on = *on != 0;
            }
            true
        }
        "preamp/hpf" => {
            if let OscValue::Float(frequency) = value {
                state.hpf = frequency.clamp(0.0, 1.0);
            }
            true
        }
        _ => {
            let Some(remainder) = relative.strip_prefix("eq/") else {
                return false;
            };
            let mut parts = remainder.split('/');
            let Some(band_number) = parts.next().and_then(|part| part.parse::<usize>().ok()) else {
                return false;
            };
            let Some(parameter) = parts.next() else {
                return false;
            };
            if parts.next().is_some() {
                return false;
            }
            let Some(band) = band_number
                .checked_sub(1)
                .and_then(|index| state.bands.get_mut(index))
            else {
                return false;
            };
            match parameter {
                "on" => {
                    if let OscValue::Int(on) = value {
                        band.on = *on != 0;
                    }
                    true
                }
                "type" => {
                    if let OscValue::Int(kind) = value {
                        band.kind = (*kind).clamp(0, 5);
                    }
                    true
                }
                "f" => {
                    if let OscValue::Float(frequency) = value {
                        band.frequency = frequency.clamp(0.0, 1.0);
                    }
                    true
                }
                "g" => {
                    if let OscValue::Float(gain) = value {
                        band.gain = gain.clamp(0.0, 1.0);
                    }
                    true
                }
                "q" => {
                    if let OscValue::Float(q) = value {
                        band.q = q.clamp(0.0, 1.0);
                    }
                    true
                }
                _ => false,
            }
        }
    };
    if matched {
        state.seen = true;
    }
    matched
}

pub(super) fn eq_frequency_from_raw(raw: f32, minimum: f32, maximum: f32) -> f32 {
    minimum * (maximum / minimum).powf(raw.clamp(0.0, 1.0))
}

pub(super) fn eq_frequency_to_raw(frequency: f32, minimum: f32, maximum: f32) -> f32 {
    (frequency.clamp(minimum, maximum) / minimum).ln() / (maximum / minimum).ln()
}

pub(super) fn eq_gain_from_raw(raw: f32) -> f32 {
    raw.clamp(0.0, 1.0) * 30.0 - 15.0
}

pub(super) fn eq_gain_to_raw(gain: f32) -> f32 {
    (gain.clamp(-15.0, 15.0) + 15.0) / 30.0
}

pub(super) fn eq_q_from_raw(raw: f32) -> f32 {
    10.0 * 0.03_f32.powf(raw.clamp(0.0, 1.0))
}

pub(super) fn eq_q_to_raw(q: f32) -> f32 {
    (q.clamp(0.3, 10.0) / 10.0).ln() / 0.03_f32.ln()
}

pub(super) fn eq_band_type_name(kind: i32) -> &'static str {
    match kind {
        0 => "Corte graves",
        1 => "Shelf graves",
        2 => "Parametrico",
        3 => "Vintage",
        4 => "Shelf agudos",
        5 => "Corte agudos",
        _ => "Parametrico",
    }
}

pub(super) fn request_initial_state(socket: &UdpSocket, mixer: SocketAddr, events: &Sender<Event>) {
    send_packet(socket, mixer, "/xremote", None);
    request_all_state(socket, mixer);
    for slot in 1..=FX_ENGINES { request_fx_slot(socket, mixer, slot); }
    send_meter_subscription(socket, mixer, "/meters/0");
    send_meter_subscription(socket, mixer, "/meters/2");
    let _ = events.send(Event::Status(
        "Sincronizando controles y medidores…".into(),
        false,
    ));
}

pub(super) fn network_worker(commands: Receiver<Command>, events: Sender<Event>) {
    let mut socket: Option<UdpSocket> = None;
    let mut mixer: Option<SocketAddr> = None;
    let mut last_heartbeat = Instant::now();
    let mut last_meter_subscribe = Instant::now();
    let mut last_full_sync = Instant::now();
    let mut waiting_since: Option<Instant> = None;
    let mut last_response: Option<Instant> = None;
    let mut buffer = [0_u8; 2048];

    loop {
        match commands.recv_timeout(Duration::from_millis(35)) {
            Ok(Command::Connect(host, port)) => {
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
                        waiting_since = Some(Instant::now());
                        last_response = None;
                        if let Some(sock) = socket.as_ref() {
                            request_initial_state(sock, address, &events);
                        }
                    }
                    (None, _) => {
                        socket = None;
                        mixer = None;
                        waiting_since = None;
                        last_response = None;
                        let _ = events.send(Event::Status("IP de la mesa no válida".into(), false));
                    }
                    (_, Err(error)) => {
                        socket = None;
                        mixer = None;
                        waiting_since = None;
                        last_response = None;
                        let _ = events.send(Event::Status(
                            format!("No se pudo abrir UDP: {error}"),
                            false,
                        ));
                    }
                }
            }
            Ok(Command::Disconnect) => {
                socket = None;
                mixer = None;
                waiting_since = None;
                last_response = None;
                let _ = events.send(Event::Status("Desconectada".into(), false));
            }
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
                    send_packet(sock, address, &path, Some(value));
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }

        if let (Some(sock), Some(address)) = (socket.as_ref(), mixer) {
            loop {
                match sock.recv_from(&mut buffer) {
                    Ok((length, _source)) => {
                        if let Some((path, value)) = decode_osc(&buffer[..length]) {
                            waiting_since = None;
                            last_response = Some(Instant::now());
                            let _ = events.send(Event::Message(path, value));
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
                send_meter_subscription(sock, address, "/meters/2");
                last_meter_subscribe = Instant::now();
            }
            if last_full_sync.elapsed() >= Duration::from_secs(30) {
                request_all_state(sock, address);
                last_full_sync = Instant::now();
            }
            if waiting_since.is_some_and(|start| start.elapsed() >= Duration::from_secs(4)) {
                waiting_since = None;
                let _ = events.send(Event::Status(
                    "Sin respuesta OSC · revisa red/IP".into(),
                    false,
                ));
            }
            if last_response.is_some_and(|time| time.elapsed() >= Duration::from_secs(20)) {
                last_response = None;
                let _ = events.send(Event::Status("Se perdió la respuesta OSC".into(), false));
            }
        }
    }
}
