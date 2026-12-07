use crate::*;
use crate::osc::*;
use crate::presets::*;
use crate::theme::{self, *};
use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Layout, RichText, Stroke, Vec2};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

mod eq_graph;
use eq_graph::{EqGraphEdit, draw_eq_graph};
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
        .stroke(Stroke::new(1.0, theme().outline))
        .corner_radius(CornerRadius::same(radius))
        .inner_margin(egui::Margin::same(12))
        .shadow(egui::Shadow {
            offset: [0, 5],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(18),
        })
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
        .shadow(egui::Shadow {
            offset: [0, 7],
            blur: 22,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(28, 54, 80, 28),
        })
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
    routes: Vec<OutputRoute>,
    host: String,
    port: String,
    status: String,
    online: bool,
    layer: Layer,
    send_bus: usize,
    sends_on_fader: bool,
    settings: UiSettings,
    settings_open: bool,
    rename_target: Option<usize>,
    rename_draft: String,
    eq_open: Option<usize>,
    bus_eq_open: Option<usize>,
    selected_processing_channel: usize,
    preamp_open: Option<usize>,
    gate_open: Option<usize>,
    dynamics_open: Option<usize>,
    commands: Sender<Command>,
    events: Receiver<Event>,
    last_fader_send: Vec<Instant>,
    mute_groups: [bool; 6],
}

