use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Layout, RichText, Stroke, Vec2};
use std::io::ErrorKind;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

const CHANNELS: usize = 32;
const DEFAULT_HOST: &str = "192.168.1.113";
const DEFAULT_PORT: u16 = 10023;
const ACCENT: Color32 = Color32::from_rgb(0, 111, 105);

#[derive(Clone, Debug)]
enum OscValue {
    Int(i32),
    Float(f32),
    String(String),
    Meters(Vec<f32>),
}

#[derive(Debug)]
enum Command {
    Connect(String, u16),
    Disconnect,
    Send(String, OscValue),
}

#[derive(Debug)]
enum Event {
    Status(String, bool),
    Message(String, OscValue),
}

#[derive(Clone)]
struct Channel {
    number: usize,
    name: String,
    fader: f32,
    on: bool,
    solo: bool,
    seen: bool,
    meter: f32,
    meter_seen: bool,
}

impl Channel {
    fn new(number: usize) -> Self {
        Self {
            number,
            name: format!("CH {number:02}"),
            fader: 0.75,
            on: true,
            solo: false,
            seen: false,
            meter: 0.0,
            meter_seen: false,
        }
    }
}

fn osc_string(text: &str, output: &mut Vec<u8>) {
    output.extend_from_slice(text.as_bytes());
    output.push(0);
    while output.len() % 4 != 0 {
        output.push(0);
    }
}

