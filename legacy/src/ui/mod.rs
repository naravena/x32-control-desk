use crate::*;
use crate::osc::*;
use crate::presets::*;
use crate::theme::{self, *};
use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Layout, RichText, Stroke, Vec2};
use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

mod eq_graph;
mod mixer;
mod fx_rack;
mod output;
mod processing;
use eq_graph::{EqGraphEdit, draw_eq_graph};
fn update_meter(strip: &mut Strip, raw: f32) {
    let now = Instant::now();
    let raw = raw.max(0.0);
    let dt = now.duration_since(strip.meter_updated_at).as_secs_f32().clamp(0.0, 1.0);
    let tau = if raw > strip.meter { 0.020 } else { 0.300 };
    let alpha = 1.0 - (-dt / tau).exp();
    strip.meter += (raw - strip.meter) * alpha;
    if raw >= strip.meter_peak {
        strip.meter_peak = raw;
        strip.meter_peak_until = now + Duration::from_millis(1500);
    } else if now >= strip.meter_peak_until {
        strip.meter_peak += (raw - strip.meter_peak) * (1.0 - (-dt / 0.300).exp());
    }
    if raw >= 1.0 { strip.clip = true; }
    strip.meter_updated_at = now;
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

fn level_raw_from_db(db: f32) -> f32 {
    let db = db.clamp(-90.0, 10.0);
    if db < -60.0 {
        (db + 90.0) / 480.0
    } else if db < -30.0 {
        (db + 70.0) / 160.0
    } else if db < -10.0 {
        (db + 50.0) / 80.0
    } else {
        (db + 30.0) / 40.0
    }
}

fn parse_quoted_field(input: &str) -> Option<(String, &str)> {
    let input = input.trim_start();
    if !input.starts_with('"') { return None; }
    let mut value = String::new();
    let mut escaped = false;
    for (offset, character) in input.char_indices().skip(1) {
        if escaped {
            value.push(character);
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == '"' {
            return Some((value, &input[offset + character.len_utf8()..]));
        } else {
            value.push(character);
        }
    }
    None
}

fn parse_showdump_node(payload: &str) -> (Option<String>, Vec<SceneInfo>) {
    let mut show_name = None;
    let mut scenes = Vec::new();
    for line in payload.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if let Some(fields) = line.strip_prefix("/-show/showfile/show ") {
            show_name = parse_quoted_field(fields).map(|(name, _)| name);
            continue;
        }
        let Some(fields) = line.strip_prefix("/-show/showfile/scene/") else { continue };
        let Some((index_text, fields)) = fields.split_once(' ') else { continue };
        if index_text.len() != 3 { continue; }
        let Ok(index) = index_text.parse::<usize>() else { continue };
        if index > 99 { continue; }
        let Some((name, fields)) = parse_quoted_field(fields) else { continue };
        let Some((notes, _)) = parse_quoted_field(fields) else { continue };
        scenes.push(SceneInfo { index, name, notes });
    }
    (show_name, scenes)
}

fn reduction_db(ratio: f32) -> f32 {
    if ratio >= 1.0 { 0.0 } else { (-20.0 * ratio.max(0.001).log10()).clamp(0.0, 60.0) }
}

fn blend_color(start: Color32, end: Color32, progress: f32) -> Color32 {
    let progress = progress.clamp(0.0, 1.0);
    Color32::from_rgb(
        egui::lerp(start.r() as f32..=end.r() as f32, progress).round() as u8,
        egui::lerp(start.g() as f32..=end.g() as f32, progress).round() as u8,
        egui::lerp(start.b() as f32..=end.b() as f32, progress).round() as u8,
    )
}

fn wheel_adjust_numeric(
    ui: &egui::Ui,
    response: &egui::Response,
    value: &mut f32,
    min: f32,
    max: f32,
    step: f32,
    logarithmic: bool,
) -> bool {
    if !ui.is_enabled() || !response.hovered() { return false; }
    let (wheel, modifiers) = ui.input(|input| {
        let wheel = input.raw.events.iter().filter_map(|event| {
            if let egui::Event::MouseWheel { delta, .. } = event { Some(delta.y) } else { None }
        }).sum::<f32>();
        (wheel, input.modifiers)
    });
    if wheel.abs() <= f32::EPSILON { return false; }
    if logarithmic {
        let factor = if modifiers.ctrl { 1.5 } else if modifiers.shift { 1.02 } else { 1.10 };
        *value = if wheel > 0.0 { *value / factor } else { *value * factor };
    } else {
        let amount = if modifiers.ctrl { step * 10.0 } else if modifiers.shift { step * 0.1 } else { step };
        *value += if wheel > 0.0 { -amount } else { amount };
    }
    *value = value.clamp(min, max);
    true
}

fn rta_sources() -> Vec<(i32, String)> {
    let mut sources: Vec<_> = (0..CHANNELS).map(|index| (index as i32 + 2, format!("Canal {:02}", index + 1))).collect();
    sources.extend((0..BUSES).map(|index| (index as i32 + 50, format!("Bus {:02}", index + 1))));
    sources.push((72, "Main L/R".into()));
    sources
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
        .stroke(Stroke::new(1.0, theme().outline))
        .corner_radius(CornerRadius::same(radius))
        .inner_margin(egui::Margin::same(12))
        .shadow(if theme().dark { egui::Shadow::NONE } else { egui::Shadow {
            offset: [0, 5],
            blur: 14,
            spread: 0,
            color: theme().shadow_tint,
        }})
}

fn liquid_glass_frame(radius: u8) -> Frame {
    Frame::new()
        .fill(theme().surface)
        .stroke(Stroke::new(
            1.0,
            theme().outline,
        ))
        .corner_radius(CornerRadius::same(radius))
        .inner_margin(egui::Margin::same(12))
        .shadow(if theme().dark { egui::Shadow::NONE } else { egui::Shadow {
            offset: [0, 7],
            blur: 22,
            spread: 0,
            color: theme().shadow_tint,
        }})
}


pub(super) struct X32App {
    strips: Vec<Strip>,
    channel_eq: Vec<ChannelEq>,
    bus_eq: Vec<BusEq>,
    fx_slots: Vec<FxSlot>,
    selected_fx_slot: usize,
    channel_processing: Vec<ChannelProcessing>,
    send_strips: Vec<Strip>,
    eq_presets: Vec<EqPreset>,
    selected_eq_preset: usize,
    selected_eq_band: usize,
    new_eq_preset_name: String,
    selected_bus_eq_band: usize,
    channel_presets: Vec<ChannelPreset>,
    selected_channel_preset: usize,
    new_channel_preset_name: String,
    include_channel_identity_in_preset: bool,
    routes: Vec<OutputRoute>,
    host: String,
    port: String,
    status: String,
    online: bool,
    mixer_info: Option<MixerInfo>,
    discovered_mixers: Vec<MixerInfo>,
    selected_discovered_mixer: Option<usize>,
    discovery_status: String,
    monitor_state: MonitorState,
    talkback_paths: [TalkbackPathState; 2],
    scene_entries: BTreeMap<usize, SceneInfo>,
    scene_show_name: Option<String>,
    scene_highlighted_index: Option<i32>,
    selected_scene_index: Option<usize>,
    scene_loading: bool,
    scene_last_reply: Option<Instant>,
    rta_source: i32,
    rta_source_seen: bool,
    rta_values: Vec<f32>,
    rta_seen: bool,
    rta_subscription_active: bool,
    external_changes: HashMap<String, Instant>,
    layer: Layer,
    send_bus: usize,
    sends_on_fader: bool,
    settings: UiSettings,
    settings_open: bool,
    processing_panel_open: bool,
    rename_target: Option<usize>,
    rename_draft: String,
    eq_open: Option<usize>,
    bus_eq_open: Option<usize>,
    selected_processing_channel: usize,
    selected_strip: usize,
    preamp_open: Option<usize>,
    gate_open: Option<usize>,
    dynamics_open: Option<usize>,
    commands: Sender<Command>,
    events: Receiver<Event>,
    last_fader_send: Vec<Instant>,
    mute_groups: [bool; 6],
}

impl X32App {
    fn layer_tab_button(&self, ui: &mut egui::Ui, layer: Layer, width: f32) -> bool {
        let selected = self.layer == layer;
        let progress = ui.ctx().animate_bool(ui.make_persistent_id(("layer_tab", layer.label())), selected);
        let label = if width < 100.0 {
            match layer {
                Layer::AuxIn => "Entr. aux",
                Layer::FxReturns => "Ret. FX",
                Layer::FxRack => "Rack FX",
                Layer::Buses => "Buses",
                Layer::MainMatrix => "Main/MTX",
                Layer::Ultranet => "P16",
                Layer::XlrOut => "XLR",
                Layer::AuxOut => "Sal. aux",
                _ => layer.label(),
            }
        } else {
            layer.label()
        };
        let label_size = if width < 100.0 { 12.0 } else { 13.0 };
        let blend = |from: Color32, to: Color32| Color32::from_rgb(
            egui::lerp(from.r() as f32..=to.r() as f32, progress).round() as u8,
            egui::lerp(from.g() as f32..=to.g() as f32, progress).round() as u8,
            egui::lerp(from.b() as f32..=to.b() as f32, progress).round() as u8,
        );
        ui.add_sized(
            [width, 48.0],
            egui::Button::new(RichText::new(label).size(text_size(label_size)).strong().color(blend(theme().text_secondary, theme().on_accent)))
                .fill(blend(theme().surface, theme().accent))
                .stroke(Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { theme().selection } else { theme().outline_bright }))
                .corner_radius(14),
        ).clicked()
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open { return; }
        let screen = ctx.content_rect();
        let max_width = (screen.width() - 24.0).clamp(320.0, 620.0);
        let max_height = (screen.height() - 96.0).clamp(280.0, 620.0);
        let mut open = true;
        egui::Window::new("Ajustes de interfaz")
            .open(&mut open)
            .resizable(true)
            .default_pos(egui::pos2(screen.right() - max_width - 12.0, screen.top() + 16.0))
            .default_size([max_width.min(560.0), max_height.min(440.0)])
            .max_size([max_width, max_height])
            .vscroll(true)
            .show(ctx, |ui| {
                let before = self.settings;
                ui.checkbox(&mut self.settings.reduce_animations, "Reducir animaciones")
                    .on_hover_text("Desactiva transiciones y pulsos visuales; los medidores siguen actualizándose.");
                ui.label("Los ajustes se guardan automáticamente.");
                ui.horizontal(|ui| {
                    ui.label("Tema");
                    ui.selectable_value(&mut self.settings.dark_theme, true, "Oscuro");
                    ui.selectable_value(&mut self.settings.dark_theme, false, "Claro");
                });
                let response = ui.add(egui::Slider::new(&mut self.settings.ui_scale, 0.8..=1.5).step_by(0.05).text("Escala de interfaz").suffix("×"));
                let _ = wheel_adjust_numeric(ui, &response, &mut self.settings.ui_scale, 0.8, 1.5, 0.05, false);
                let response = ui.add(egui::Slider::new(&mut self.settings.text_scale, 0.85..=1.5).step_by(0.05).text("Tamaño de texto").suffix("×"));
                let _ = wheel_adjust_numeric(ui, &response, &mut self.settings.text_scale, 0.85, 1.5, 0.05, false);
                let response = ui.add(egui::Slider::new(&mut self.settings.button_height, 40.0..=72.0).text("Botones (alto)").suffix(" px"));
                let _ = wheel_adjust_numeric(ui, &response, &mut self.settings.button_height, 40.0, 72.0, 1.0, false);
                let response = ui.add(egui::Slider::new(&mut self.settings.fader_width, 16.0..=48.0).text("Fader (ancho)").suffix(" px"));
                let _ = wheel_adjust_numeric(ui, &response, &mut self.settings.fader_width, 16.0, 48.0, 1.0, false);
                let response = ui.add(egui::Slider::new(&mut self.settings.fader_knob_diameter, 20.0..=64.0).text("Pomo del fader").suffix(" px"));
                let _ = wheel_adjust_numeric(ui, &response, &mut self.settings.fader_knob_diameter, 20.0, 64.0, 1.0, false);
                response.on_hover_text("Ajusta el diámetro del pomo; la pista gana el ancho necesario automáticamente.");
                let response = ui.add(egui::Slider::new(&mut self.settings.fader_height, 150.0..=360.0).text("Fader (alto)").suffix(" px"));
                let _ = wheel_adjust_numeric(ui, &response, &mut self.settings.fader_height, 150.0, 360.0, 2.0, false);
                let response = ui.add(egui::Slider::new(&mut self.settings.channel_width, 60.0..=120.0).text("Pista (ancho)").suffix(" px"));
                let _ = wheel_adjust_numeric(ui, &response, &mut self.settings.channel_width, 60.0, 120.0, 1.0, false);
                if (before.ui_scale - self.settings.ui_scale).abs() > 0.01
                    || before.dark_theme != self.settings.dark_theme
                    || before.reduce_animations != self.settings.reduce_animations
                    || (before.text_scale - self.settings.text_scale).abs() > 0.01
                    || (before.button_height - self.settings.button_height).abs() > 0.1
                    || (before.fader_width - self.settings.fader_width).abs() > 0.1
                    || (before.fader_knob_diameter - self.settings.fader_knob_diameter).abs() > 0.1
                    || (before.fader_height - self.settings.fader_height).abs() > 0.1
                    || (before.channel_width - self.settings.channel_width).abs() > 0.1
                {
                    save_ui_settings(self.settings);
                }
                if ui.button("Restablecer tamaños de interfaz").clicked() {
                    self.settings = UiSettings::default();
                    save_ui_settings(self.settings);
                }
            });
        self.settings_open = open;
    }

    pub(super) fn new() -> Self {
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        thread::spawn(move || network_worker(command_rx, event_tx));
        let mut send_strips: Vec<Strip> = (1..=CHANNELS)
            .map(|number| Strip::new(StripKind::Input, number))
            .collect();
        for strip in &mut send_strips {
            strip.send_target = Some(1);
            strip.fader = 0.0;
            strip.on = false;
        }
        let strips = all_strips();
        let settings = load_ui_settings();
        let eq_presets = load_eq_presets();
        let channel_presets = load_channel_presets();
        Self {
            last_fader_send: vec![Instant::now(); strips.len() + send_strips.len()],
            mute_groups: [false; 6],
            strips,
            channel_eq: (0..CHANNELS).map(|_| ChannelEq::new()).collect(),
            bus_eq: (0..BUSES).map(|_| BusEq::new()).collect(),
            fx_slots: (0..FX_ENGINES).map(|_| FxSlot::new()).collect(),
            selected_fx_slot: 0,
            channel_processing: (0..CHANNELS).map(|_| ChannelProcessing::new()).collect(),
            send_strips,
            eq_presets,
            selected_eq_preset: 0,
            selected_eq_band: 0,
            new_eq_preset_name: String::new(),
            selected_bus_eq_band: 0,
            channel_presets,
            selected_channel_preset: 0,
            new_channel_preset_name: String::new(),
            include_channel_identity_in_preset: false,
            routes: all_routes(),
            host: load_last_host().unwrap_or_else(|| DEFAULT_HOST.into()),
            port: DEFAULT_PORT.to_string(),
            status: "Desconectada".into(),
            online: false,
            mixer_info: None,
            discovered_mixers: Vec::new(),
            selected_discovered_mixer: None,
            discovery_status: String::new(),
            monitor_state: MonitorState::new(),
            talkback_paths: [TalkbackPathState::new(), TalkbackPathState::new()],
            scene_entries: BTreeMap::new(),
            scene_show_name: None,
            scene_highlighted_index: None,
            selected_scene_index: None,
            scene_loading: false,
            scene_last_reply: None,
            rta_source: 2,
            rta_source_seen: false,
            rta_values: vec![-128.0; 100],
            rta_seen: false,
            rta_subscription_active: false,
            external_changes: HashMap::new(),
            layer: Layer::Inputs,
            send_bus: 1,
            sends_on_fader: false,
            settings,
            settings_open: false,
            processing_panel_open: false,
            rename_target: None,
            rename_draft: String::new(),
            eq_open: None,
            bus_eq_open: None,
            selected_processing_channel: 0,
            selected_strip: 0,
            preamp_open: None,
            gate_open: None,
            dynamics_open: None,
            commands: command_tx,
            events: event_rx,
        }
    }

    fn process_events(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Status(status, online) => {
                    self.status = status;
                    self.online = online;
                }
                Event::Message(path, value, external) => self.apply_message(&path, value, external),
                Event::MixerInfo(info) => self.mixer_info = Some(info),
                Event::Discovered(mixers) => {
                    self.discovery_status = if mixers.is_empty() {
                        "No se encontraron mesas en la red local".into()
                    } else {
                        format!("{} mesa(s) encontrada(s)", mixers.len())
                    };
                    self.discovered_mixers = mixers;
                    self.selected_discovered_mixer = None;
                }
            }
        }
    }

    fn apply_message(&mut self, path: &str, value: OscValue, external: bool) {
        if external && !path.starts_with("/meters/") && path != "node" && path != "/-show/prepos/current" {
            self.external_changes.insert(path.to_owned(), Instant::now());
        }
        if path == "node" {
            if let OscValue::String(payload) = &value {
                let (show_name, scenes) = parse_showdump_node(payload);
                if let Some(name) = show_name { self.scene_show_name = Some(name); }
                for scene in scenes { self.scene_entries.insert(scene.index, scene); }
                self.scene_last_reply = Some(Instant::now());
            }
        } else if path == "/-show/prepos/current" {
            if let OscValue::Int(index) = &value {
                self.scene_highlighted_index = Some(*index);
            }
        } else if path == "/-prefs/rta/source" {
            if let OscValue::Int(source) = &value {
                if (0..=73).contains(source) {
                    self.rta_source = *source;
                    self.rta_source_seen = true;
                }
            }
        }
        match path {
            "/config/solo/level" => if let OscValue::Float(level) = &value { self.monitor_state.level = level.clamp(0.0, 1.0); self.monitor_state.level_seen = true; },
            "/config/solo/dim" => if let OscValue::Int(on) = &value { self.monitor_state.dim = *on != 0; self.monitor_state.dim_seen = true; },
            "/config/solo/mono" => if let OscValue::Int(on) = &value { self.monitor_state.mono = *on != 0; self.monitor_state.mono_seen = true; },
            "/config/solo/mute" => if let OscValue::Int(on) = &value { self.monitor_state.mute = *on != 0; self.monitor_state.mute_seen = true; },
            _ => {
                for (index, letter) in ['A', 'B'].into_iter().enumerate() {
                    let prefix = format!("/config/talk/{letter}/");
                    if let Some(parameter) = path.strip_prefix(&prefix) {
                        match (parameter, &value) {
                            ("level", OscValue::Float(level)) => { self.talkback_paths[index].level = level.clamp(0.0, 1.0); self.talkback_paths[index].level_seen = true; },
                            ("dim", OscValue::Int(on)) => { self.talkback_paths[index].dim = *on != 0; self.talkback_paths[index].dim_seen = true; },
                            ("latch", OscValue::Int(on)) => { self.talkback_paths[index].latch = *on != 0; self.talkback_paths[index].latch_seen = true; },
                            _ => continue,
                        }
                    }
                }
            }
        }
        if let Some(group) = path.strip_prefix("/config/mute/").and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=6).contains(n)) {
            if let OscValue::Int(state) = &value {
                self.mute_groups[group - 1] = *state != 0;
            }
        }
        if let OscValue::Meters(values) = &value {
            if path == "/meters/15" {
                if values.len() == 100 {
                    self.rta_values.copy_from_slice(values);
                    self.rta_seen = true;
                }
                return;
            }
            match path {
                "/meters/0" => {
                    for strip in &mut self.strips {
                        let meter_index = match strip.kind {
                            StripKind::Input => Some(strip.number - 1),
                            StripKind::AuxInput => Some(CHANNELS + strip.number - 1),
                            StripKind::FxReturn => Some(CHANNELS + AUX_INPUTS + strip.number - 1),
                            StripKind::Bus => {
                                Some(CHANNELS + AUX_INPUTS + FX_RETURNS + strip.number - 1)
                            }
                            StripKind::Matrix => {
                                Some(CHANNELS + AUX_INPUTS + FX_RETURNS + BUSES + strip.number - 1)
                            }
                            _ => None,
                        };
                        if let Some(level) = meter_index.and_then(|index| values.get(index)) {
                            update_meter(strip, *level);
                            strip.meter_seen = true;
                        }
                    }
                }
                "/meters/2" => {
                    for strip in &mut self.strips {
                        let meter_index = match strip.kind {
                            StripKind::Bus => Some(strip.number - 1),
                            StripKind::Matrix => Some(BUSES + strip.number - 1),
                            StripKind::MainStereo | StripKind::MainMono => None,
                            _ => continue,
                        };
                        if let Some(index) = meter_index {
                            if let Some(level) = values.get(index) {
                                update_meter(strip, *level);
                                strip.meter_seen = true;
                            }
                            let gr_index = match strip.kind {
                                StripKind::Bus => Some(25 + strip.number - 1),
                                StripKind::Matrix => Some(41 + strip.number - 1),
                                _ => None,
                            };
                            if let Some(gr) = gr_index.and_then(|index| values.get(index)) {
                                strip.comp_gr_db = reduction_db(*gr);
                                strip.gr_seen = true;
                            }
                        } else if strip.kind == StripKind::MainStereo {
                            if let (Some(left), Some(right)) = (values.get(22), values.get(23)) {
                                update_meter(strip, left.max(*right));
                                strip.meter_seen = true;
                            }
                            if let Some(gr) = values.get(47) {
                                strip.comp_gr_db = reduction_db(*gr);
                                strip.gr_seen = true;
                            }
                        } else if let Some(level) = values.get(24) {
                            update_meter(strip, *level);
                            strip.meter_seen = true;
                            if let Some(gr) = values.get(48) {
                                strip.comp_gr_db = reduction_db(*gr);
                                strip.gr_seen = true;
                            }
                        }
                    }
                }
                "/meters/1" => {
                    if values.len() >= 96 {
                        for channel in 0..CHANNELS {
                            let strip = &mut self.strips[channel];
                            strip.gate_gr_db = reduction_db(values[32 + channel]);
                            strip.comp_gr_db = reduction_db(values[64 + channel]);
                            strip.gr_seen = true;
                        }
                    }
                }
                _ => {}
            }
            return;
        }
        if let Some(channel) = path
            .strip_prefix("/ch/")
            .and_then(|rest| rest.get(..2))
            .and_then(|number| number.parse::<usize>().ok())
        {
            apply_channel_eq_message(&mut self.channel_eq, channel, path, &value);
            apply_channel_processing_message(&mut self.channel_processing, channel, path, &value);
        }
        if let Some(bus) = path
            .strip_prefix("/bus/")
            .and_then(|rest| rest.get(..2))
            .and_then(|number| number.parse::<usize>().ok())
        {
            apply_bus_eq_message(&mut self.bus_eq, bus, path, &value);
        }
        apply_fx_message(&mut self.fx_slots, path, &value);
        for route in &mut self.routes {
            let matched = if path == route.source_path() {
                if let OscValue::Int(source) = value {
                    route.source = source.clamp(0, 76);
                }
                true
            } else if path == route.tap_path() {
                if let OscValue::Int(tap) = value {
                    route.tap = tap.clamp(0, 8);
                }
                true
            } else if path == route.invert_path() {
                if let OscValue::Int(invert) = value {
                    route.invert = invert != 0;
                }
                true
            } else {
                false
            };
            if matched {
                route.seen = true;
            }
        }
        for strip in self.strips.iter_mut().chain(self.send_strips.iter_mut()) {
            apply_strip_message(strip, path, &value);
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() { return; }
        let input = ctx.input(|input| {
            let key = [egui::Key::ArrowLeft, egui::Key::ArrowRight, egui::Key::ArrowUp, egui::Key::ArrowDown,
                egui::Key::M, egui::Key::S, egui::Key::Num1, egui::Key::Num2, egui::Key::Num3,
                egui::Key::Num4, egui::Key::Num5, egui::Key::Num6, egui::Key::Num7, egui::Key::Num8,
                egui::Key::Num9, egui::Key::Escape].into_iter().find(|key| input.key_pressed(*key));
            (key, input.modifiers.shift)
        });
        let Some(key) = input.0 else { return };
        let range = if self.layer == Layer::Buses && self.sends_on_fader { 0..CHANNELS } else { self.layer.range() };
        match key {
            egui::Key::Num1 => self.layer = Layer::Inputs,
            egui::Key::Num2 => self.layer = Layer::AuxIn,
            egui::Key::Num3 => self.layer = Layer::FxReturns,
            egui::Key::Num4 => self.layer = Layer::FxRack,
            egui::Key::Num5 => self.layer = Layer::Buses,
            egui::Key::Num6 => self.layer = Layer::Dca,
            egui::Key::Num7 => self.layer = Layer::MainMatrix,
            egui::Key::Num8 => self.layer = Layer::Ultranet,
            egui::Key::Num9 => self.layer = Layer::XlrOut,
            egui::Key::Escape => {
                if self.rename_target.is_some() { self.rename_target = None; }
                else if self.processing_panel_open { self.processing_panel_open = false; }
                else if self.eq_open.take().is_some() || self.bus_eq_open.take().is_some() { }
                else if self.preamp_open.take().is_some() || self.gate_open.take().is_some() || self.dynamics_open.take().is_some() { }
                else { self.settings_open = false; }
            }
            egui::Key::ArrowLeft | egui::Key::ArrowRight if !range.is_empty() => {
                let current = if range.contains(&self.selected_strip) { self.selected_strip } else { range.start };
                self.selected_strip = if key == egui::Key::ArrowLeft {
                    current.saturating_sub(1).max(range.start)
                } else { (current + 1).min(range.end - 1) };
                if self.selected_strip < CHANNELS { self.selected_processing_channel = self.selected_strip; }
            }
            egui::Key::ArrowUp | egui::Key::ArrowDown if self.online && range.contains(&self.selected_strip) => {
                let step = if input.1 { 0.002 } else { 0.01 };
                let delta = if key == egui::Key::ArrowUp { step } else { -step };
                let strip = &mut self.strips[self.selected_strip];
                strip.fader = (strip.fader + delta).clamp(0.0, 1.0);
                let _ = self.commands.send(Command::Send(strip.fader_path(), OscValue::Float(strip.fader)));
            }
            egui::Key::M if self.online && range.contains(&self.selected_strip) => {
                let strip = &mut self.strips[self.selected_strip];
                strip.on = !strip.on;
                let _ = self.commands.send(Command::Send(strip.on_path(), OscValue::Int(i32::from(strip.on))));
            }
            egui::Key::S if self.online && range.contains(&self.selected_strip) => {
                let strip = &mut self.strips[self.selected_strip];
                if let Some(path) = strip.solo_path() {
                    strip.solo = !strip.solo;
                    let _ = self.commands.send(Command::Send(path, OscValue::Int(i32::from(strip.solo))));
                }
            }
            _ => {}
        }
    }
    fn connect(&mut self) {
        let host = self.host.trim().to_string();
        save_last_host(&host);
        self.mixer_info = None;
        let port = self.port.trim().parse::<u16>().unwrap_or(DEFAULT_PORT);
        let _ = self.commands.send(Command::Connect(host, port));
        self.online = false;
        self.status = "Abriendo conexión OSC…".into();
    }

    fn external_change_recent(&self, path: &str) -> bool {
        self.external_changes.get(path).is_some_and(|changed| changed.elapsed() < Duration::from_millis(400))
    }

    fn monitor_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Monitor y Talkback").color(theme().text_main));
        ui.label(RichText::new("Los controles se habilitan cuando se ha leído su valor de la mesa.").color(theme().text_secondary));
        ui.add_space(12.0);

        glass_frame(14, theme().surface).show(ui, |ui| {
            ui.label(RichText::new("MONITOR").strong().color(theme().accent_text));
            let mut level_db = fader_db(self.monitor_state.level).unwrap_or(-90.0);
            let level_response = ui.add_enabled(
                self.online && self.monitor_state.level_seen,
                egui::Slider::new(&mut level_db, -90.0..=10.0).step_by(0.5).suffix(" dB").text("Nivel de monitor"),
            );
            let level_wheel_changed = wheel_adjust_numeric(ui, &level_response, &mut level_db, -90.0, 10.0, 0.5, false);
            if level_response.changed() || level_wheel_changed {
                self.monitor_state.level = level_raw_from_db(level_db);
                let _ = self.commands.send(Command::Send("/config/solo/level".into(), OscValue::Float(self.monitor_state.level)));
            }
            let dim_response = ui.add_enabled(self.online && self.monitor_state.dim_seen, egui::Checkbox::new(&mut self.monitor_state.dim, "Dim"));
            if dim_response.changed() {
                let _ = self.commands.send(Command::Send("/config/solo/dim".into(), OscValue::Int(i32::from(self.monitor_state.dim))));
            }
            let mono_response = ui.add_enabled(self.online && self.monitor_state.mono_seen, egui::Checkbox::new(&mut self.monitor_state.mono, "Mono"));
            if mono_response.changed() {
                let _ = self.commands.send(Command::Send("/config/solo/mono".into(), OscValue::Int(i32::from(self.monitor_state.mono))));
            }
            let mute_response = ui.add_enabled(self.online && self.monitor_state.mute_seen, egui::Checkbox::new(&mut self.monitor_state.mute, "Silenciar monitor"));
            if mute_response.changed() {
                let _ = self.commands.send(Command::Send("/config/solo/mute".into(), OscValue::Int(i32::from(self.monitor_state.mute))));
            }
        });

        ui.add_space(10.0);
        ui.label(RichText::new("TALKBACK").strong().color(theme().accent_text));
        for index in 0..2 {
            let letter = if index == 0 { 'A' } else { 'B' };
            let state = &mut self.talkback_paths[index];
            glass_frame(14, theme().surface).show(ui, |ui| {
                ui.label(RichText::new(format!("Talkback {letter}")).strong().color(theme().text_main));
                let mut level_db = fader_db(state.level).unwrap_or(-90.0);
                let level_response = ui.add_enabled(
                    self.online && state.level_seen,
                    egui::Slider::new(&mut level_db, -90.0..=10.0).step_by(0.5).suffix(" dB").text(format!("Nivel Talkback {letter}")),
                );
                let level_wheel_changed = wheel_adjust_numeric(ui, &level_response, &mut level_db, -90.0, 10.0, 0.5, false);
                if level_response.changed() || level_wheel_changed {
                    state.level = level_raw_from_db(level_db);
                    let _ = self.commands.send(Command::Send(format!("/config/talk/{letter}/level"), OscValue::Float(state.level)));
                }
                let dim_response = ui.add_enabled(state.dim_seen && self.online, egui::Checkbox::new(&mut state.dim, "Atenuar monitores"));
                if dim_response.changed() {
                    let _ = self.commands.send(Command::Send(format!("/config/talk/{letter}/dim"), OscValue::Int(i32::from(state.dim))));
                }
                let latch_response = ui.add_enabled(state.latch_seen && self.online, egui::Checkbox::new(&mut state.latch, "Modo fijo (latch)"));
                if latch_response.changed() {
                    let _ = self.commands.send(Command::Send(format!("/config/talk/{letter}/latch"), OscValue::Int(i32::from(state.latch))));
                }
                ui.label(RichText::new("Activación y destinos por bus pendientes: falta confirmar el comando de pulsación/liberación y el mapa de bits de destino.").size(text_size(12.0)).color(theme().warning));
            });
            ui.add_space(8.0);
        }
    }

    fn request_scenes(&mut self) {
        self.scene_entries.clear();
        self.scene_show_name = None;
        self.scene_highlighted_index = None;
        self.selected_scene_index = None;
        self.scene_loading = self.online;
        self.scene_last_reply = Some(Instant::now());
        if self.online { let _ = self.commands.send(Command::RequestScenes); }
    }

    fn scenes_ui(&mut self, ui: &mut egui::Ui) {
        if self.scene_loading && self.scene_last_reply.is_some_and(|last| last.elapsed() > Duration::from_millis(700)) {
            self.scene_loading = false;
        }
        ui.horizontal_wrapped(|ui| {
            ui.heading(RichText::new("Escenas del show").color(theme().text_main));
            if ui.add_enabled(self.online, egui::Button::new("Leer escenas de la mesa")).clicked() {
                self.request_scenes();
            }
        });
        ui.label(RichText::new("Solo lectura. Seleccionar una fila aquí no carga ni cambia la escena de la mesa.").color(theme().text_secondary));
        ui.label(RichText::new("La consulta puede devolver muchos datagramas; se recomienda Ethernet.").color(theme().warning));
        ui.add_space(8.0);
        if !self.online {
            ui.label(RichText::new("Conecta con la mesa para leer el show.").color(theme().warning));
            return;
        }
        if self.scene_loading {
            ui.label("Recibiendo información del show…");
        } else if let Some(name) = &self.scene_show_name {
            ui.label(RichText::new(format!("Show: {name}")).strong().color(theme().accent_text));
        } else if self.scene_entries.is_empty() {
            ui.label("Pulsa «Leer escenas de la mesa» para consultar la lista.");
        }
        if let Some(index) = self.scene_highlighted_index {
            if index >= 0 {
                ui.label(format!("Índice resaltado por la mesa: {index:03}"));
            } else {
                ui.label("La mesa no informa de un índice resaltado.");
            }
        }
        ui.label(RichText::new("La referencia OSC identifica este valor como la fila resaltada en la vista Scenes; no confirma por sí solo qué escena está cargada.").size(text_size(12.0)).color(theme().text_secondary));
        ui.add_space(8.0);

        if self.scene_entries.is_empty() && !self.scene_loading {
            if self.scene_show_name.is_some() {
                ui.label("El show respondió, pero no contiene escenas guardadas.");
            }
            return;
        }
        let selected = self.selected_scene_index;
        let mut clicked_index = None;
        let scene_rows: Vec<_> = self.scene_entries.values().cloned().collect();
        ui.columns(2, |columns| {
            columns[0].set_min_width(260.0);
            egui::ScrollArea::vertical().max_height(430.0).show(&mut columns[0], |ui| {
                for scene in &scene_rows {
                    let label = format!("{:03}  {}", scene.index, scene.name);
                    if ui.selectable_label(selected == Some(scene.index), label).clicked() {
                        clicked_index = Some(scene.index);
                    }
                }
            });
            columns[1].vertical(|ui| {
                if let Some(scene) = selected.and_then(|index| self.scene_entries.get(&index)) {
                    ui.heading(format!("{:03} · {}", scene.index, scene.name));
                    ui.label("Notas");
                    Frame::new().fill(theme().surface).stroke(Stroke::new(1.0, theme().outline)).inner_margin(12.0).show(ui, |ui| {
                        ui.label(if scene.notes.trim().is_empty() { "Sin notas" } else { scene.notes.as_str() });
                    });
                } else {
                    ui.label("Selecciona una escena para consultar sus notas.");
                }
            });
        });
        if let Some(index) = clicked_index { self.selected_scene_index = Some(index); }
    }

    fn rta_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Analizador RTA · 100 bandas").color(theme().text_main));
        ui.label(RichText::new("La fuente elegida cambia la preferencia del analizador en la mesa, no el ruteo de audio.").color(theme().text_secondary));
        let sources = rta_sources();
        let current_label = sources.iter().find(|(value, _)| *value == self.rta_source).map(|(_, label)| label.clone()).unwrap_or_else(|| format!("Fuente no disponible ({})", self.rta_source));
        let mut source_changed = false;
        ui.add_enabled_ui(self.online && self.rta_source_seen, |ui| {
            egui::ComboBox::from_id_salt("rta_source").selected_text(current_label).show_ui(ui, |ui| {
                for (source, label) in &sources {
                    source_changed |= ui.selectable_value(&mut self.rta_source, *source, label).changed();
                }
            });
        });
        if source_changed && self.online && self.rta_source_seen {
            let _ = self.commands.send(Command::Send("/-prefs/rta/source".into(), OscValue::Int(self.rta_source)));
            self.rta_seen = false;
        }
        if !self.online {
            ui.label(RichText::new("Sin conexión: el RTA no recibe datos.").color(theme().warning));
            return;
        }
        if !self.rta_source_seen {
            ui.label("Esperando la lectura de la fuente RTA configurada en la mesa…");
        }
        if !self.rta_seen {
            ui.label("Esperando los primeros datos de espectro…");
        }
        let desired_height = 300.0;
        let width = ui.available_width().max(320.0);
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, desired_height), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 8.0, theme().surface);
        let plot = rect.shrink2(Vec2::new(54.0, 32.0));
        painter.rect_stroke(plot, 2.0, Stroke::new(1.0, theme().outline), egui::StrokeKind::Inside);
        for db in [-90.0_f32, -60.0, -40.0, -20.0, 0.0] {
            let y = plot.bottom() - ((db + 90.0) / 90.0) * plot.height();
            painter.line_segment([egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)], Stroke::new(1.0, theme().outline));
            painter.text(egui::pos2(rect.left() + 6.0, y), egui::Align2::LEFT_CENTER, format!("{db:.0} dB"), egui::FontId::proportional(text_size(12.0)), theme().text_secondary);
        }
        let frequency_ticks = [(0.0, "20 Hz"), (0.233, "100 Hz"), (0.567, "1 kHz"), (0.900, "10 kHz"), (1.0, "18.66 kHz")];
        for (fraction, label) in frequency_ticks {
            let x = plot.left() + plot.width() * fraction;
            painter.line_segment([egui::pos2(x, plot.top()), egui::pos2(x, plot.bottom())], Stroke::new(1.0, theme().outline));
            painter.text(egui::pos2(x, plot.bottom() + 7.0), egui::Align2::CENTER_TOP, label, egui::FontId::proportional(text_size(12.0)), theme().text_secondary);
        }
        if self.rta_seen {
            let band_width = plot.width() / 100.0;
            for (index, db) in self.rta_values.iter().enumerate() {
                let normalized = ((*db).clamp(-90.0, 0.0) + 90.0) / 90.0;
                let x0 = plot.left() + index as f32 * band_width;
                let x1 = x0 + (band_width - 1.0).max(1.0);
                let y = plot.bottom() - normalized * plot.height();
                let color = if *db >= -0.01 { theme().danger } else { theme().accent };
                painter.rect_filled(egui::Rect::from_min_max(egui::pos2(x0, y), egui::pos2(x1, plot.bottom())), 1.0, color);
            }
        }
        if let Some(pointer) = response.hover_pos().filter(|pointer| self.rta_seen && plot.contains(*pointer)) {
            let band = (((pointer.x - plot.left()) / plot.width()) * 100.0).floor().clamp(0.0, 99.0) as usize;
            response.on_hover_text(format!("Banda {} · {:.1} dB", band + 1, self.rta_values[band]));
        }
    }

    fn rename_window(&mut self, ctx: &egui::Context) {
        let Some(index) = self.rename_target else { return };
        let Some((short_label, current_name, name_path)) = self
            .strips
            .get(index)
            .map(|strip| (strip.short_label(), strip.name.clone(), strip.name_path()))
        else {
            self.rename_target = None;
            return;
        };
        let mut open = true;
        let mut cancel_requested = false;
        let mut save_requested = false;
        egui::Window::new("Nombre del canal")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!("{} · nombre visible en la mesa (máximo 12 caracteres)", short_label));
                ui.add(
                    egui::TextEdit::singleline(&mut self.rename_draft)
                        .desired_width(300.0)
                        .hint_text(&current_name),
                );
                self.rename_draft = self.rename_draft.chars().take(12).collect();
                ui.horizontal(|ui| {
                    ui.label(format!("{}/12", self.rename_draft.chars().count()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                self.online && !self.rename_draft.trim().is_empty(),
                                egui::Button::new("Guardar en X32")
                                    .fill(theme().accent)
                                    .corner_radius(8),
                            )
                            .clicked()
                        {
                            save_requested = true;
                        }
                        if ui.button("Cancelar").clicked() {
                            cancel_requested = true;
                        }
                    });
                });
                if !self.online {
                    ui.colored_label(theme().warning, "Conecta con la mesa para cambiar su nombre.");
                }
            });

        if ctx.input(|input| input.key_pressed(egui::Key::Enter)) && self.online && !self.rename_draft.trim().is_empty() { save_requested = true; }
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) { cancel_requested = true; }

        if save_requested {
            let name: String = self.rename_draft.trim().chars().take(12).collect();
            if let Some(strip) = self.strips.get_mut(index) {
                strip.name = name.clone();
            }
            let _ = self
                .commands
                .send(Command::Send(name_path, OscValue::String(name)));
            self.rename_target = None;
        } else if !open || cancel_requested {
            self.rename_target = None;
        }
    }



}