impl X32App {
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
            routes: all_routes(),
            host: DEFAULT_HOST.into(),
            port: DEFAULT_PORT.to_string(),
            status: "Desconectada".into(),
            online: false,
            layer: Layer::Inputs,
            send_bus: 1,
            sends_on_fader: false,
            settings,
            settings_open: false,
            rename_target: None,
            rename_draft: String::new(),
            eq_open: None,
            bus_eq_open: None,
            selected_processing_channel: 0,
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
                Event::Message(path, value) => self.apply_message(&path, value),
            }
        }
    }

    fn apply_message(&mut self, path: &str, value: OscValue) {
        if let Some(group) = path.strip_prefix("/config/mute/").and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=6).contains(n)) {
            if let OscValue::Int(state) = &value {
                self.mute_groups[group - 1] = *state != 0;
            }
        }
        if let OscValue::Meters(values) = &value {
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
                            strip.meter = level.max(0.0);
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
                                strip.meter = level.max(0.0);
                                strip.meter_seen = true;
                            }
                        } else if strip.kind == StripKind::MainStereo {
                            if let (Some(left), Some(right)) = (values.get(22), values.get(23)) {
                                strip.meter = left.max(*right).max(0.0);
                                strip.meter_seen = true;
                            }
                        } else if let Some(level) = values.get(24) {
                            strip.meter = level.max(0.0);
                            strip.meter_seen = true;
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

    fn connect(&mut self) {
        let host = self.host.trim().to_string();
        let port = self.port.trim().parse::<u16>().unwrap_or(DEFAULT_PORT);
        let _ = self.commands.send(Command::Connect(host, port));
        self.online = false;
        self.status = "Abriendo conexión OSC…".into();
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

    fn fx_rack_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("RACK DE EFECTOS").size(text_size(21.0)).strong().color(theme().text_main));
        ui.label(RichText::new("FX 1–4 · Delay estéreo y Hall Reverb · los retornos se mezclan en la capa FX RETURNS.").size(text_size(13.0)).color(theme().text_secondary));
        ui.add_space(12.0);

        ui.horizontal_wrapped(|ui| {
            for index in 0..FX_ENGINES {
                let selected = self.selected_fx_slot == index;
                let label = format!("FX {}{}", index + 1, if self.fx_slots[index].type_seen { "" } else { " ·" });
                if ui.add_sized([92.0, 46.0], egui::Button::new(RichText::new(label).strong()).fill(if selected { theme().accent } else { theme().surface }).corner_radius(8)).clicked() {
                    self.selected_fx_slot = index;
                    if self.online { let _ = self.commands.send(Command::RequestFx(index + 1)); }
                }
            }
        });

        let selected = self.selected_fx_slot.min(FX_ENGINES - 1);
        let slot_number = selected + 1;
        let connected = self.online;
        let commands = self.commands.clone();
        {
            let slot = &mut self.fx_slots[selected];
            ui.add_space(10.0);
            glass_frame(12, theme().surface).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let synced = slot.type_seen && slot.source_seen && slot.parameters_seen[..fx_expected_parameters(slot.effect_type)].iter().all(|seen| *seen);
                    let status = if synced { "Sincronizado" } else if connected { "Leyendo parámetros del slot" } else { "Desconectado · conecta la mesa para leer y controlar este slot" };
                    ui.label(RichText::new(status).color(if synced { theme().accent_text } else { theme().warning }));
                    if ui.add_enabled(connected, egui::Button::new("Leer slot de la mesa")).clicked() {
                        slot.parameters_seen = [false; 12];
                        slot.type_seen = false;
                        slot.source_seen = false;
                        let _ = commands.send(Command::RequestFx(slot_number));
                    }
                });

                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Efecto").strong());
                    let mut selected_type = slot.effect_type;
                    egui::ComboBox::from_id_salt(("fx_type", slot_number))
                        .selected_text(if slot.type_seen { fx_type_name(slot.effect_type) } else { "Selecciona o lee el slot" })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut selected_type, 10, "Stereo Delay");
                            ui.selectable_value(&mut selected_type, 0, "Hall Reverb");
                            ui.selectable_value(&mut selected_type, 5, "Plate Reverb");
                            ui.selectable_value(&mut selected_type, 13, "Stereo Chorus");
                        });
                    if selected_type != slot.effect_type {
                        slot.effect_type = selected_type;
                        slot.type_seen = false;
                        slot.parameters_seen = [false; 12];
                        if connected { let _ = commands.send(Command::SetFxType(slot_number, selected_type)); }
                    }
                });

                ui.columns(2, |columns| {
                    let mut left = slot.source_left;
                    egui::ComboBox::from_id_salt(("fx_source", slot_number, "l"))
                        .selected_text(format!("Entrada L · {}", fx_source_name(left)))
                        .show_ui(&mut columns[0], |ui| {
                            for source in 0..=17 { ui.selectable_value(&mut left, source, fx_source_name(source)); }
                        });
                    if left != slot.source_left {
                        slot.source_left = left;
                        if connected { let _ = commands.send(Command::Send(format!("/fx/{slot_number:02}/source/l"), OscValue::Int(left))); }
                    }
                    let mut right = slot.source_right;
                    egui::ComboBox::from_id_salt(("fx_source", slot_number, "r"))
                        .selected_text(format!("Entrada R · {}", fx_source_name(right)))
                        .show_ui(&mut columns[1], |ui| {
                            for source in 0..=17 { ui.selectable_value(&mut right, source, fx_source_name(source)); }
                        });
                    if right != slot.source_right {
                        slot.source_right = right;
                        if connected { let _ = commands.send(Command::Send(format!("/fx/{slot_number:02}/source/r"), OscValue::Int(right))); }
                    }
                });

                ui.separator();
                let ready = slot.parameters_seen[..fx_expected_parameters(slot.effect_type)].iter().all(|seen| *seen);
                if slot.effect_type == 10 {
                    ui.label(RichText::new("STEREO DELAY").strong().color(theme().accent_text));
                    if !ready { ui.colored_label(theme().warning, "Lee el slot conectado antes de modificar parámetros."); }
                    ui.add_enabled_ui(ready, |ui| {
                        for (index, label, options) in [(2, "Modo", DLY_MODES), (3, "Factor L", DLY_FACTORS), (4, "Factor R", DLY_FACTORS)] {
                            let mut value = fx_enum_selected(slot, index, options);
                            let mut changed = false;
                            egui::ComboBox::from_id_salt(("fx_delay_enum", slot_number, index))
                                .selected_text(format!("{label}: {}", options[value]))
                                .show_ui(ui, |ui| {
                                    for (option_index, option) in options.iter().enumerate() {
                                        if ui.selectable_value(&mut value, option_index, *option).clicked() { changed = true; }
                                    }
                                });
                            if changed {
                                slot.parameters[index] = value as f32;
                                slot.parameter_int[index] = true;
                                if connected { let _ = commands.send(Command::Send(format!("/fx/{slot_number:02}/par/{:02}", index + 1), OscValue::Int(value as i32))); }
                            }
                        }
                        ui.columns(2, |columns| {
                            for (index, spec) in STEREO_DELAY_PARAMS.iter().enumerate() {
                                let mut value = fx_float_from_raw(slot.parameters[spec.index], *spec);
                                let suffix = if spec.label.contains("Corte") { " Hz" } else if spec.label == "Tiempo" { " ms" } else if spec.label == "Mezcla" || spec.label.starts_with("Feedback") || spec.label == "Offset L/R" { " %" } else { "" };
                                if columns[index % 2].add(egui::Slider::new(&mut value, spec.minimum..=spec.maximum).logarithmic(spec.logarithmic).suffix(suffix).text(spec.label)).changed() {
                                    slot.parameters[spec.index] = fx_float_to_raw(value, *spec);
                                    slot.parameter_int[spec.index] = false;
                                    if connected { let _ = commands.send(Command::Send(format!("/fx/{slot_number:02}/par/{:02}", spec.index + 1), OscValue::Float(slot.parameters[spec.index]))); }
                                }
                            }
                        });
                    });
                } else if slot.effect_type == 0 || slot.effect_type == 5 {
                    let specs = if slot.effect_type == 0 { HALL_REVERB_PARAMS } else { PLATE_REVERB_PARAMS };
                    ui.label(RichText::new(fx_type_name(slot.effect_type).to_uppercase()).strong().color(theme().accent_text));
                    if !ready { ui.colored_label(theme().warning, "Lee el slot conectado antes de modificar parámetros."); }
                    ui.add_enabled_ui(ready, |ui| {
                        ui.columns(2, |columns| {
                            for (index, spec) in specs.iter().enumerate() {
                                let mut value = fx_float_from_raw(slot.parameters[spec.index], *spec);
                                let suffix = if spec.label.contains("Corte") || spec.label == "Damping" { " Hz" } else if spec.label == "Pre-delay" { " ms" } else if spec.label == "Decay" { " s" } else if spec.label == "Nivel" { " dB" } else { "" };
                                if columns[index % 2].add(egui::Slider::new(&mut value, spec.minimum..=spec.maximum).logarithmic(spec.logarithmic).suffix(suffix).text(spec.label)).changed() {
                                    slot.parameters[spec.index] = fx_float_to_raw(value, *spec);
                                    slot.parameter_int[spec.index] = false;
                                    if connected { let _ = commands.send(Command::Send(format!("/fx/{slot_number:02}/par/{:02}", spec.index + 1), OscValue::Float(slot.parameters[spec.index]))); }
                                }
                            }
                        });
                    });
                } else if slot.effect_type == 13 {
                    ui.label(RichText::new("STEREO CHORUS").strong().color(theme().accent_text));
                    if !ready { ui.colored_label(theme().warning, "Lee el slot conectado antes de modificar parámetros."); }
                    ui.add_enabled_ui(ready, |ui| {
                        ui.columns(2, |columns| {
                            for (index, spec) in STEREO_CHORUS_PARAMS.iter().enumerate() {
                                let mut value = fx_float_from_raw(slot.parameters[spec.index], *spec);
                                let suffix = if spec.label.contains("Corte") { " Hz" } else if spec.label.starts_with("Delay") { " ms" } else if spec.label == "Velocidad" { " Hz" } else if spec.label.contains("Profundidad") || spec.label == "Mezcla" || spec.label == "Anchura" { " %" } else if spec.label == "Fase" { "°" } else { "" };
                                if columns[index % 2].add(egui::Slider::new(&mut value, spec.minimum..=spec.maximum).logarithmic(spec.logarithmic).suffix(suffix).text(spec.label)).changed() {
                                    slot.parameters[spec.index] = fx_float_to_raw(value, *spec);
                                    slot.parameter_int[spec.index] = false;
                                    if connected { let _ = commands.send(Command::Send(format!("/fx/{slot_number:02}/par/{:02}", spec.index + 1), OscValue::Float(slot.parameters[spec.index]))); }
                                }
                            }
                        });
                    });
                } else {
                    ui.colored_label(theme().warning, format!("{} (tipo {}). El editor incluye Stereo Delay, Hall/Plate Reverb y Stereo Chorus.", fx_type_name(slot.effect_type), slot.effect_type));
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Los FX 1–4 se configuran aquí; los niveles de retorno y mute están en FX RETURNS.").size(text_size(14.0)).color(theme().text_secondary));
            if ui.button("Ir a FX RETURNS").clicked() { self.layer = Layer::FxReturns; }
        });
    }
    fn output_routes_ui(&mut self, ui: &mut egui::Ui) {
        let kind = match self.layer {
            Layer::Ultranet => OutputKind::Ultranet,
            Layer::XlrOut => OutputKind::Xlr,
            Layer::AuxOut => OutputKind::Aux,
            _ => return,
        };
        let (heading, description) = match kind {
            OutputKind::Ultranet => (
                "Ruteo Ultranet P16",
                "Asigna fuente, punto de toma y polaridad a cada una de las 16 salidas P16.",
            ),
            OutputKind::Xlr => (
                "Salidas analógicas XLR",
                "Asigna señales a las 8 salidas XLR traseras de la X32 Rack.",
            ),
            OutputKind::Aux => (
                "Salidas auxiliares",
                "Asigna señales a las 6 salidas físicas Aux Out de la mesa.",
            ),
        };
        ui.label(
            RichText::new(heading)
                .size(text_size(20.0))
                .strong()
                .color(theme().text_main),
        );
        ui.label(
            RichText::new(description)
                .size(text_size(13.0))
                .color(theme().text_secondary),
        );
        ui.add_space(10.0);
        let indices: Vec<usize> = self
            .routes
            .iter()
            .enumerate()
            .filter_map(|(index, route)| (route.kind == kind).then_some(index))
            .collect();
        let command_sender = self.commands.clone();
        let connected = self.online;
        for index in indices {
            let mut changed_source = None;
            let mut changed_tap = None;
            let mut changed_invert = None;
            let route = &mut self.routes[index];
            glass_frame(10, theme().surface).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(route.label())
                            .size(text_size(14.0))
                            .strong()
                            .color(Color32::from_rgb(36, 57, 64)),
                    );
                    ui.add_enabled_ui(connected, |ui| {
                        let before_source = route.source;
                        egui::ComboBox::from_id_salt((
                            "output_source",
                            route.kind as u8,
                            route.number,
                        ))
                        .width(230.0)
                        .selected_text(output_source_name(route.source))
                        .show_ui(ui, |ui| {
                            for source in 0..=76 {
                                ui.selectable_value(
                                    &mut route.source,
                                    source,
                                    output_source_name(source),
                                );
                            }
                        });
                        if before_source != route.source {
                            changed_source = Some(route.source);
                        }

                        let before_tap = route.tap;
                        egui::ComboBox::from_id_salt((
                            "output_tap",
                            route.kind as u8,
                            route.number,
                        ))
                        .width(170.0)
                        .selected_text(output_tap_name(route.tap))
                        .show_ui(ui, |ui| {
                            for tap in 0..=8 {
                                ui.selectable_value(&mut route.tap, tap, output_tap_name(tap));
                            }
                        });
                        if before_tap != route.tap {
                            changed_tap = Some(route.tap);
                        }

                        let before_invert = route.invert;
                        ui.checkbox(&mut route.invert, "Invertir");
                        if before_invert != route.invert {
                            changed_invert = Some(route.invert);
                        }
                    });
                });
            });
            if let Some(source) = changed_source {
                let _ =
                    command_sender.send(Command::Send(route.source_path(), OscValue::Int(source)));
            }
            if let Some(tap) = changed_tap {
                let _ = command_sender.send(Command::Send(route.tap_path(), OscValue::Int(tap)));
            }
            if let Some(invert) = changed_invert {
                let _ = command_sender.send(Command::Send(
                    route.invert_path(),
                    OscValue::Int(i32::from(invert)),
                ));
            }
        }
    }

    fn channel_strip(&mut self, ui: &mut egui::Ui, index: usize, send_mode: bool, available_height: f32) {
        let settings = self.settings;
        // Make room for the selected fader knob. Older saved channel widths
        // must not silently prevent the accessibility control from growing.
        let strip_width = settings
            .channel_width
            .clamp(60.0, 120.0)
            .max(settings.fader_knob_diameter * 1.25 + 40.0);
        let send_bus = self.send_bus;
        let strip_count = self.strips.len();
        let last_index = if send_mode {
            strip_count + index
        } else {
            index
        };
        let Some(last_send) = self.last_fader_send.get_mut(last_index) else {
            return;
        };
        let strips = if send_mode {
            &mut self.send_strips
        } else {
            &mut self.strips
        };
        let Some(channel) = strips.get_mut(index) else {
            return;
        };
        let name = if channel.name.trim().is_empty() {
            channel.short_label()
        } else {
            channel.name.clone()
        };
        let short_label = channel.short_label();
        let channel_color = channel.color;
        let connected = self.online;
        let compact = strip_width < 68.0;
        let button_height = settings.button_height.clamp(40.0, 72.0);
        let max_height = (available_height - button_height * 2.0 - 240.0).max(24.0);
        let meter_height = settings.fader_height.min(max_height).min(360.0);
        // egui computes a circular slider handle as 0.8 × widget width.
        // Widen the slider widget to reach the requested handle diameter while
        // keeping the rail itself visually thin via slider_rail_height.
        let available_fader_width = (strip_width - 40.0).max(16.0);
        let requested_fader_width = settings
            .fader_width
            .max(settings.fader_knob_diameter * 1.25);
        let fader_width = requested_fader_width
            .min(available_fader_width)
            .max(16.0);
        let fader_path = channel.fader_path();
        let on_path = channel.on_path();
        let color_path = channel.color_path();
        let solo_path = channel.solo_path();
        let channel_kind = channel.kind;
        let channel_number = channel.number;
        let show_eq_button =
            matches!(channel_kind, StripKind::Input | StripKind::Bus) && !send_mode;
        let mut open_eq = false;
        let mut open_bus_eq = false;
        let mut request_rename = false;
        let card = glass_frame(14, x32_color_tint(channel_color));
        let command_sender = self.commands.clone();
        card.show(ui, |ui| {
            ui.set_min_width(strip_width);
            ui.set_max_width(strip_width);
            ui.set_min_height(meter_height + button_height * 2.0 + 100.0);
            ui.vertical_centered(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(short_label)
                            .size(text_size(if compact { 12.0 } else { 13.0 }))
                            .color(theme().text_secondary),
                    );
                    let led = if channel.seen {
                        theme().accent
                    } else {
                        theme().outline
                    };
                    ui.add_space(if compact { 0.0 } else { 16.0 });
                    ui.painter().circle_filled(
                        ui.cursor().left_top() + Vec2::new(0.0, 6.0),
                        3.2,
                        led,
                    );
                });
                ui.add_space(8.0);
                let channel_title = if compact {
                        name.chars().take(6).collect::<String>()
                    } else {
                        name.clone()
                    };
                if ui
                    .add_sized(
                        [strip_width - 20.0, 38.0],
                        egui::Button::new(
                            RichText::new(channel_title)
                                .size(text_size(if compact { 12.0 } else { 14.0 }))
                                .strong()
                                .color(theme().text_main),
                        )
                        .fill(x32_color_tint(channel_color))
                        .stroke(Stroke::new(1.0, x32_color_rgb(channel_color)))
                        .corner_radius(8),
                    )
                    .on_hover_text("Editar el nombre del canal en la X32")
                    .clicked()
                    && !send_mode
                {
                    request_rename = true;
                }
                if !send_mode {
                    ui.add_space(4.0);
                    ui.add_enabled_ui(connected, |ui| {
                        ui.menu_button(
                            RichText::new(format!(
                                "●  {}{}",
                                x32_color_name(channel_color),
                                if channel_color >= 8 { " · inverso" } else { "" }
                            ))
                            .strong()
                            .color(theme().text_main),
                            |ui| {
                                ui.set_min_width(380.0);
                                ui.label("Color de scribble strip · se guarda en la mesa");
                                ui.add_space(4.0);
                                for row in 0..4 {
                                    ui.horizontal(|ui| {
                                        for color in row * 4..row * 4 + 4 {
                                            let label = format!(
                                                "● {}{}",
                                                x32_color_name(color),
                                                if color >= 8 { " · inv." } else { "" }
                                            );
                                            let color_button = ui.add_sized(
                                                [88.0, 38.0],
                                                egui::Button::new(
                                                    RichText::new(label)
                                                        .size(text_size(12.0))
                                                        .strong()
                                                        .color(theme().text_main),
                                                )
                                                .fill(x32_color_tint(color))
                                                .stroke(Stroke::new(
                                                    1.0,
                                                    x32_color_rgb(color),
                                                ))
                                                .corner_radius(7),
                                            );
                                            if color_button
                                                .on_hover_text(format!(
                                                    "Aplicar {} a este canal",
                                                    x32_color_name(color)
                                                ))
                                                .clicked()
                                            {
                                                channel.color = color;
                                                let _ = command_sender.send(Command::Send(
                                                    color_path.clone(),
                                                    OscValue::Int(color),
                                                ));
                                                ui.close();
                                            }
                                        }
                                    });
                                }
                            },
                        )
                        .response
                        .on_hover_text("Cambiar el color de este canal en la X32");
                    });
                    if !connected {
                        ui.label(RichText::new("Conecta para editar el color").size(text_size(12.0)).color(theme().warning));
                    }
                }
                if show_eq_button {
                    ui.add_space(6.0);
                    if ui
                        .add(
                            egui::Button::new(RichText::new("EQ").strong().color(theme().accent_text))
                                .corner_radius(7)
                                .min_size(Vec2::new(strip_width - 20.0, 38.0)),
                        )
                        .on_hover_text("Abrir EQ de este canal")
                        .clicked()
                    {
                        if channel_kind == StripKind::Input {
                            open_eq = true;
                        } else {
                            open_bus_eq = true;
                        }
                    }
                }
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(5.0);
                let old_fader = channel.fader;
                let mut fader_finished = false;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = if compact { 4.0 } else { 8.0 };
                    let meter_width = if compact { 6.0 } else { 8.0 };
                    let (meter_rect, _) = ui.allocate_exact_size(
                        Vec2::new(meter_width, meter_height),
                        egui::Sense::hover(),
                    );
                    let painter = ui.painter();
                    painter.rect_filled(meter_rect, 2.0, theme().meter_track);
                    let fraction = meter_fraction(channel.meter);
                    if fraction > 0.0 {
                        let fill_height = meter_rect.height() * fraction;
                        let fill_rect = egui::Rect::from_min_max(
                            egui::pos2(meter_rect.left(), meter_rect.bottom() - fill_height),
                            meter_rect.right_bottom(),
                        );
                        let db = meter_db(channel.meter).unwrap_or(-60.0);
                        let color = if db >= 0.0 {
                            theme().meter_clip
                        } else if db >= -6.0 {
                            theme().meter_caution
                        } else {
                            theme().meter_good
                        };
                        painter.rect_filled(fill_rect, 2.0, color);
                    }
                    let (fader_rect, _) = ui.allocate_exact_size(
                        Vec2::new(fader_width, meter_height),
                        egui::Sense::hover(),
                    );
                    let knob_diameter = settings
                        .fader_knob_diameter
                        .min(fader_rect.height() - 8.0)
                        .max(18.0);
                    let half_knob = knob_diameter * 0.5;
                    let knob_top = fader_rect.top() + half_knob;
                    let knob_bottom = fader_rect.bottom() - half_knob;
                    let fader_response = ui.interact(
                        fader_rect,
                        ui.make_persistent_id(("channel_fader", last_index)),
                        egui::Sense::click_and_drag(),
                    );
                    fader_finished = fader_response.drag_stopped()
                        || fader_response.clicked()
                        || fader_response.double_clicked();
                    if fader_response.clicked() {
                        fader_response.request_focus();
                    }
                    if fader_response.clicked() || fader_response.dragged() {
                        if let Some(pointer) = ui.input(|input| input.pointer.interact_pos()) {
                            channel.fader = ((knob_bottom - pointer.y)
                                / (knob_bottom - knob_top).max(1.0))
                                .clamp(0.0, 1.0);
                        }
                    } else if fader_response.has_focus() {
                        let adjustment = ui.input(|input| {
                            let step = if input.modifiers.shift { 0.05 } else { 0.01 };
                            if input.key_pressed(egui::Key::ArrowUp)
                                || input.key_pressed(egui::Key::ArrowRight)
                            {
                                Some(step)
                            } else if input.key_pressed(egui::Key::ArrowDown)
                                || input.key_pressed(egui::Key::ArrowLeft)
                            {
                                Some(-step)
                            } else {
                                None
                            }
                        });
                        if let Some(adjustment) = adjustment {
                            channel.fader = (channel.fader + adjustment).clamp(0.0, 1.0);
                        }
                    }
                    if fader_response.double_clicked() {
                        channel.fader = 0.75;
                    }
                    let knob_center = egui::pos2(
                        fader_rect.center().x,
                        egui::lerp(knob_bottom..=knob_top, channel.fader),
                    );
                    let painter = ui.painter();
                    painter.rect_filled(fader_rect, 8.0, theme().fader_panel);
                    painter.rect_stroke(
                        fader_rect,
                        8.0,
                        Stroke::new(1.0, theme().outline),
                        egui::StrokeKind::Inside,
                    );
                    let groove_width = 12.0_f32.min(fader_rect.width() - 8.0).max(8.0);
                    let groove_rect = egui::Rect::from_center_size(
                        fader_rect.center(),
                        Vec2::new(groove_width, (fader_rect.height() - 16.0).max(1.0)),
                    );
                    painter.rect_filled(groove_rect, groove_width * 0.5, theme().fader_groove);
                    let active_rect = egui::Rect::from_min_max(
                        egui::pos2(groove_rect.left(), knob_center.y),
                        groove_rect.right_bottom(),
                    );
                    painter.rect_filled(active_rect, groove_width * 0.5, theme().accent);
                    painter.circle_filled(knob_center, half_knob, Color32::WHITE);
                    painter.circle_stroke(
                        knob_center,
                        half_knob,
                        Stroke::new(
                            if fader_response.hovered() { 2.5 } else { 2.0 },
                            if fader_response.hovered() { theme().accent } else { theme().text_main },
                        ),
                    );
                });
                if connected
                    && (fader_finished || ((channel.fader - old_fader).abs() > 0.0005
                    && last_send.elapsed() >= Duration::from_millis(18)))
                {
                    *last_send = Instant::now();
                    let _ = command_sender.send(Command::Send(
                        fader_path.clone(),
                        OscValue::Float(channel.fader),
                    ));
                }
                ui.label(
                    RichText::new(
                        fader_db(channel.fader)
                            .map(|db| format!("{db:+.1} dB"))
                            .unwrap_or_else(|| "−∞".into()),
                    )
                    .monospace()
                    .size(text_size(12.0))
                    .color(theme().text_secondary),
                );
                ui.add_space(7.0);
                let mute_text = if send_mode {
                    if channel.on { "SEND" } else { "SEND OFF" }
                } else if compact {
                    "M"
                } else {
                    "MUTE"
                };
                let mute_fill = if send_mode && channel.on {
                    theme().meter_good
                } else if !send_mode && !channel.on {
                    theme().meter_clip
                } else {
                    theme().outline
                };
                let mute_text_color = if (send_mode && channel.on) || (!send_mode && !channel.on) {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(36, 57, 64)
                };
                if ui
                    .add_enabled(
                        connected,
                        egui::Button::new(
                            RichText::new(mute_text)
                            .size(text_size(14.0))
                            .strong()
                            .color(mute_text_color),
                        )
                        .fill(mute_fill)
                        .corner_radius(7)
                        .min_size(Vec2::new(strip_width - 20.0, button_height)),
                    )
                    .on_hover_text(if send_mode {
                        format!("Activar o desactivar el envío al bus {send_bus:02}")
                    } else {
                        "Silenciar o activar este canal".into()
                    })
                    .clicked()
                {
                    channel.on = !channel.on;
                    let _ = command_sender.send(Command::Send(
                        on_path.clone(),
                        OscValue::Int(if channel.on { 1 } else { 0 }),
                    ));
                }
                let solo_fill = if channel.solo {
                    Color32::from_rgb(228, 172, 49)
                } else {
                    theme().outline
                };
                if let Some(solo_path) = solo_path {
                    if ui
                        .add_enabled(
                            connected,
                            egui::Button::new(
                                RichText::new(if compact { "S" } else { "SOLO" })
                                    .size(text_size(14.0))
                                    .strong()
                                    .color(Color32::from_rgb(36, 57, 64)),
                            )
                            .fill(solo_fill)
                            .corner_radius(7)
                            .min_size(Vec2::new(strip_width - 20.0, button_height)),
                        )
                        .on_hover_text("Activar o quitar solo en este canal")
                        .clicked()
                    {
                        channel.solo = !channel.solo;
                        let _ = command_sender.send(Command::Send(
                            solo_path,
                            OscValue::Int(if channel.solo { 1 } else { 0 }),
                        ));
                    }
                }
            });
        });
        if request_rename {
            self.rename_target = Some(index);
            self.rename_draft = name;
        }
        if open_eq {
            self.eq_open = Some(index);
            let _ = command_sender.send(Command::RequestEq(channel_number));
            let _ = command_sender.send(Command::RequestChannelProcessing(channel_number));
        }
        if open_bus_eq {
            self.bus_eq_open = Some(channel_number - 1);
            let _ = command_sender.send(Command::RequestBusEq(channel_number));
        }
    }

    fn bus_eq_window(&mut self, ctx: &egui::Context) {
        let Some(index) = self.bus_eq_open else { return; };
        let Some(bus_strip) = self.strips.iter().find(|strip| strip.kind == StripKind::Bus && strip.number == index + 1) else {
            self.bus_eq_open = None;
            return;
        };
        let title = format!("EQ de bus · {}", bus_strip.short_label());
        let bus_number = index + 1;
        let connected = self.online;
        let commands = self.commands.clone();
        let mut selected_band = self.selected_bus_eq_band.min(5);
        let mut keep_open = true;
        let state = &mut self.bus_eq[index];
        egui::Window::new(title)
            .open(&mut keep_open)
            .resizable(true)
            .default_size([900.0, 700.0])
            .min_width(560.0)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let sync_text = if state.seen { "Sincronizado con la mesa" } else { "Valores locales · aún sin sincronizar" };
                    ui.label(RichText::new(sync_text).color(if state.seen { theme().accent_text } else { theme().warning }));
                    if ui.add_enabled(connected, egui::Button::new("Leer de la mesa")).clicked() {
                        let _ = commands.send(Command::RequestBusEq(bus_number));
                    }
                });
                let old_on = state.on;
                ui.checkbox(&mut state.on, "Ecualizador activado");
                if old_on != state.on && connected {
                    let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/on"), OscValue::Int(i32::from(state.on))));
                }
                ui.separator();
                ui.label(RichText::new("CURVA ESTIMADA · arrastra los puntos para ajustar").size(text_size(13.0)).strong().color(theme().accent_text));
                let (edit, selected) = draw_eq_graph(ui, &state.bands, None, selected_band, state.on);
                if let Some(selected) = selected { selected_band = selected; }
                if let Some(EqGraphEdit::Band { index, frequency, gain }) = edit {
                    if let Some(band) = state.bands.get_mut(index) {
                        band.frequency = eq_frequency_to_raw(frequency, 20.0, 20_000.0);
                        band.gain = eq_gain_to_raw(gain);
                        selected_band = index;
                        if connected {
                            let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/f", index + 1), OscValue::Float(band.frequency)));
                            let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/g", index + 1), OscValue::Float(band.gain)));
                        }
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Selecciona banda").strong());
                    for band_index in 0..state.bands.len() {
                        if ui.selectable_label(selected_band == band_index, format!("Banda {}", band_index + 1)).clicked() {
                            selected_band = band_index;
                        }
                    }
                });
                let band = &mut state.bands[selected_band];
                glass_frame(12, theme().surface).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.heading(format!("Banda {}", selected_band + 1));
                        let old = band.on;
                        ui.checkbox(&mut band.on, "Activa");
                        if old != band.on && connected {
                            let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/on", selected_band + 1), OscValue::Int(i32::from(band.on))));
                        }
                        let old = band.kind;
                        egui::ComboBox::from_id_salt(("bus_eq_type", bus_number, selected_band))
                            .selected_text(eq_band_type_name(band.kind))
                            .show_ui(ui, |ui| {
                                for kind in 0..=5 { ui.selectable_value(&mut band.kind, kind, eq_band_type_name(kind)); }
                            });
                        if old != band.kind && connected {
                            let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/type", selected_band + 1), OscValue::Int(band.kind)));
                        }
                    });
                    ui.columns(2, |columns| {
                        let mut frequency = eq_frequency_from_raw(band.frequency, 20.0, 20_000.0);
                        if columns[0].add(egui::Slider::new(&mut frequency, 20.0..=20_000.0).logarithmic(true).suffix(" Hz").text("Frecuencia")).changed() {
                            band.frequency = eq_frequency_to_raw(frequency, 20.0, 20_000.0);
                            if connected { let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/f", selected_band + 1), OscValue::Float(band.frequency))); }
                        }
                        let mut gain = eq_gain_from_raw(band.gain);
                        if columns[1].add(egui::Slider::new(&mut gain, -15.0..=15.0).step_by(0.25).suffix(" dB").text("Ganancia")).changed() {
                            band.gain = eq_gain_to_raw(gain);
                            if connected { let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/g", selected_band + 1), OscValue::Float(band.gain))); }
                        }
                    });
                    let mut q = eq_q_from_raw(band.q);
                    if ui.add(egui::Slider::new(&mut q, 0.3..=10.0).logarithmic(true).suffix(" Q").text("Anchura")).changed() {
                        band.q = eq_q_to_raw(q);
                        if connected { let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/q", selected_band + 1), OscValue::Float(band.q))); }
                    }
                });
            });
        if !keep_open { self.bus_eq_open = None; }
        self.selected_bus_eq_band = selected_band;
    }
    fn preamp_window(&mut self, ctx: &egui::Context) {
        let Some(index) = self.preamp_open else {
            return;
        };
        let Some(channel) = self.strips.get(index) else {
            self.preamp_open = None;
            return;
        };
        let channel_number = channel.number;
        let title = format!(
            "CANAL / PREAMP - {} - {}",
            channel.short_label(),
            channel.name
        );
        let connected = self.online;
        let commands = self.commands.clone();
        let mut keep_open = true;
        let process = &mut self.channel_processing[index];
        egui::Window::new(title).open(&mut keep_open).resizable(true).default_width(430.0).show(ctx, |ui| {
            ui.label("Trim digital (solo tiene efecto en fuentes digitales)");
            let mut trim = linear_from_raw(process.trim, -18.0, 18.0);
            let old_trim = trim;
            ui.add(egui::Slider::new(&mut trim, -18.0..=18.0).step_by(0.25).suffix(" dB").text("Trim"));
            if (trim - old_trim).abs() > 0.001 {
                process.trim = linear_to_raw(trim, -18.0, 18.0);
                if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/preamp/trim"), OscValue::Float(process.trim))); }
            }
            let old_invert = process.invert;
            ui.checkbox(&mut process.invert, "Invertir polaridad");
            if old_invert != process.invert && connected {
                let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/preamp/invert"), OscValue::Int(i32::from(process.invert))));
            }
            let mut pan = linear_from_raw(process.pan, -100.0, 100.0);
            let old_pan = pan;
            ui.add(egui::Slider::new(&mut pan, -100.0..=100.0).step_by(2.0).text("Panorama").custom_formatter(|value, _| if value.abs() < 1.0 { "Centro".into() } else if value < 0.0 { format!("L {:.0}%", value.abs()) } else { format!("R {:.0}%", value) }));
            if (pan - old_pan).abs() > 0.01 {
                process.pan = linear_to_raw(pan, -100.0, 100.0);
                if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/mix/pan"), OscValue::Float(process.pan))); }
            }
            ui.separator();
            ui.label(RichText::new("ASIGNACION A GRUPOS").strong().color(theme().accent_text));
            ui.horizontal_wrapped(|ui| {
                for group in 0..DCAS {
                    let bit = 1_i32 << group;
                    let mut assigned = process.dca_mask & bit != 0;
                    if ui.checkbox(&mut assigned, format!("DCA {}", group + 1)).changed() {
                        if assigned { process.dca_mask |= bit; } else { process.dca_mask &= !bit; }
                        if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/grp/dca"), OscValue::Int(process.dca_mask))); }
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                for group in 0..6 {
                    let bit = 1_i32 << group;
                    let mut assigned = process.mute_mask & bit != 0;
                    if ui.checkbox(&mut assigned, format!("Mute Group {}", group + 1)).changed() {
                        if assigned { process.mute_mask |= bit; } else { process.mute_mask &= !bit; }
                        if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/grp/mute"), OscValue::Int(process.mute_mask))); }
                    }
                }
            });
            ui.separator();
            ui.label("La ganancia analógica y +48 V dependen del preamplificador físico asociado al canal. Se dejan fuera de esta pantalla para evitar cambiar una entrada equivocada.");
            if !process.seen { ui.colored_label(theme().warning, "Aún no se han leído valores de la mesa."); }
        });
        if !keep_open {
            self.preamp_open = None;
        }
    }

    fn gate_window(&mut self, ctx: &egui::Context) {
        let Some(index) = self.gate_open else { return };
        let Some(channel) = self.strips.get(index) else {
            self.gate_open = None;
            return;
        };
        let channel_number = channel.number;
        let title = format!("GATE - {} - {}", channel.short_label(), channel.name);
        let connected = self.online;
        let commands = self.commands.clone();
        let mut keep_open = true;
        let process_seen = self.channel_processing[index].seen;
        let gate = &mut self.channel_processing[index].gate;
        egui::Window::new(title).open(&mut keep_open).resizable(true).default_width(490.0).show(ctx, |ui| {
            let old_on = gate.on;
            ui.checkbox(&mut gate.on, "Gate activado");
            if old_on != gate.on && connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/on"), OscValue::Int(i32::from(gate.on)))); }

            let modes = ["Expander 2:1", "Expander 3:1", "Expander 4:1", "Gate", "Duck"];
            let old_mode = gate.mode;
            egui::ComboBox::from_id_salt(("gate_mode", channel_number)).selected_text(modes[gate.mode.clamp(0, 4) as usize]).show_ui(ui, |ui| {
                for (value, label) in modes.iter().enumerate() { ui.selectable_value(&mut gate.mode, value as i32, *label); }
            });
            if old_mode != gate.mode && connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/mode"), OscValue::Int(gate.mode))); }

            let mut threshold = linear_from_raw(gate.threshold, -80.0, 0.0);
            let old = threshold;
            ui.add(egui::Slider::new(&mut threshold, -80.0..=0.0).step_by(0.5).suffix(" dB").text("Umbral"));
            if (threshold - old).abs() > 0.001 { gate.threshold = linear_to_raw(threshold, -80.0, 0.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/thr"), OscValue::Float(gate.threshold))); } }

            let mut range = linear_from_raw(gate.range, 3.0, 60.0); let old = range;
            ui.add(egui::Slider::new(&mut range, 3.0..=60.0).suffix(" dB").text("Range"));
            if (range - old).abs() > 0.001 { gate.range = linear_to_raw(range, 3.0, 60.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/range"), OscValue::Float(gate.range))); } }

            let mut attack = linear_from_raw(gate.attack, 0.0, 120.0); let old = attack;
            ui.add(egui::Slider::new(&mut attack, 0.0..=120.0).suffix(" ms").text("Ataque"));
            if (attack - old).abs() > 0.001 { gate.attack = linear_to_raw(attack, 0.0, 120.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/attack"), OscValue::Float(gate.attack))); } }

            let mut hold = logarithmic_from_raw(gate.hold, 0.02, 2_000.0); let old = hold;
            ui.add(egui::Slider::new(&mut hold, 0.02..=2_000.0).logarithmic(true).suffix(" ms").text("Hold"));
            if (hold - old).abs() > 0.001 { gate.hold = logarithmic_to_raw(hold, 0.02, 2_000.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/hold"), OscValue::Float(gate.hold))); } }

            let mut release = logarithmic_from_raw(gate.release, 5.0, 4_000.0); let old = release;
            ui.add(egui::Slider::new(&mut release, 5.0..=4_000.0).logarithmic(true).suffix(" ms").text("Release"));
            if (release - old).abs() > 0.001 { gate.release = logarithmic_to_raw(release, 5.0, 4_000.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/release"), OscValue::Float(gate.release))); } }
            if !process_seen { ui.colored_label(theme().warning, "Valores locales de inicio; conecta la mesa para leer el canal antes de editarlo."); }
        });
        if !keep_open {
            self.gate_open = None;
        }
    }

    fn dynamics_window(&mut self, ctx: &egui::Context) {
        let Some(index) = self.dynamics_open else {
            return;
        };
        let Some(channel) = self.strips.get(index) else {
            self.dynamics_open = None;
            return;
        };
        let channel_number = channel.number;
        let title = format!("DINAMICA - {} - {}", channel.short_label(), channel.name);
        let connected = self.online;
        let commands = self.commands.clone();
        let mut keep_open = true;
        let dyns = &mut self.channel_processing[index].dynamics;
        egui::Window::new(title).open(&mut keep_open).resizable(true).default_width(500.0).show(ctx, |ui| {
            let old_on = dyns.on; ui.checkbox(&mut dyns.on, "Dinámica activada");
            if old_on != dyns.on && connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/on"), OscValue::Int(i32::from(dyns.on)))); }
            ui.horizontal(|ui| {
                let old = dyns.mode;
                egui::ComboBox::from_id_salt(("dyn_mode", channel_number)).selected_text(["Compresor", "Expansor"][dyns.mode.clamp(0, 1) as usize]).show_ui(ui, |ui| { ui.selectable_value(&mut dyns.mode, 0, "Compresor"); ui.selectable_value(&mut dyns.mode, 1, "Expansor"); });
                if old != dyns.mode && connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/mode"), OscValue::Int(dyns.mode))); }
                let old = dyns.detector;
                egui::ComboBox::from_id_salt(("dyn_detector", channel_number)).selected_text(["Peak", "RMS"][dyns.detector.clamp(0, 1) as usize]).show_ui(ui, |ui| { ui.selectable_value(&mut dyns.detector, 0, "Peak"); ui.selectable_value(&mut dyns.detector, 1, "RMS"); });
                if old != dyns.detector && connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/det"), OscValue::Int(dyns.detector))); }
            });

            let mut threshold = linear_from_raw(dyns.threshold, -60.0, 0.0); let old = threshold;
            ui.add(egui::Slider::new(&mut threshold, -60.0..=0.0).step_by(0.5).suffix(" dB").text("Umbral"));
            if (threshold - old).abs() > 0.001 { dyns.threshold = linear_to_raw(threshold, -60.0, 0.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/thr"), OscValue::Float(dyns.threshold))); } }

            const RATIOS: [&str; 12] = ["1.1:1", "1.3:1", "1.5:1", "2:1", "2.5:1", "3:1", "4:1", "5:1", "7:1", "10:1", "20:1", "100:1"];
            let old = dyns.ratio;
            egui::ComboBox::from_id_salt(("dyn_ratio", channel_number)).selected_text(format!("Ratio {}", RATIOS[dyns.ratio.clamp(0, 11) as usize])).show_ui(ui, |ui| { for (index, label) in RATIOS.iter().enumerate() { ui.selectable_value(&mut dyns.ratio, index as i32, *label); } });
            if old != dyns.ratio && connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/ratio"), OscValue::Int(dyns.ratio))); }

            let mut knee = linear_from_raw(dyns.knee, 0.0, 5.0); let old = knee;
            ui.add(egui::Slider::new(&mut knee, 0.0..=5.0).suffix(" dB").text("Knee"));
            if (knee - old).abs() > 0.001 { dyns.knee = linear_to_raw(knee, 0.0, 5.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/knee"), OscValue::Float(dyns.knee))); } }

            let mut makeup = linear_from_raw(dyns.makeup, 0.0, 24.0); let old = makeup;
            ui.add(egui::Slider::new(&mut makeup, 0.0..=24.0).step_by(0.5).suffix(" dB").text("Make-up"));
            if (makeup - old).abs() > 0.001 { dyns.makeup = linear_to_raw(makeup, 0.0, 24.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/mgain"), OscValue::Float(dyns.makeup))); } }

            let mut attack = linear_from_raw(dyns.attack, 0.0, 120.0); let old = attack;
            ui.add(egui::Slider::new(&mut attack, 0.0..=120.0).suffix(" ms").text("Ataque"));
            if (attack - old).abs() > 0.001 { dyns.attack = linear_to_raw(attack, 0.0, 120.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/attack"), OscValue::Float(dyns.attack))); } }

            let mut hold = logarithmic_from_raw(dyns.hold, 0.02, 2_000.0); let old = hold;
            ui.add(egui::Slider::new(&mut hold, 0.02..=2_000.0).logarithmic(true).suffix(" ms").text("Hold"));
            if (hold - old).abs() > 0.001 { dyns.hold = logarithmic_to_raw(hold, 0.02, 2_000.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/hold"), OscValue::Float(dyns.hold))); } }

            let mut release = logarithmic_from_raw(dyns.release, 5.0, 4_000.0); let old = release;
            ui.add(egui::Slider::new(&mut release, 5.0..=4_000.0).logarithmic(true).suffix(" ms").text("Release"));
            if (release - old).abs() > 0.001 { dyns.release = logarithmic_to_raw(release, 5.0, 4_000.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/release"), OscValue::Float(dyns.release))); } }

            let mut mix = linear_from_raw(dyns.mix, 0.0, 100.0); let old = mix;
            ui.add(egui::Slider::new(&mut mix, 0.0..=100.0).suffix(" %").text("Mezcla paralela"));
            if (mix - old).abs() > 0.001 { dyns.mix = linear_to_raw(mix, 0.0, 100.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/mix"), OscValue::Float(dyns.mix))); } }
            ui.label("La compresión y el make-up afectan al nivel. Compara con el mismo volumen percibido.");
        });
        if !keep_open {
            self.dynamics_open = None;
        }
    }

    fn eq_window(&mut self, ctx: &egui::Context) {
        let Some(channel_index) = self.eq_open else { return; };
        let Some(channel) = self.strips.get(channel_index) else {
            self.eq_open = None;
            return;
        };
        let title = format!("EQ · {} · {}", channel.short_label(), channel.name);
        let channel_number = channel.number;
        let connected = self.online;
        let commands = self.commands.clone();
        let presets = self.eq_presets.clone();
        let channel_presets = self.channel_presets.clone();
        let mut selected_preset = self.selected_eq_preset.min(presets.len().saturating_sub(1));
        let mut selected_band = self.selected_eq_band.min(3);
        let mut keep_open = true;
        let eq = &mut self.channel_eq[channel_index];
        let processing = &mut self.channel_processing[channel_index];

        egui::Window::new(title)
            .open(&mut keep_open)
            .resizable(true)
            .default_size([900.0, 720.0])
            .min_width(560.0)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let status = if eq.seen {
                        "Sincronizado con la mesa"
                    } else if connected {
                        "Esperando lectura de la mesa"
                    } else {
                        "Edición local · pendiente de sincronizar"
                    };
                    ui.label(RichText::new(status).size(text_size(14.0)).color(if eq.seen { theme().accent_text } else { theme().warning }));
                    if ui.add_enabled(connected, egui::Button::new("Leer de la mesa")).clicked() {
                        let _ = commands.send(Command::RequestEq(channel_number));
                    }
                });

                glass_frame(12, theme().surface).show(ui, |ui| {
                    ui.label(RichText::new("PRESET DE EQ").strong().color(theme().accent_text));
                    ui.horizontal_wrapped(|ui| {
                        egui::ComboBox::from_id_salt("channel_eq_preset")
                            .width(260.0)
                            .selected_text(presets.get(selected_preset).map(|preset| preset.name.as_str()).unwrap_or("Plano"))
                            .show_ui(ui, |ui| {
                                for (index, preset) in presets.iter().enumerate() {
                                    ui.selectable_value(&mut selected_preset, index, &preset.name);
                                }
                            });
                        self.selected_eq_preset = selected_preset;
                        if ui.add(egui::Button::new("Aplicar preset").fill(theme().accent).corner_radius(7)).clicked() {
                            if let Some(preset) = presets.get(selected_preset) {
                                *eq = preset.state.clone();
                                if connected {
                                    for (path, value) in channel_eq_messages(channel_number, eq) {
                                        let _ = commands.send(Command::Send(path, value));
                                    }
                                }
                            }
                        }
                    });
                    ui.label(RichText::new("Voz, coros, bombo, caja, bajo, guitarras, piano y más. Son puntos de partida: escucha y ajusta cada fuente.").size(text_size(14.0)).color(theme().text_secondary));
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.new_eq_preset_name).hint_text("Nombre para guardar este EQ").desired_width(240.0));
                        if ui.add_enabled(!self.new_eq_preset_name.trim().is_empty(), egui::Button::new("Guardar EQ como preset")).clicked() {
                            let name = self.new_eq_preset_name.trim().to_owned();
                            if !name.is_empty() {
                                self.eq_presets.push(EqPreset { name, built_in: false, state: eq.clone() });
                                self.selected_eq_preset = self.eq_presets.len() - 1;
                                save_custom_eq_presets(&self.eq_presets);
                                self.new_eq_preset_name.clear();
                            }
                        }
                    });
                });

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    let old_eq_on = eq.eq_on;
                    ui.checkbox(&mut eq.eq_on, "EQ activado");
                    if old_eq_on != eq.eq_on && connected {
                        let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/on"), OscValue::Int(i32::from(eq.eq_on))));
                    }
                    ui.separator();
                    let old_hpf_on = eq.hpf_on;
                    ui.checkbox(&mut eq.hpf_on, "Filtro pasa altos");
                    if old_hpf_on != eq.hpf_on && connected {
                        let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/preamp/hpon"), OscValue::Int(i32::from(eq.hpf_on))));
                    }
                    let mut hpf_hz = eq_frequency_from_raw(eq.hpf, 20.0, 400.0);
                    if ui.add_enabled(eq.hpf_on, egui::Slider::new(&mut hpf_hz, 20.0..=400.0).logarithmic(true).suffix(" Hz").text("Corte")).changed() {
                        eq.hpf = eq_frequency_to_raw(hpf_hz, 20.0, 400.0);
                        if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/preamp/hpf"), OscValue::Float(eq.hpf))); }
                    }
                });

                ui.label(RichText::new("CURVA ESTIMADA · arrastra los puntos para ajustar").size(text_size(13.0)).strong().color(theme().accent_text));
                let hpf_frequency = eq.hpf_on.then(|| eq_frequency_from_raw(eq.hpf, 20.0, 400.0));
                let (graph_edit, selected) = draw_eq_graph(ui, &eq.bands, hpf_frequency, selected_band, eq.eq_on);
                if let Some(selected) = selected { selected_band = selected; }
                match graph_edit {
                    Some(EqGraphEdit::Band { index, frequency, gain }) => {
                        if let Some(band) = eq.bands.get_mut(index) {
                            band.frequency = eq_frequency_to_raw(frequency, 20.0, 20_000.0);
                            band.gain = eq_gain_to_raw(gain);
                            selected_band = index;
                            if connected {
                                let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/f", index + 1), OscValue::Float(band.frequency)));
                                let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/g", index + 1), OscValue::Float(band.gain)));
                            }
                        }
                    }
                    Some(EqGraphEdit::Hpf { frequency }) => {
                        eq.hpf = eq_frequency_to_raw(frequency, 20.0, 400.0);
                        if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/preamp/hpf"), OscValue::Float(eq.hpf))); }
                    }
                    None => {}
                }

                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("BANDAS").strong().color(theme().accent_text));
                    for band_index in 0..eq.bands.len() {
                        if ui.selectable_label(selected_band == band_index, format!("Banda {}", band_index + 1)).clicked() {
                            selected_band = band_index;
                        }
                    }
                });
                let band = &mut eq.bands[selected_band];
                glass_frame(12, theme().surface).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.heading(format!("Banda {}", selected_band + 1));
                        let old_on = band.on;
                        ui.checkbox(&mut band.on, "Activa");
                        if old_on != band.on && connected {
                            let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/on", selected_band + 1), OscValue::Int(i32::from(band.on))));
                        }
                        let old_kind = band.kind;
                        egui::ComboBox::from_id_salt(("eq_band_type", channel_number, selected_band))
                            .selected_text(eq_band_type_name(band.kind))
                            .show_ui(ui, |ui| {
                                for kind in 0..=5 { ui.selectable_value(&mut band.kind, kind, eq_band_type_name(kind)); }
                            });
                        if old_kind != band.kind && connected {
                            let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/type", selected_band + 1), OscValue::Int(band.kind)));
                        }
                    });
                    ui.add_enabled_ui(band.on, |ui| {
                        ui.columns(2, |columns| {
                            let mut frequency = eq_frequency_from_raw(band.frequency, 20.0, 20_000.0);
                            if columns[0].add(egui::Slider::new(&mut frequency, 20.0..=20_000.0).logarithmic(true).suffix(" Hz").text("Frecuencia")).changed() {
                                band.frequency = eq_frequency_to_raw(frequency, 20.0, 20_000.0);
                                if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/f", selected_band + 1), OscValue::Float(band.frequency))); }
                            }
                            let mut gain = eq_gain_from_raw(band.gain);
                            if columns[1].add(egui::Slider::new(&mut gain, -15.0..=15.0).step_by(0.25).suffix(" dB").text("Ganancia")).changed() {
                                band.gain = eq_gain_to_raw(gain);
                                if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/g", selected_band + 1), OscValue::Float(band.gain))); }
                            }
                        });
                        let mut q = eq_q_from_raw(band.q);
                        if ui.add(egui::Slider::new(&mut q, 0.3..=10.0).logarithmic(true).suffix(" Q").text("Anchura")).changed() {
                            band.q = eq_q_to_raw(q);
                            if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/q", selected_band + 1), OscValue::Float(band.q))); }
                        }
                    });
                });

                ui.collapsing("Presets completos de canal", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("EQ + procesado").strong());
                        let mut selected = self.selected_channel_preset.min(channel_presets.len().saturating_sub(1));
                        egui::ComboBox::from_id_salt("full_channel_preset")
                            .width(240.0)
                            .selected_text(channel_presets.get(selected).map(|preset| preset.name.as_str()).unwrap_or("Sin presets guardados"))
                            .show_ui(ui, |ui| {
                                for (index, preset) in channel_presets.iter().enumerate() {
                                    ui.selectable_value(&mut selected, index, &preset.name);
                                }
                            });
                        self.selected_channel_preset = selected;
                        if ui.add_enabled(!channel_presets.is_empty(), egui::Button::new("Aplicar al canal").fill(theme().accent).corner_radius(7)).clicked() {
                            if let Some(preset) = channel_presets.get(selected) {
                                *eq = preset.eq.clone();
                                *processing = preset.processing;
                                if connected {
                                    for (path, value) in channel_eq_messages(channel_number, eq).into_iter().chain(channel_processing_messages(channel_number, processing)) {
                                        let _ = commands.send(Command::Send(path, value));
                                    }
                                }
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.new_channel_preset_name).hint_text("Nombre para guardar el canal").desired_width(255.0));
                        if ui.add_enabled(!self.new_channel_preset_name.trim().is_empty(), egui::Button::new("Guardar canal completo")).clicked() {
                            let name = self.new_channel_preset_name.trim().to_owned();
                            if !name.is_empty() {
                                self.channel_presets.push(ChannelPreset { name, eq: eq.clone(), processing: *processing });
                                self.selected_channel_preset = self.channel_presets.len() - 1;
                                save_channel_presets(&self.channel_presets);
                                self.new_channel_preset_name.clear();
                            }
                        }
                    });
                    ui.label("Incluye EQ, filtro pasa altos, trim, polaridad, panorama, gate, dinamica y grupos; no incluye fuente, envios ni fader.");
                });
            });

        if !keep_open { self.eq_open = None; }
        self.selected_eq_band = selected_band;
        self.selected_eq_preset = selected_preset;
    }
}

impl eframe::App for X32App {
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.process_events();
        theme::set_theme(self.settings.dark_theme);
        theme::set_text_scale(self.settings.text_scale);
        let ctx = root_ui.ctx().clone();
        ctx.request_repaint_after(Duration::from_millis(40));
        ctx.set_zoom_factor(self.settings.ui_scale);

        let mut style = (*ctx.style_of(egui::Theme::Light)).clone();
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
        visuals.widgets.active.fg_stroke = Stroke::new(1.6, Color32::WHITE);
        visuals.widgets.active.bg_stroke = Stroke::new(1.2, theme().accent_hover);
        visuals.widgets.open.bg_fill = theme().accent_soft;
        visuals.widgets.open.fg_stroke = Stroke::new(1.5, theme().accent_hover);
        visuals.selection.bg_fill = theme().accent;
        visuals.override_text_color = Some(theme().text_main);
        visuals.disabled_alpha = 0.78;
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
                    .shadow(egui::Shadow {
                        offset: [0, 5],
                        blur: 20,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(28, 54, 80, 24),
                    }),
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
                            RichText::new("MIXER · OSC / ETHERNET")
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
                    ui.add(
                        egui::TextEdit::singleline(&mut self.host)
                            .desired_width(145.0)
                            .font(egui::TextStyle::Monospace),
                    );
                    ui.label(
                        RichText::new("UDP")
                            .size(text_size(12.0))
                            .color(theme().text_secondary),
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
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add_sized([128.0, 44.0], egui::Button::new(RichText::new("Apariencia").size(text_size(14.0)).strong().color(Color32::WHITE)).fill(theme().accent).corner_radius(8)).clicked() {
                            self.settings_open = !self.settings_open;
                        }
                        ui.label(
                            RichText::new("X32 RACK · FW 4.x")
                                .size(text_size(13.0))
                                .color(theme().text_secondary),
                        );
                    });
                });
            });

        egui::CentralPanel::default().frame(Frame::new().fill(theme().canvas).inner_margin(egui::Margin::symmetric(16, 16))).show(root_ui, |ui| {
            let canvas = ui.max_rect();
            let painter = ui.painter();
            painter.circle_filled(
                egui::pos2(canvas.right() - 130.0, canvas.top() + 120.0),
                300.0,
                Color32::from_rgba_unmultiplied(100, 177, 229, 24),
            );
            painter.circle_filled(
                egui::pos2(canvas.left() + 120.0, canvas.bottom() - 70.0),
                260.0,
                Color32::from_rgba_unmultiplied(115, 151, 221, 18),
            );
            painter.circle_stroke(
                egui::pos2(canvas.right() - 170.0, canvas.top() + 150.0),
                380.0,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 85)),
            );
            // Use the visible, DPI-scaled egui clip rectangle, not the layout's
            // potentially unbounded available height inside a scroll area.
            let visible_height = (ui.clip_rect().bottom() - ui.cursor().top()).max(0.0);
            let header_height = (visible_height - 400.0).max(40.0).min(visible_height);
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
                            let selected = self.layer == layer;
                            let fill = if selected { theme().accent } else { theme().surface };
                            let text_color = if selected { Color32::WHITE } else { theme().text_secondary };
                            let label = layer.label();
                            let width = if label.len() > 10 { 148.0 } else { 118.0 };
                            if ui.add_sized([width, 48.0], egui::Button::new(RichText::new(label).size(text_size(13.0)).strong().color(text_color)).fill(fill).stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 235))).corner_radius(14)).clicked() {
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
                            let selected = self.layer == layer;
                            let fill = if selected { theme().accent } else { theme().surface };
                            let text_color = if selected { Color32::WHITE } else { theme().text_secondary };
                            if ui.add_sized([118.0, 48.0], egui::Button::new(RichText::new(layer.label()).size(text_size(13.0)).strong().color(text_color)).fill(fill).stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 235))).corner_radius(14)).clicked() {
                                self.layer = layer;
                            }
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
                        let _ = self.commands.send(Command::RequestChannelProcessing(channel_number));
                    }
                    if ui.add_sized([90.0, 42.0], egui::Button::new(RichText::new("Gate").strong()).corner_radius(8)).clicked() {
                        self.gate_open = Some(target); self.preamp_open = None; self.dynamics_open = None; self.eq_open = None;
                        let _ = self.commands.send(Command::RequestChannelProcessing(channel_number));
                    }
                    if ui.add_sized([110.0, 42.0], egui::Button::new(RichText::new("Dinámica").strong()).corner_radius(8)).clicked() {
                        self.dynamics_open = Some(target); self.preamp_open = None; self.gate_open = None; self.eq_open = None;
                        let _ = self.commands.send(Command::RequestChannelProcessing(channel_number));
                    }
                    if ui.add_sized([120.0, 42.0], egui::Button::new(RichText::new("EQ y presets").strong().color(Color32::WHITE)).fill(theme().accent).corner_radius(8)).clicked() {
                        self.eq_open = Some(target); self.preamp_open = None; self.gate_open = None; self.dynamics_open = None;
                        let _ = self.commands.send(Command::RequestEq(channel_number));
                        let _ = self.commands.send(Command::RequestChannelProcessing(channel_number));
                    }
                });
            });
            ui.add_space(12.0);
            }

            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Grupos de mute").strong().color(theme().accent_text));
                for group in 1..=6 {
                    if ui.add_enabled(self.online, egui::Button::new(RichText::new(format!("MG {group}")).color(if self.mute_groups[group - 1] { Color32::WHITE } else { theme().text_main })).fill(if self.mute_groups[group - 1] { theme().meter_clip } else { theme().surface_alt })).on_hover_text(format!("Alternar el grupo de mute {group}")).clicked() {
                        self.mute_groups[group - 1] = !self.mute_groups[group - 1];
                        let _ = self.commands.send(Command::Send(format!("/config/mute/{group}"), OscValue::Int(i32::from(self.mute_groups[group - 1]))));
                    }
                }
            });
            ui.add_space(10.0);

            if self.settings_open {
                liquid_glass_frame(16).show(ui, |ui| {
                    ui.label(RichText::new("Ajustes de interfaz").size(text_size(14.0)).strong().color(theme().accent_text));
                    let before = self.settings;
                    ui.label("Ajusta los controles a tu pantalla. Los cambios se guardan automáticamente.");
                    ui.horizontal(|ui| {
                        ui.label("Tema");
                        ui.selectable_value(&mut self.settings.dark_theme, true, "Oscuro");
                        ui.selectable_value(&mut self.settings.dark_theme, false, "Claro");
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::Slider::new(&mut self.settings.ui_scale, 0.8..=1.5).step_by(0.05).text("Escala de interfaz").suffix("×"));
                        ui.add(egui::Slider::new(&mut self.settings.text_scale, 0.85..=1.5).step_by(0.05).text("Tamaño de texto").suffix("×"));
                        ui.add(egui::Slider::new(&mut self.settings.button_height, 40.0..=72.0).text("Botones (alto)").suffix(" px"));
                        ui.add(egui::Slider::new(&mut self.settings.fader_width, 16.0..=48.0).text("Fader (ancho)").suffix(" px"));
                        ui.add(egui::Slider::new(&mut self.settings.fader_knob_diameter, 20.0..=64.0).text("Pomo del fader").suffix(" px"))
                            .on_hover_text("Ajusta el diámetro del pomo; la pista gana el ancho necesario automáticamente.");
                        ui.add(egui::Slider::new(&mut self.settings.fader_height, 150.0..=360.0).text("Fader (alto)").suffix(" px"));
                        ui.add(egui::Slider::new(&mut self.settings.channel_width, 60.0..=120.0).text("Pista (ancho)").suffix(" px"));
                    });
                    if (before.ui_scale - self.settings.ui_scale).abs() > 0.01
                        || before.dark_theme != self.settings.dark_theme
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
                ui.add_space(10.0);
            }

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
            liquid_glass_frame(16).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("VISTA DE DIRECTO").size(text_size(14.0)).strong().color(theme().accent_text));
                    ui.label(RichText::new("Controles grandes, contraste claro y canales ajustados al ancho disponible.").size(text_size(14.0)).color(theme().text_secondary));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new("RUST  ·  EGUI  ·  OSC/UDP").size(text_size(13.0)).monospace().color(theme().text_secondary));
                    });
                });
            });
            });

            if self.layer == Layer::FxRack {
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
        self.bus_eq_window(&ctx);
        self.preamp_window(&ctx);
        self.gate_window(&ctx);
        self.dynamics_window(&ctx);
        self.eq_window(&ctx);
        self.rename_window(&ctx);
    }
}