fn encode_osc_args(address: &str, values: &[OscValue]) -> Vec<u8> {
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

fn encode_osc(address: &str, value: Option<OscValue>) -> Vec<u8> {
    encode_osc_args(address, &value.into_iter().collect::<Vec<_>>())
}

fn read_osc_string(packet: &[u8], offset: &mut usize) -> Option<String> {
    if *offset >= packet.len() {
        return None;
    }
    let end = packet[*offset..].iter().position(|byte| *byte == 0)? + *offset;
    let value = String::from_utf8_lossy(&packet[*offset..end]).to_string();
    *offset = (end + 4) & !3;
    Some(value)
}

fn decode_osc(packet: &[u8]) -> Option<(String, OscValue)> {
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

fn send_packet(socket: &UdpSocket, mixer: SocketAddr, address: &str, value: Option<OscValue>) {
    let _ = socket.send_to(&encode_osc(address, value), mixer);
}

fn send_meter_subscription(socket: &UdpSocket, mixer: SocketAddr) {
    let packet = encode_osc_args(
        "/meters",
        &[OscValue::String("/meters/1".into()), OscValue::Int(2)],
    );
    let _ = socket.send_to(&packet, mixer);
}

fn probe_mixer(host: &str, port: u16) -> Result<(), String> {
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
    send_meter_subscription(&socket, mixer);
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

fn request_channel_state(socket: &UdpSocket, mixer: SocketAddr) {
    for channel in 1..=CHANNELS {
        let n = format!("{channel:02}");
        for path in [
            format!("/ch/{n}/config/name"),
            format!("/ch/{n}/mix/fader"),
            format!("/ch/{n}/mix/on"),
            format!("/-stat/solosw/{n}"),
        ] {
            send_packet(socket, mixer, &path, None);
        }
        thread::sleep(Duration::from_millis(5));
    }
}

fn request_initial_state(socket: &UdpSocket, mixer: SocketAddr, events: &Sender<Event>) {
    send_packet(socket, mixer, "/xremote", None);
    request_channel_state(socket, mixer);
    send_meter_subscription(socket, mixer);
    let _ = events.send(Event::Status(
        "Sincronizando canales y medidores…".into(),
        false,
    ));
}

fn network_worker(commands: Receiver<Command>, events: Sender<Event>) {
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
                send_meter_subscription(sock, address);
                last_meter_subscribe = Instant::now();
            }
            if last_full_sync.elapsed() >= Duration::from_secs(30) {
                request_channel_state(sock, address);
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

struct X32App {
    channels: Vec<Channel>,
    host: String,
    port: String,
    status: String,
    online: bool,
    bank: usize,
    commands: Sender<Command>,
    events: Receiver<Event>,
    last_fader_send: Vec<Instant>,
}

impl X32App {
    fn new() -> Self {
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        thread::spawn(move || network_worker(command_rx, event_tx));
        Self {
            channels: (1..=CHANNELS).map(Channel::new).collect(),
            host: DEFAULT_HOST.into(),
            port: DEFAULT_PORT.to_string(),
            status: "Desconectada".into(),
            online: false,
            bank: 0,
            commands: command_tx,
            events: event_rx,
            last_fader_send: vec![Instant::now(); CHANNELS],
        }
    }

    fn process_events(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Status(status, online) => {
                    self.status = status;
                    self.online = online;
                }
                Event::Message(path, value) => self.apply_message(&path, value),
            }
        }
    }

    fn apply_message(&mut self, path: &str, value: OscValue) {
        if path == "/meters/1" {
            if let OscValue::Meters(values) = value {
                for (index, level) in values.iter().take(CHANNELS).enumerate() {
                    if let Some(channel) = self.channels.get_mut(index) {
                        channel.meter = level.max(0.0);
                        channel.meter_seen = true;
                    }
                }
            }
            return;
        }
        if let Some(rest) = path.strip_prefix("/ch/") {
            let mut pieces = rest.split('/');
            if let (Some(number), Some(section), Some(parameter)) =
                (pieces.next(), pieces.next(), pieces.next())
            {
                if let Ok(number) = number.parse::<usize>() {
                    if let Some(channel) = self.channels.get_mut(number.saturating_sub(1)) {
                        match (section, parameter, value.clone()) {
                            ("config", "name", OscValue::String(name)) => {
                                channel.name = name.trim().to_string()
                            }
                            ("mix", "fader", OscValue::Float(level)) => {
                                channel.fader = level.clamp(0.0, 1.0)
                            }
                            ("mix", "on", OscValue::Int(on)) => channel.on = on != 0,
                            _ => {}
                        }
                        channel.seen = true;
                    }
                }
            }
        }
        if let Some(number) = path
            .strip_prefix("/-stat/solosw/")
            .and_then(|n| n.parse::<usize>().ok())
        {
            if let Some(channel) = self.channels.get_mut(number.saturating_sub(1)) {
                if let OscValue::Int(solo) = value {
                    channel.solo = solo != 0;
                    channel.seen = true;
                }
            }
        }
    }

    fn connect(&mut self) {
        let host = self.host.trim().to_string();
        let port = self.port.trim().parse::<u16>().unwrap_or(DEFAULT_PORT);
        let _ = self.commands.send(Command::Connect(host, port));
        self.online = false;
        self.status = "Abriendo conexión OSC…".into();
    }

    fn channel_strip(&mut self, ui: &mut egui::Ui, index: usize, strip_width: f32) {
        let channel = &mut self.channels[index];
        let number = channel.number;
        let name = if channel.name.trim().is_empty() {
            format!("CH {number:02}")
        } else {
            channel.name.clone()
        };
        let connected = self.online;
        let compact = strip_width < 68.0;
        let meter_height = (ui.ctx().content_rect().height() - 390.0).clamp(150.0, 235.0);
        let card = glass_frame(14, Color32::from_rgba_premultiplied(249, 252, 253, 248));
        let command_sender = self.commands.clone();
        let last_send = &mut self.last_fader_send[index];
        card.show(ui, |ui| {
            ui.set_min_width(strip_width);
            ui.set_max_width(strip_width);
            ui.set_min_height(meter_height + 145.0);
            ui.vertical_centered(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("CH {number:02}"))
                            .size(if compact { 9.0 } else { 11.0 })
                            .color(Color32::from_rgb(72, 91, 101)),
                    );
                    let led = if channel.seen {
                        ACCENT
                    } else {
                        Color32::from_rgb(155, 171, 177)
                    };
                    ui.add_space(if compact { 0.0 } else { 16.0 });
                    ui.painter().circle_filled(
                        ui.cursor().left_top() + Vec2::new(0.0, 6.0),
                        3.2,
                        led,
                    );
                });
                ui.add_space(8.0);
                ui.label(
                    RichText::new(if compact {
                        name.chars().take(6).collect::<String>()
                    } else {
                        name.clone()
                    })
                    .size(if compact { 10.0 } else { 12.0 })
                    .strong()
                    .color(Color32::from_rgb(25, 38, 45)),
                );
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(5.0);
                let old_fader = channel.fader;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = if compact { 4.0 } else { 8.0 };
                    let meter_width = if compact { 6.0 } else { 8.0 };
                    let (meter_rect, _) = ui.allocate_exact_size(
                        Vec2::new(meter_width, meter_height),
                        egui::Sense::hover(),
                    );
                    let painter = ui.painter();
                    painter.rect_filled(meter_rect, 2.0, Color32::from_rgb(216, 225, 228));
                    let fraction = meter_fraction(channel.meter);
                    if fraction > 0.0 {
                        let fill_height = meter_rect.height() * fraction;
                        let fill_rect = egui::Rect::from_min_max(
                            egui::pos2(meter_rect.left(), meter_rect.bottom() - fill_height),
                            meter_rect.right_bottom(),
                        );
                        let db = meter_db(channel.meter).unwrap_or(-60.0);
                        let color = if db >= 0.0 {
                            Color32::from_rgb(192, 49, 56)
                        } else if db >= -6.0 {
                            Color32::from_rgb(208, 126, 14)
                        } else {
                            Color32::from_rgb(0, 139, 107)
                        };
                        painter.rect_filled(fill_rect, 2.0, color);
                    }
                    let fader_width = if compact { strip_width - 36.0 } else { 34.0 };
                    ui.add_sized(
                        [fader_width, meter_height],
                        egui::Slider::new(&mut channel.fader, 0.0..=1.0)
                            .vertical()
                            .show_value(false)
                            .trailing_fill(true),
                    );
                });
                if connected
                    && (channel.fader - old_fader).abs() > 0.0005
                    && last_send.elapsed() >= Duration::from_millis(18)
                {
                    *last_send = Instant::now();
                    let _ = command_sender.send(Command::Send(
                        format!("/ch/{number:02}/mix/fader"),
                        OscValue::Float(channel.fader),
                    ));
                }
                ui.label(
                    RichText::new(
                        fader_db(channel.fader)
                            .map(|db| format!("{db:+.1}"))
                            .unwrap_or_else(|| "−∞".into()),
                    )
                    .monospace()
                    .size(if compact { 11.0 } else { 12.0 })
                    .color(Color32::from_rgb(49, 67, 75)),
                );
                ui.add_space(7.0);
                let mute_text = if channel.on { "MUTE" } else { "MUTED" };
                let mute_fill = if channel.on {
                    Color32::from_rgb(223, 232, 235)
                } else {
                    Color32::from_rgb(177, 45, 54)
                };
                if ui
                    .add_enabled(
                        connected,
                        egui::Button::new(
                            RichText::new(if compact {
                                if channel.on { "M" } else { "M!" }
                            } else {
                                mute_text
                            })
                            .size(12.0)
                            .strong()
                            .color(if channel.on {
                                Color32::from_rgb(36, 57, 64)
                            } else {
                                Color32::WHITE
                            }),
                        )
                        .fill(mute_fill)
                        .corner_radius(7)
                        .min_size(Vec2::new(strip_width - 20.0, 40.0)),
                    )
                    .on_hover_text("Silenciar o activar este canal")
                    .clicked()
                {
                    channel.on = !channel.on;
                    let _ = command_sender.send(Command::Send(
                        format!("/ch/{number:02}/mix/on"),
                        OscValue::Int(if channel.on { 1 } else { 0 }),
                    ));
                }
                let solo_fill = if channel.solo {
                    Color32::from_rgb(228, 172, 49)
                } else {
                    Color32::from_rgb(223, 232, 235)
                };
                if ui
                    .add_enabled(
                        connected,
                        egui::Button::new(
                            RichText::new(if compact { "S" } else { "SOLO" })
                                .size(12.0)
                                .strong()
                                .color(Color32::from_rgb(36, 57, 64)),
                        )
                        .fill(solo_fill)
                        .corner_radius(7)
                        .min_size(Vec2::new(strip_width - 20.0, 40.0)),
                    )
                    .on_hover_text("Activar o quitar solo en este canal")
                    .clicked()
                {
                    channel.solo = !channel.solo;
                    let _ = command_sender.send(Command::Send(
                        format!("/-stat/solosw/{number:02}"),
                        OscValue::Int(if channel.solo { 1 } else { 0 }),
                    ));
                }
            });
        });
    }
}