impl eframe::App for X32App {
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.process_events();
        self.external_changes.retain(|_, changed| changed.elapsed() < Duration::from_millis(400));
        self.handle_shortcuts(&root_ui.ctx().clone());
        let rta_should_subscribe = self.online && self.layer == Layer::Rta;
        if rta_should_subscribe != self.rta_subscription_active {
            let _ = self.commands.send(Command::SetRtaSubscription(rta_should_subscribe));
            self.rta_subscription_active = rta_should_subscribe;
        }
        theme::set_theme(self.settings.dark_theme);
        theme::set_text_scale(self.settings.text_scale);
        let ctx = root_ui.ctx().clone();
        ctx.request_repaint_after(Duration::from_millis(if self.online { 33 } else { 250 }));
        ctx.set_zoom_factor(self.settings.ui_scale);

        let mut style = (*ctx.style_of(egui::Theme::Light)).clone();
        style.animation_time = if self.settings.reduce_animations { 0.0 } else { 0.12 };
        style.spacing.interact_size = Vec2::new(48.0, 48.0);
        style.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(text_size(14.0)));
        style.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(text_size(14.0)));
        style.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(text_size(12.0)));
        style.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(text_size(18.0)));
        style.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(text_size(14.0)));
        style.spacing.button_padding = Vec2::new(12.0, 10.0);
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.slider_rail_height = 4.0;
        ctx.set_style_of(egui::Theme::Light, style);

        let mut visuals = if self.settings.dark_theme { egui::Visuals::dark() } else { egui::Visuals::light() };
        visuals.panel_fill = theme().canvas;
        visuals.window_fill = theme().surface;
        visuals.window_shadow = if theme().dark { egui::Shadow::NONE } else { visuals.window_shadow };
        visuals.popup_shadow = if theme().dark { egui::Shadow::NONE } else { visuals.popup_shadow };
        visuals.window_stroke = Stroke::new(1.0, theme().outline);
        visuals.extreme_bg_color = theme().surface;
        visuals.faint_bg_color = theme().surface_alt;
        visuals.widgets.noninteractive.bg_fill = theme().surface_alt;
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, theme().text_secondary);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, theme().outline);
        visuals.widgets.inactive.bg_fill = theme().surface;
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.4, theme().text_main);
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, theme().outline);
        visuals.widgets.hovered.bg_fill = theme().accent_soft;
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.6, theme().accent_hover);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.2, theme().accent);
        visuals.widgets.active.bg_fill = theme().accent;
        visuals.widgets.active.fg_stroke = Stroke::new(1.6, theme().on_accent);
        // egui representa el foco de teclado como estado activo: un contorno
        // de 2 px con contraste alto lo hace visible también sin ratón.
        visuals.widgets.active.bg_stroke = Stroke::new(
            2.0,
            if theme().dark { theme().outline_bright } else { theme().selection },
        );
        visuals.widgets.open.bg_fill = theme().accent_soft;
        visuals.widgets.open.fg_stroke = Stroke::new(1.5, theme().accent_hover);
        visuals.selection.bg_fill = theme().selection;
        visuals.override_text_color = Some(theme().text_main);
        visuals.disabled_alpha = 1.0;
        visuals.hyperlink_color = theme().accent;
        ctx.set_visuals(visuals);

        root_ui.painter().rect_filled(
            root_ui.max_rect(),
            CornerRadius::ZERO,
            theme().canvas,
        );

        egui::Panel::top("connection_header")
            .frame(
                Frame::new()
                    .fill(theme().surface)
                    .inner_margin(egui::Margin::symmetric(16, 12))
                    .outer_margin(egui::Margin::symmetric(10, 8))
                    .corner_radius(CornerRadius::same(18))
                    .stroke(Stroke::new(
                        1.0,
                        theme().outline,
                    ))
                    .shadow(if theme().dark { egui::Shadow::NONE } else { egui::Shadow {
                        offset: [0, 5],
                        blur: 20,
                        spread: 0,
                        color: theme().shadow_tint,
                    }}),
            )
            .show(root_ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("X32").size(text_size(25.0)).strong().color(theme().accent_text));
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("X32 CONTROL DESK")
                                .size(text_size(14.0))
                                .strong()
                                .color(theme().text_main),
                        );
                        ui.label(
                            RichText::new(self.mixer_info.as_ref()
                                .map(|info| format!("{} · FW {}", info.model, info.firmware))
                                .unwrap_or_else(|| "MIXER · OSC / ETHERNET".into()))
                                .size(text_size(13.0))
                                .color(theme().text_secondary),
                        );
                    });
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("IP DE LA MESA")
                            .size(text_size(14.0))
                            .color(theme().text_secondary),
                    );
                    let host_response = ui.add(
                        egui::TextEdit::singleline(&mut self.host)
                            .desired_width(145.0)
                            .hint_text("IP de la mesa")
                            .font(egui::TextStyle::Monospace),
                    );
                    host_response.widget_info(|| egui::WidgetInfo::labeled(
                        egui::Role::TextInput,
                        true,
                        "Dirección IP de la mesa X32",
                    ));
                    ui.label(
                        RichText::new("UDP")
                            .size(text_size(12.0))
                            .color(theme().text_secondary),
                    );
                    let port_response = ui.add(
                        egui::TextEdit::singleline(&mut self.port)
                            .desired_width(65.0)
                            .hint_text("Puerto UDP")
                            .font(egui::TextStyle::Monospace),
                    );
                    port_response.widget_info(|| egui::WidgetInfo::labeled(
                        egui::Role::TextInput,
                        true,
                        "Puerto OSC UDP",
                    ));
                    if !self.online {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Conectar").strong().color(theme().on_accent),
                                )
                                .fill(theme().accent)
                                .corner_radius(8)
                                .min_size(Vec2::new(112.0, 42.0)),
                            )
                            .clicked()
                        {
                            self.connect();
                        }
                    } else if ui
                        .add(
                            egui::Button::new(RichText::new("Desconectar").size(text_size(13.0)).strong())
                                .corner_radius(8)
                                .min_size(Vec2::new(125.0, 42.0)),
                        )
                        .clicked()
                    {
                        let _ = self.commands.send(Command::Disconnect);
                        self.mixer_info = None;
                    }
                    if ui.add(egui::Button::new("Buscar mesas").corner_radius(8).min_size(Vec2::new(112.0, 42.0)))
                        .on_hover_text("Buscar X32 en la red local mediante OSC/UDP")
                        .clicked()
                    {
                        self.discovery_status = "Buscando durante 2 segundos…".into();
                        let _ = self.commands.send(Command::Discover);
                    }
                    if !self.discovered_mixers.is_empty() {
                        let mut selected = self.selected_discovered_mixer.filter(|index| *index < self.discovered_mixers.len());
                        egui::ComboBox::from_id_salt("discovered_mixers")
                            .width(230.0)
                            .selected_text(selected.and_then(|index| self.discovered_mixers.get(index)).map(|info| format!("{} · {}", info.ip, info.name)).unwrap_or_else(|| "Seleccionar mesa encontrada".into()))
                            .show_ui(ui, |ui| {
                                for (index, info) in self.discovered_mixers.iter().enumerate() {
                                    ui.selectable_value(&mut selected, Some(index), format!("{} · {} · {}", info.ip, info.model, info.name));
                                }
                            });
                        if selected != self.selected_discovered_mixer {
                            self.selected_discovered_mixer = selected;
                            if let Some(index) = selected {
                                if let Some(info) = self.discovered_mixers.get(index) {
                                    self.host = info.ip.clone();
                                }
                            }
                        }
                    }
                    let status_color = if self.online {
                        theme().accent
                    } else {
                        theme().warning
                    };
                    ui.add_space(8.0);
                    ui.painter().circle_filled(
                        ui.cursor().left_top() + Vec2::new(0.0, 8.0),
                        5.0,
                        status_color,
                    );
                    ui.label(RichText::new(&self.status).size(text_size(14.0)).color(status_color));
                    if !self.discovery_status.is_empty() {
                        ui.label(RichText::new(&self.discovery_status).size(text_size(12.0)).color(theme().text_secondary));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add_sized([128.0, 44.0], egui::Button::new(RichText::new("Apariencia").size(text_size(14.0)).strong().color(theme().on_accent)).fill(theme().accent).corner_radius(8)).clicked() {
                            self.settings_open = !self.settings_open;
                        }
                    });
                });
            });

        egui::Panel::bottom("live_status_bar").frame(
            Frame::new().fill(theme().surface).stroke(Stroke::new(1.0, theme().outline))
                .inner_margin(egui::Margin::symmetric(12, 6)),
        ).show(root_ui, |ui| {
            let solo_count = self.strips.iter().filter(|strip| strip.solo).count();
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(if self.online { "[OK] Conectada" } else { "[!] Desconectada" })
                    .size(text_size(13.0)).strong().color(if self.online { theme().success } else { theme().warning }));
                ui.separator();
                ui.label(RichText::new(format!("Solos activos: {solo_count}"))
                    .size(text_size(13.0)).color(theme().text_main));
                if solo_count > 0 && ui.add_enabled(self.online, egui::Button::new("Quitar solos")
                    .fill(theme().warning).stroke(Stroke::new(1.0, theme().outline_bright))).clicked() {
                    for strip in &mut self.strips {
                        if strip.solo {
                            strip.solo = false;
                            if let Some(path) = strip.solo_path() {
                                let _ = self.commands.send(Command::Send(path, OscValue::Int(0)));
                            }
                        }
                    }
                }
                ui.separator();
                ui.label(RichText::new(format!("Interfaz: {}", self.layer.label()))
                    .size(text_size(13.0)).color(theme().text_secondary));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(&self.status).size(text_size(13.0)).color(theme().text_secondary));
                });
            });
        });

        self.processing_panel(root_ui);

        egui::CentralPanel::default().frame(Frame::new().fill(theme().canvas).inner_margin(egui::Margin::symmetric(16, 16))).show(root_ui, |ui| {
            if !self.online {
                Frame::new().fill(theme().surface_alt).stroke(Stroke::new(1.0, theme().warning)).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
                    ui.label(RichText::new("Sin conexión: los cambios no se envían a la mesa").strong().color(theme().text_main));
                });
                ui.add_space(6.0);
            }
            let canvas = ui.max_rect();
            let painter = ui.painter();
            if !theme().dark {
                painter.circle_filled(egui::pos2(canvas.right() - 130.0, canvas.top() + 120.0), 300.0, theme().ambient_blue);
                painter.circle_filled(egui::pos2(canvas.left() + 120.0, canvas.bottom() - 70.0), 260.0, theme().ambient_violet);
                painter.circle_stroke(egui::pos2(canvas.right() - 170.0, canvas.top() + 150.0), 380.0, Stroke::new(1.0, theme().ambient_outline));
            }
            // Use the visible, DPI-scaled egui clip rectangle, not the layout's
            // potentially unbounded available height inside a scroll area.
            let visible_height = (ui.clip_rect().bottom() - ui.cursor().top()).max(0.0);
            // Reserve most of the available height for the channel strips.
            // On short displays, the header scrolls instead of pushing faders below the window.
            let mixer_area = (visible_height * 0.62).clamp(280.0, 480.0).min(visible_height);
            let header_height = (visible_height - mixer_area).max(40.0).min(visible_height);
            egui::ScrollArea::vertical().id_salt("mixer_header_scroll").max_height(header_height).auto_shrink([false, true]).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("MEZCLA EN DIRECTO").size(text_size(13.0)).strong().color(theme().accent_text));
                    ui.heading(RichText::new(self.layer.label()).size(text_size(27.0)).strong().color(theme().text_main));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let received = self.strips.iter().filter(|strip| strip.seen).count();
                    let meters = self.strips.iter().filter(|strip| strip.meter_seen).count();
                    ui.label(RichText::new(format!("Datos recibidos: {received}/{} controles · {meters} medidores", self.strips.len())).size(text_size(14.0)).color(theme().text_secondary));
                });
            });
            ui.label(RichText::new(self.layer.description()).size(text_size(13.0)).color(theme().text_secondary));
            ui.add_space(10.0);
            let layer_button_width = (ui.clip_rect().width() / 15.0).clamp(78.0, 118.0);
            egui::ScrollArea::horizontal()
            .id_salt("layer_tabs_scroll")
            .max_height(82.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("MEZCLA").size(text_size(14.0)).strong().color(theme().text_secondary));
                    ui.horizontal(|ui| {
                        for layer in [Layer::Inputs, Layer::AuxIn, Layer::FxReturns, Layer::FxRack, Layer::Buses, Layer::Dca, Layer::MainMatrix] {
                            if self.layer_tab_button(ui, layer, layer_button_width) {
                                self.layer = layer;
                            }
                        }
                    });
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.label(RichText::new("SALIDAS").size(text_size(14.0)).strong().color(theme().text_secondary));
                    ui.horizontal(|ui| {
                        for layer in [Layer::Ultranet, Layer::XlrOut, Layer::AuxOut] {
                            if self.layer_tab_button(ui, layer, layer_button_width) {
                                self.layer = layer;
                            }
                        }
                    });
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.label(RichText::new("CONTROL").size(text_size(14.0)).strong().color(theme().text_secondary));
                    ui.horizontal(|ui| {
                        if self.layer_tab_button(ui, Layer::Monitor, layer_button_width) {
                            self.layer = Layer::Monitor;
                        }
                        if self.layer_tab_button(ui, Layer::Scenes, layer_button_width) {
                            self.layer = Layer::Scenes;
                            self.request_scenes();
                        }
                        if self.layer_tab_button(ui, Layer::Rta, layer_button_width) {
                            self.layer = Layer::Rta;
                        }
                    });
                });
            });
            });
            ui.add_space(12.0);

            if matches!(self.layer, Layer::Inputs | Layer::Buses) {
            liquid_glass_frame(16).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Atajos de canal").strong().color(theme().accent_text));
                    egui::ComboBox::from_id_salt("processing_channel")
                        .selected_text(format!("{} · {}", self.strips[self.selected_processing_channel].short_label(), self.strips[self.selected_processing_channel].name))
                        .show_ui(ui, |ui| {
                            for (index, channel) in self.strips.iter().take(CHANNELS).enumerate() {
                                ui.selectable_value(&mut self.selected_processing_channel, index, format!("{} · {}", channel.short_label(), channel.name));
                            }
                        });
                    let target = self.selected_processing_channel;
                    let channel_number = target + 1;
                    if ui.add_sized([100.0, 42.0], egui::Button::new(RichText::new("Canal").strong()).corner_radius(8)).clicked() {
                        self.preamp_open = Some(target); self.gate_open = None; self.dynamics_open = None; self.eq_open = None;
                        self.processing_panel_open = true;
                        let _ = self.commands.send(Command::RequestChannelProcessing(channel_number));
                    }
                    if ui.add_sized([90.0, 42.0], egui::Button::new(RichText::new("Gate").strong()).corner_radius(8)).clicked() {
                        self.gate_open = Some(target); self.preamp_open = None; self.dynamics_open = None; self.eq_open = None;
                        self.processing_panel_open = true;
                        let _ = self.commands.send(Command::RequestChannelProcessing(channel_number));
                    }
                    if ui.add_sized([110.0, 42.0], egui::Button::new(RichText::new("Dinámica").strong()).corner_radius(8)).clicked() {
                        self.dynamics_open = Some(target); self.preamp_open = None; self.gate_open = None; self.eq_open = None;
                        self.processing_panel_open = true;
                        let _ = self.commands.send(Command::RequestChannelProcessing(channel_number));
                    }
                    if ui.add_sized([120.0, 42.0], egui::Button::new(RichText::new("EQ y presets").strong().color(theme().on_accent)).fill(theme().accent).corner_radius(8)).clicked() {
                        self.eq_open = Some(target); self.preamp_open = None; self.gate_open = None; self.dynamics_open = None;
                        self.processing_panel_open = true;
                        let _ = self.commands.send(Command::RequestEq(channel_number));
                        let _ = self.commands.send(Command::RequestChannelProcessing(channel_number));
                    }
                });
            });
            ui.add_space(12.0);
            }

            ui.label(RichText::new("Atajos: ←/→ canal · ↑/↓ fader · M mute · S solo · 1–9 capa · Esc cerrar").size(text_size(12.0)).color(theme().text_secondary));
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Grupos de mute").strong().color(theme().accent_text));
                for group in 1..=6 {
                    let group_button = ui.add_enabled(self.online, egui::Button::new(RichText::new(format!("MG {group}")).color(if self.mute_groups[group - 1] { theme().on_accent } else { theme().text_main })).fill(if self.mute_groups[group - 1] { theme().meter_clip } else { theme().surface_alt }));
                    group_button.widget_info(|| egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        self.online,
                        format!("Alternar grupo de silencio {group}"),
                    ));
                    if group_button.on_hover_text(format!("Alternar el grupo de mute {group}")).clicked() {
                        self.mute_groups[group - 1] = !self.mute_groups[group - 1];
                        let _ = self.commands.send(Command::Send(format!("/config/mute/{group}"), OscValue::Int(i32::from(self.mute_groups[group - 1]))));
                    }
                }
            });
            ui.add_space(10.0);

            if self.layer == Layer::Buses {
                ui.horizontal_wrapped(|ui| {
                    let selected_fill = if self.sends_on_fader { theme().surface } else { theme().accent };
                    if ui.add_sized([160.0, 44.0], egui::Button::new("MASTERS DE BUS").fill(selected_fill).corner_radius(8)).clicked() {
                        self.sends_on_fader = false;
                    }
                    let send_fill = if self.sends_on_fader { theme().accent } else { theme().surface };
                    if ui.add_sized([180.0, 44.0], egui::Button::new("ENVÍOS / IEM").fill(send_fill).corner_radius(8)).clicked() {
                        self.sends_on_fader = true;
                        for strip in &mut self.send_strips { strip.send_target = Some(self.send_bus); }
                        let _ = self.commands.send(Command::RequestBusSends(self.send_bus));
                    }
                    if self.sends_on_fader {
                        let old_bus = self.send_bus;
                        egui::ComboBox::from_id_salt("bus_send_target")
                            .selected_text(format!("Bus {:02}", self.send_bus))
                            .show_ui(ui, |ui| {
                                for bus in 1..=BUSES {
                                    ui.selectable_value(&mut self.send_bus, bus, format!("Bus {bus:02}"));
                                }
                            });
                        if old_bus != self.send_bus {
                            for strip in &mut self.send_strips { strip.send_target = Some(self.send_bus); }
                            let _ = self.commands.send(Command::RequestBusSends(self.send_bus));
                        }
                    }
                });
                ui.add_space(10.0);
            }
            });

            if self.layer == Layer::Rta {
                egui::ScrollArea::vertical().show(ui, |ui| self.rta_ui(ui));
            } else if self.layer == Layer::Scenes {
                egui::ScrollArea::vertical().show(ui, |ui| self.scenes_ui(ui));
            } else if self.layer == Layer::Monitor {
                egui::ScrollArea::vertical().show(ui, |ui| self.monitor_ui(ui));
            } else if self.layer == Layer::FxRack {
                egui::ScrollArea::vertical().show(ui, |ui| self.fx_rack_ui(ui));
            } else if matches!(self.layer, Layer::Ultranet | Layer::XlrOut | Layer::AuxOut) {
                egui::ScrollArea::vertical().show(ui, |ui| self.output_routes_ui(ui));
            } else {
                let send_mode = self.layer == Layer::Buses && self.sends_on_fader;
                let range = if send_mode { 0..CHANNELS } else { self.layer.range() };
                // Reserve the horizontal scrollbar and spacing at the bottom.
                let strip_height = (ui.clip_rect().bottom() - ui.cursor().top() - 20.0).max(0.0);
                egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for index in range {
                            self.channel_strip(ui, index, send_mode, strip_height);
                        }
                    });
                });
            }

        });
        self.settings_window(&ctx);
        self.bus_eq_window(&ctx);
        self.rename_window(&ctx);
    }
}