fn fader_db(value: f32) -> Option<f32> {
    if value <= 0.0 {
        None
    } else if value < 0.0625 {
        Some(value * 480.0 - 90.0)
    } else if value < 0.25 {
        Some(value * 160.0 - 70.0)
    } else if value < 0.5 {
        Some(value * 80.0 - 50.0)
    } else {
        Some(value * 40.0 - 30.0)
    }
}

fn meter_db(value: f32) -> Option<f32> {
    if value <= 0.0 {
        None
    } else {
        Some(20.0 * value.log10())
    }
}

fn meter_fraction(value: f32) -> f32 {
    meter_db(value)
        .map(|db| ((db + 60.0) / 60.0).clamp(0.0, 1.0))
        .unwrap_or(0.0)
}

fn glass_frame(radius: u8, fill: Color32) -> Frame {
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(
            1.0,
            Color32::from_rgba_premultiplied(94, 125, 137, 95),
        ))
        .corner_radius(CornerRadius::same(radius))
        .inner_margin(egui::Margin::same(10))
        .shadow(egui::Shadow {
            offset: [0, 5],
            blur: 20,
            spread: 0,
            color: Color32::from_black_alpha(22),
        })
}

impl eframe::App for X32App {
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.process_events();
        let ctx = root_ui.ctx().clone();
        ctx.request_repaint_after(Duration::from_millis(40));

        let mut style = (*ctx.style_of(egui::Theme::Light)).clone();
        style.spacing.interact_size = Vec2::new(44.0, 42.0);
        style.spacing.button_padding = Vec2::new(12.0, 9.0);
        style.spacing.item_spacing = Vec2::new(10.0, 9.0);
        ctx.set_style_of(egui::Theme::Light, style);

        let mut visuals = egui::Visuals::light();
        visuals.panel_fill = Color32::from_rgb(235, 241, 244);
        visuals.window_fill = Color32::from_rgb(246, 249, 250);
        visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(230, 238, 241);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(248, 251, 252);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(215, 234, 235);
        visuals.widgets.active.bg_fill = Color32::from_rgb(0, 111, 105);
        visuals.selection.bg_fill = Color32::from_rgb(0, 111, 105);
        visuals.override_text_color = Some(Color32::from_rgb(30, 45, 52));
        visuals.hyperlink_color = ACCENT;
        ctx.set_visuals(visuals);

        egui::Panel::top("connection_header")
            .frame(
                Frame::new()
                    .fill(Color32::from_rgba_premultiplied(251, 253, 254, 250))
                    .inner_margin(egui::Margin::symmetric(18, 12))
                    .stroke(Stroke::new(
                        1.0,
                        Color32::from_rgba_premultiplied(95, 125, 137, 65),
                    )),
            )
            .show(root_ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("X32").size(25.0).strong().color(ACCENT));
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("PANEL PERSONAL")
                                .size(14.0)
                                .strong()
                                .color(Color32::from_rgb(29, 47, 54)),
                        );
                        ui.label(
                            RichText::new("MIXER · OSC / ETHERNET")
                                .size(11.0)
                                .color(Color32::from_rgb(82, 103, 113)),
                        );
                    });
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("IP DE LA MESA")
                            .size(12.0)
                            .color(Color32::from_rgb(63, 81, 89)),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.host)
                            .desired_width(145.0)
                            .font(egui::TextStyle::Monospace),
                    );
                    ui.label(
                        RichText::new("UDP")
                            .size(10.0)
                            .color(Color32::from_rgb(172, 190, 197)),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.port)
                            .desired_width(65.0)
                            .font(egui::TextStyle::Monospace),
                    );
                    if !self.online {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Conectar").strong().color(Color32::WHITE),
                                )
                                .fill(ACCENT)
                                .corner_radius(8)
                                .min_size(Vec2::new(112.0, 42.0)),
                            )
                            .clicked()
                        {
                            self.connect();
                        }
                    } else if ui
                        .add(
                            egui::Button::new(RichText::new("Desconectar").size(13.0).strong())
                                .corner_radius(8)
                                .min_size(Vec2::new(125.0, 42.0)),
                        )
                        .clicked()
                    {
                        let _ = self.commands.send(Command::Disconnect);
                    }
                    let status_color = if self.online {
                        ACCENT
                    } else {
                        Color32::from_rgb(151, 92, 0)
                    };
                    ui.add_space(8.0);
                    ui.painter().circle_filled(
                        ui.cursor().left_top() + Vec2::new(0.0, 8.0),
                        5.0,
                        status_color,
                    );
                    ui.label(RichText::new(&self.status).size(12.0).color(status_color));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new("X32 RACK · FW 4.x")
                                .size(11.0)
                                .color(Color32::from_rgb(82, 103, 113)),
                        );
                    });
                });
            });

        egui::CentralPanel::default().frame(Frame::new().fill(Color32::from_rgb(235, 241, 244)).inner_margin(egui::Margin::symmetric(16, 14))).show(root_ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("MEZCLA EN DIRECTO").size(12.0).strong().color(ACCENT));
                    ui.heading(RichText::new("Canales de entrada").size(27.0).strong().color(Color32::from_rgb(27, 44, 51)));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let received = self.channels.iter().filter(|channel| channel.seen).count();
                    let meters = self.channels.iter().filter(|channel| channel.meter_seen).count();
                    ui.label(RichText::new(format!("ESTADO · {received}/32 CANALES · {meters}/32 MEDIDORES")).size(12.0).color(Color32::from_rgb(66, 87, 96)));
                });
            });
            ui.add_space(15.0);
            ui.horizontal_wrapped(|ui| {
                for (bank, label) in [(0, "ENTRADAS 1-16"), (1, "ENTRADAS 17-32"), (2, "VISTA GENERAL 1-32")] {
                    let selected = self.bank == bank;
                    let fill = if selected { ACCENT } else { Color32::from_rgb(252, 254, 255) };
                    let text_color = if selected { Color32::WHITE } else { Color32::from_rgb(39, 61, 69) };
                    let width = if bank == 2 { 200.0 } else { 162.0 };
                    if ui.add_sized([width, 44.0], egui::Button::new(RichText::new(label).size(13.0).strong().color(text_color)).fill(fill).corner_radius(9)).clicked() {
                        self.bank = bank;
                    }
                }
                ui.add_space(10.0);
                ui.label(RichText::new("Nombres, faders, silencios y solos sincronizados con la mesa.").size(12.0).color(Color32::from_rgb(66, 87, 96)));
            });
            ui.add_space(12.0);

            let range = if self.bank == 2 { 0..CHANNELS } else { self.bank * 16..self.bank * 16 + 16 };
            let strip_width = ((ui.available_width() - 15.0 * 4.0) / 16.0).clamp(60.0, 82.0);
            egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for index in range {
                        self.channel_strip(ui, index, strip_width);
                    }
                });
            });

            ui.add_space(12.0);
            glass_frame(12, Color32::from_rgba_premultiplied(249, 252, 253, 248)).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("VISTA DE DIRECTO").size(12.0).strong().color(ACCENT));
                    ui.label(RichText::new("Controles grandes, contraste claro y canales ajustados al ancho disponible.").size(12.0).color(Color32::from_rgb(66, 87, 96)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new("RUST  ·  EGUI  ·  OSC/UDP").size(11.0).monospace().color(Color32::from_rgb(82, 103, 113)));
                    });
                });
            });
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments
        .get(1)
        .is_some_and(|argument| argument == "--probe")
    {
        let host = arguments.get(2).map(String::as_str).unwrap_or(DEFAULT_HOST);
        match probe_mixer(host, DEFAULT_PORT) {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("X32 Personalizada")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([720.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "X32 Personalizada",
        options,
        Box::new(|_creation_context| Ok(Box::new(X32App::new()))),
    )
}
