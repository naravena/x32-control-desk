use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProcessingTab { Channel, Gate, Dynamics, Eq }

impl X32App {
    fn select_processing_panel(&mut self, tab: ProcessingTab) {
        let index = self.selected_processing_channel.min(CHANNELS - 1);
        self.preamp_open = (tab == ProcessingTab::Channel).then_some(index);
        self.gate_open = (tab == ProcessingTab::Gate).then_some(index);
        self.dynamics_open = (tab == ProcessingTab::Dynamics).then_some(index);
        self.eq_open = (tab == ProcessingTab::Eq).then_some(index);
        self.processing_panel_open = true;
        let channel = index + 1;
        if tab == ProcessingTab::Eq { let _ = self.commands.send(Command::RequestEq(channel)); }
        let _ = self.commands.send(Command::RequestChannelProcessing(channel));
    }

    pub(super) fn processing_panel(&mut self, parent_ui: &mut egui::Ui) {
        if !self.processing_panel_open { return; }
        let tab = if self.gate_open.is_some() { ProcessingTab::Gate }
            else if self.dynamics_open.is_some() { ProcessingTab::Dynamics }
            else if self.eq_open.is_some() { ProcessingTab::Eq }
            else { ProcessingTab::Channel };
        let mut close_panel = false;
        egui::Panel::right("channel_processing_panel")
            .resizable(true)
            .default_size(420.0)
            .size_range(360.0..=540.0)
            .show(parent_ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("Procesado de canal");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Cerrar").on_hover_text("Ocultar el panel de procesado").clicked() { close_panel = true; }
                    });
                });
                let previous_target = self.selected_processing_channel;
                ui.horizontal_wrapped(|ui| {
                    ui.label("Canal");
                    egui::ComboBox::from_id_salt("channel_processing_sidepanel_target")
                        .selected_text(format!("{} · {}", self.strips[self.selected_processing_channel].short_label(), self.strips[self.selected_processing_channel].name))
                        .show_ui(ui, |ui| {
                            for (index, channel) in self.strips.iter().take(CHANNELS).enumerate() {
                                ui.selectable_value(&mut self.selected_processing_channel, index, format!("{} · {}", channel.short_label(), channel.name));
                            }
                        });
                });
                if self.selected_processing_channel != previous_target {
                    self.select_processing_panel(tab);
                }
                let target = self.selected_processing_channel;
                ui.horizontal_wrapped(|ui| {
                    for (candidate, label) in [
                        (ProcessingTab::Channel, "Canal"),
                        (ProcessingTab::Gate, "Gate"),
                        (ProcessingTab::Dynamics, "Dinámica"),
                        (ProcessingTab::Eq, "EQ"),
                    ] {
                        if ui.selectable_label(tab == candidate, label).clicked() {
                            self.select_processing_panel(candidate);
                        }
                    }
                });
                if self.selected_processing_channel == target {
                    // Keep the active processing view pointed at the channel chosen above.
                    if let Some(index) = self.preamp_open.as_mut() { *index = target; }
                    if let Some(index) = self.gate_open.as_mut() { *index = target; }
                    if let Some(index) = self.dynamics_open.as_mut() { *index = target; }
                    if let Some(index) = self.eq_open.as_mut() { *index = target; }
                }
                ui.separator();
                if !self.online {
                    ui.label(RichText::new("Sin conexión: valores locales; los cambios no se envían a la mesa.")
                        .color(theme().warning));
                }
                match tab {
                    ProcessingTab::Channel => self.preamp_panel(ui),
                    ProcessingTab::Gate => self.gate_panel(ui),
                    ProcessingTab::Dynamics => self.dynamics_panel(ui),
                    ProcessingTab::Eq => self.eq_panel(ui),
                }
            });
        if close_panel { self.processing_panel_open = false; }
    }

    pub(super) fn bus_eq_window(&mut self, ctx: &egui::Context) {
        let Some(index) = self.bus_eq_open else { return; };
        let Some(bus_strip) = self.strips.iter().find(|strip| strip.kind == StripKind::Bus && strip.number == index + 1) else {
            self.bus_eq_open = None;
            return;
        };
        let title = format!("EQ de bus · {}", bus_strip.short_label());
        let bus_color = bus_strip.color;
        let bus_number = index + 1;
        let connected = self.online;
        let commands = self.commands.clone();
        let external_bands: [bool; 6] = std::array::from_fn(|band| {
            ["f", "g", "q"].iter().any(|field| self.external_change_recent(&format!("/bus/{bus_number:02}/eq/{}/{field}", band + 1)))
        });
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
                let (edit, selected) = draw_eq_graph(ui, &state.bands, None, selected_band, state.on, bus_color, &external_bands);
                if let Some(selected) = selected { selected_band = selected; }
                match edit {
                    Some(EqGraphEdit::Band { index, frequency, gain }) => {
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
                    Some(EqGraphEdit::BandGainReset { index }) => {
                        if let Some(band) = state.bands.get_mut(index) {
                            band.gain = eq_gain_to_raw(0.0);
                            selected_band = index;
                            if connected { let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/g", index + 1), OscValue::Float(band.gain))); }
                        }
                    }
                    Some(EqGraphEdit::BandQ { index, q }) => {
                        if let Some(band) = state.bands.get_mut(index) {
                            band.q = eq_q_to_raw(q);
                            selected_band = index;
                            if connected { let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/q", index + 1), OscValue::Float(band.q))); }
                        }
                    }
                    _ => {}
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
                        let response = columns[0].add(egui::Slider::new(&mut frequency, 20.0..=20_000.0).logarithmic(true).suffix(" Hz").text("Frecuencia"));
                        let wheel_changed = wheel_adjust_numeric(&columns[0], &response, &mut frequency, 20.0, 20_000.0, 1.0, true);
                        if response.changed() || wheel_changed {
                            band.frequency = eq_frequency_to_raw(frequency, 20.0, 20_000.0);
                            if connected { let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/f", selected_band + 1), OscValue::Float(band.frequency))); }
                        }
                        let mut gain = eq_gain_from_raw(band.gain);
                        let response = columns[1].add(egui::Slider::new(&mut gain, -15.0..=15.0).step_by(0.25).suffix(" dB").text("Ganancia"));
                        let wheel_changed = wheel_adjust_numeric(&columns[1], &response, &mut gain, -15.0, 15.0, 0.25, false);
                        if response.changed() || wheel_changed {
                            band.gain = eq_gain_to_raw(gain);
                            if connected { let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/g", selected_band + 1), OscValue::Float(band.gain))); }
                        }
                    });
                    let mut q = eq_q_from_raw(band.q);
                    let response = ui.add(egui::Slider::new(&mut q, 0.3..=10.0).logarithmic(true).suffix(" Q").text("Anchura"));
                    let wheel_changed = wheel_adjust_numeric(ui, &response, &mut q, 0.3, 10.0, 0.1, true);
                    if response.changed() || wheel_changed {
                        band.q = eq_q_to_raw(q);
                        if connected { let _ = commands.send(Command::Send(format!("/bus/{bus_number:02}/eq/{}/q", selected_band + 1), OscValue::Float(band.q))); }
                    }
                });
            });
        if !keep_open { self.bus_eq_open = None; }
        self.selected_bus_eq_band = selected_band;
    }
    pub(super) fn preamp_panel(&mut self, parent_ui: &mut egui::Ui) {
        let Some(index) = self.preamp_open else {
            return;
        };
        let Some(channel) = self.strips.get(index) else {
            self.preamp_open = None;
            return;
        };
        let channel_number = channel.number;
        let connected = self.online;
        let commands = self.commands.clone();
        let process = &mut self.channel_processing[index];
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(parent_ui, |ui| {
            ui.label("Trim digital (solo tiene efecto en fuentes digitales)");
            let mut trim = linear_from_raw(process.trim, -18.0, 18.0);
            let old_trim = trim;
            let trim_response = ui.add(egui::Slider::new(&mut trim, -18.0..=18.0).step_by(0.25).suffix(" dB").text("Trim"));
            let trim_wheel_changed = wheel_adjust_numeric(ui, &trim_response, &mut trim, -18.0, 18.0, 0.25, false);
            if trim_wheel_changed || (trim - old_trim).abs() > 0.001 {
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
            let pan_response = ui.add(egui::Slider::new(&mut pan, -100.0..=100.0).step_by(2.0).text("Panorama").custom_formatter(|value, _| if value.abs() < 1.0 { "Centro".into() } else if value < 0.0 { format!("L {:.0}%", value.abs()) } else { format!("R {:.0}%", value) }));
            if pan_response.double_clicked() { pan = 0.0; }
            let pan_wheel_changed = wheel_adjust_numeric(ui, &pan_response, &mut pan, -100.0, 100.0, 2.0, false);
            if pan_wheel_changed || (pan - old_pan).abs() > 0.01 {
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
    }

    pub(super) fn gate_panel(&mut self, parent_ui: &mut egui::Ui) {
        let Some(index) = self.gate_open else { return };
        let Some(channel) = self.strips.get(index) else {
            self.gate_open = None;
            return;
        };
        let channel_number = channel.number;
        let connected = self.online;
        let commands = self.commands.clone();
        let process_seen = self.channel_processing[index].seen;
        let gate = &mut self.channel_processing[index].gate;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(parent_ui, |ui| {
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
            let response = ui.add(egui::Slider::new(&mut threshold, -80.0..=0.0).step_by(0.5).suffix(" dB").text("Umbral"));
            let wheel_changed = wheel_adjust_numeric(ui, &response, &mut threshold, -80.0, 0.0, 0.5, false);
            if wheel_changed || (threshold - old).abs() > 0.001 { gate.threshold = linear_to_raw(threshold, -80.0, 0.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/thr"), OscValue::Float(gate.threshold))); } }

            let mut range = linear_from_raw(gate.range, 3.0, 60.0); let old = range;
            let response = ui.add(egui::Slider::new(&mut range, 3.0..=60.0).suffix(" dB").text("Range"));
            let wheel_changed = wheel_adjust_numeric(ui, &response, &mut range, 3.0, 60.0, 0.5, false);
            if wheel_changed || (range - old).abs() > 0.001 { gate.range = linear_to_raw(range, 3.0, 60.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/range"), OscValue::Float(gate.range))); } }

            let mut attack = linear_from_raw(gate.attack, 0.0, 120.0); let old = attack;
            let response = ui.add(egui::Slider::new(&mut attack, 0.0..=120.0).suffix(" ms").text("Ataque"));
            let wheel_changed = wheel_adjust_numeric(ui, &response, &mut attack, 0.0, 120.0, 1.0, false);
            if wheel_changed || (attack - old).abs() > 0.001 { gate.attack = linear_to_raw(attack, 0.0, 120.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/attack"), OscValue::Float(gate.attack))); } }

            let mut hold = logarithmic_from_raw(gate.hold, 0.02, 2_000.0); let old = hold;
            let response = ui.add(egui::Slider::new(&mut hold, 0.02..=2_000.0).logarithmic(true).suffix(" ms").text("Hold"));
            let wheel_changed = wheel_adjust_numeric(ui, &response, &mut hold, 0.02, 2_000.0, 1.0, true);
            if wheel_changed || (hold - old).abs() > 0.001 { gate.hold = logarithmic_to_raw(hold, 0.02, 2_000.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/hold"), OscValue::Float(gate.hold))); } }

            let mut release = logarithmic_from_raw(gate.release, 5.0, 4_000.0); let old = release;
            let response = ui.add(egui::Slider::new(&mut release, 5.0..=4_000.0).logarithmic(true).suffix(" ms").text("Release"));
            let wheel_changed = wheel_adjust_numeric(ui, &response, &mut release, 5.0, 4_000.0, 1.0, true);
            if wheel_changed || (release - old).abs() > 0.001 { gate.release = logarithmic_to_raw(release, 5.0, 4_000.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/gate/release"), OscValue::Float(gate.release))); } }
            if !process_seen { ui.colored_label(theme().warning, "Valores locales de inicio; conecta la mesa para leer el canal antes de editarlo."); }
        });
    }

    pub(super) fn dynamics_panel(&mut self, parent_ui: &mut egui::Ui) {
        let Some(index) = self.dynamics_open else {
            return;
        };
        let Some(channel) = self.strips.get(index) else {
            self.dynamics_open = None;
            return;
        };
        let channel_number = channel.number;
        let connected = self.online;
        let commands = self.commands.clone();
        let dyns = &mut self.channel_processing[index].dynamics;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(parent_ui, |ui| {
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
            let response = ui.add(egui::Slider::new(&mut threshold, -60.0..=0.0).step_by(0.5).suffix(" dB").text("Umbral"));
            let wheel_changed = wheel_adjust_numeric(ui, &response, &mut threshold, -60.0, 0.0, 0.5, false);
            if wheel_changed || (threshold - old).abs() > 0.001 { dyns.threshold = linear_to_raw(threshold, -60.0, 0.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/thr"), OscValue::Float(dyns.threshold))); } }

            const RATIOS: [&str; 12] = ["1.1:1", "1.3:1", "1.5:1", "2:1", "2.5:1", "3:1", "4:1", "5:1", "7:1", "10:1", "20:1", "100:1"];
            let old = dyns.ratio;
            egui::ComboBox::from_id_salt(("dyn_ratio", channel_number)).selected_text(format!("Ratio {}", RATIOS[dyns.ratio.clamp(0, 11) as usize])).show_ui(ui, |ui| { for (index, label) in RATIOS.iter().enumerate() { ui.selectable_value(&mut dyns.ratio, index as i32, *label); } });
            if old != dyns.ratio && connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/ratio"), OscValue::Int(dyns.ratio))); }

            let mut knee = linear_from_raw(dyns.knee, 0.0, 5.0); let old = knee;
            let response = ui.add(egui::Slider::new(&mut knee, 0.0..=5.0).suffix(" dB").text("Knee"));
            let wheel_changed = wheel_adjust_numeric(ui, &response, &mut knee, 0.0, 5.0, 0.25, false);
            if wheel_changed || (knee - old).abs() > 0.001 { dyns.knee = linear_to_raw(knee, 0.0, 5.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/knee"), OscValue::Float(dyns.knee))); } }

            let mut makeup = linear_from_raw(dyns.makeup, 0.0, 24.0); let old = makeup;
            let response = ui.add(egui::Slider::new(&mut makeup, 0.0..=24.0).step_by(0.5).suffix(" dB").text("Make-up"));
            let wheel_changed = wheel_adjust_numeric(ui, &response, &mut makeup, 0.0, 24.0, 0.5, false);
            if wheel_changed || (makeup - old).abs() > 0.001 { dyns.makeup = linear_to_raw(makeup, 0.0, 24.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/mgain"), OscValue::Float(dyns.makeup))); } }

            let mut attack = linear_from_raw(dyns.attack, 0.0, 120.0); let old = attack;
            let response = ui.add(egui::Slider::new(&mut attack, 0.0..=120.0).suffix(" ms").text("Ataque"));
            let wheel_changed = wheel_adjust_numeric(ui, &response, &mut attack, 0.0, 120.0, 1.0, false);
            if wheel_changed || (attack - old).abs() > 0.001 { dyns.attack = linear_to_raw(attack, 0.0, 120.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/attack"), OscValue::Float(dyns.attack))); } }

            let mut hold = logarithmic_from_raw(dyns.hold, 0.02, 2_000.0); let old = hold;
            let response = ui.add(egui::Slider::new(&mut hold, 0.02..=2_000.0).logarithmic(true).suffix(" ms").text("Hold"));
            let wheel_changed = wheel_adjust_numeric(ui, &response, &mut hold, 0.02, 2_000.0, 1.0, true);
            if wheel_changed || (hold - old).abs() > 0.001 { dyns.hold = logarithmic_to_raw(hold, 0.02, 2_000.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/hold"), OscValue::Float(dyns.hold))); } }

            let mut release = logarithmic_from_raw(dyns.release, 5.0, 4_000.0); let old = release;
            let response = ui.add(egui::Slider::new(&mut release, 5.0..=4_000.0).logarithmic(true).suffix(" ms").text("Release"));
            let wheel_changed = wheel_adjust_numeric(ui, &response, &mut release, 5.0, 4_000.0, 1.0, true);
            if wheel_changed || (release - old).abs() > 0.001 { dyns.release = logarithmic_to_raw(release, 5.0, 4_000.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/release"), OscValue::Float(dyns.release))); } }

            let mut mix = linear_from_raw(dyns.mix, 0.0, 100.0); let old = mix;
            let response = ui.add(egui::Slider::new(&mut mix, 0.0..=100.0).suffix(" %").text("Mezcla paralela"));
            let wheel_changed = wheel_adjust_numeric(ui, &response, &mut mix, 0.0, 100.0, 1.0, false);
            if wheel_changed || (mix - old).abs() > 0.001 { dyns.mix = linear_to_raw(mix, 0.0, 100.0); if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/dyn/mix"), OscValue::Float(dyns.mix))); } }
            ui.label("La compresión y el make-up afectan al nivel. Compara con el mismo volumen percibido.");
        });
    }

    pub(super) fn eq_panel(&mut self, parent_ui: &mut egui::Ui) {
        let Some(channel_index) = self.eq_open else { return; };
        let Some(channel) = self.strips.get(channel_index) else {
            self.eq_open = None;
            return;
        };
        let channel_number = channel.number;
        let channel_name = channel.name.clone();
        let channel_color = channel.color;
        let channel_name_path = channel.name_path();
        let channel_color_path = channel.color_path();
        let connected = self.online;
        let commands = self.commands.clone();
        let external_bands: [bool; 4] = std::array::from_fn(|band| {
            ["f", "g", "q"].iter().any(|field| self.external_change_recent(&format!("/ch/{channel_number:02}/eq/{}/{field}", band + 1)))
        });
        let presets = self.eq_presets.clone();
        let channel_presets = self.channel_presets.clone();
        let mut selected_preset = self.selected_eq_preset.min(presets.len().saturating_sub(1));
        let mut selected_band = self.selected_eq_band.min(3);
        let eq = &mut self.channel_eq[channel_index];
        let processing = &mut self.channel_processing[channel_index];

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(parent_ui, |ui| {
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
                    let hpf_response = ui.add_enabled(eq.hpf_on, egui::Slider::new(&mut hpf_hz, 20.0..=400.0).logarithmic(true).suffix(" Hz").text("Corte"));
                    let hpf_wheel_changed = wheel_adjust_numeric(ui, &hpf_response, &mut hpf_hz, 20.0, 400.0, 1.0, true);
                    if hpf_response.changed() || hpf_wheel_changed {
                        eq.hpf = eq_frequency_to_raw(hpf_hz, 20.0, 400.0);
                        if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/preamp/hpf"), OscValue::Float(eq.hpf))); }
                    }
                });

                ui.label(RichText::new("CURVA ESTIMADA · arrastra los puntos para ajustar").size(text_size(13.0)).strong().color(theme().accent_text));
                let hpf_frequency = eq.hpf_on.then(|| eq_frequency_from_raw(eq.hpf, 20.0, 400.0));
                let (graph_edit, selected) = draw_eq_graph(ui, &eq.bands, hpf_frequency, selected_band, eq.eq_on, channel_color, &external_bands);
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
                    Some(EqGraphEdit::BandGainReset { index }) => {
                        if let Some(band) = eq.bands.get_mut(index) {
                            band.gain = eq_gain_to_raw(0.0);
                            selected_band = index;
                            if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/g", index + 1), OscValue::Float(band.gain))); }
                        }
                    }
                    Some(EqGraphEdit::BandQ { index, q }) => {
                        if let Some(band) = eq.bands.get_mut(index) {
                            band.q = eq_q_to_raw(q);
                            selected_band = index;
                            if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/q", index + 1), OscValue::Float(band.q))); }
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
                            let response = columns[0].add(egui::Slider::new(&mut frequency, 20.0..=20_000.0).logarithmic(true).suffix(" Hz").text("Frecuencia"));
                            let wheel_changed = wheel_adjust_numeric(&columns[0], &response, &mut frequency, 20.0, 20_000.0, 1.0, true);
                            if response.changed() || wheel_changed {
                                band.frequency = eq_frequency_to_raw(frequency, 20.0, 20_000.0);
                                if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/f", selected_band + 1), OscValue::Float(band.frequency))); }
                            }
                            let mut gain = eq_gain_from_raw(band.gain);
                            let response = columns[1].add(egui::Slider::new(&mut gain, -15.0..=15.0).step_by(0.25).suffix(" dB").text("Ganancia"));
                            let wheel_changed = wheel_adjust_numeric(&columns[1], &response, &mut gain, -15.0, 15.0, 0.25, false);
                            if response.changed() || wheel_changed {
                                band.gain = eq_gain_to_raw(gain);
                                if connected { let _ = commands.send(Command::Send(format!("/ch/{channel_number:02}/eq/{}/g", selected_band + 1), OscValue::Float(band.gain))); }
                            }
                        });
                        let mut q = eq_q_from_raw(band.q);
                        let response = ui.add(egui::Slider::new(&mut q, 0.3..=10.0).logarithmic(true).suffix(" Q").text("Anchura"));
                        let wheel_changed = wheel_adjust_numeric(ui, &response, &mut q, 0.3, 10.0, 0.1, true);
                        if response.changed() || wheel_changed {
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
                                if let Some(name) = &preset.channel_name {
                                    self.strips[channel_index].name = name.clone();
                                    if connected {
                                        let _ = commands.send(Command::Send(channel_name_path.clone(), OscValue::String(name.clone())));
                                    }
                                }
                                if let Some(color) = preset.channel_color {
                                    self.strips[channel_index].color = color.clamp(0, 15);
                                    if connected {
                                        let _ = commands.send(Command::Send(channel_color_path.clone(), OscValue::Int(color.clamp(0, 15))));
                                    }
                                }
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.new_channel_preset_name).hint_text("Nombre para guardar el canal").desired_width(255.0));
                        ui.checkbox(&mut self.include_channel_identity_in_preset, "Incluir nombre y color");
                        if ui.add_enabled(!self.new_channel_preset_name.trim().is_empty(), egui::Button::new("Guardar canal completo")).clicked() {
                            let name = self.new_channel_preset_name.trim().to_owned();
                            if !name.is_empty() {
                                let (preset_channel_name, preset_channel_color) = if self.include_channel_identity_in_preset {
                                    (Some(channel_name.clone()), Some(channel_color.clamp(0, 15)))
                                } else {
                                    (None, None)
                                };
                                self.channel_presets.push(ChannelPreset {
                                    name,
                                    eq: eq.clone(),
                                    processing: *processing,
                                    channel_name: preset_channel_name,
                                    channel_color: preset_channel_color,
                                });
                                self.selected_channel_preset = self.channel_presets.len() - 1;
                                save_channel_presets(&self.channel_presets);
                                self.new_channel_preset_name.clear();
                            }
                        }
                    });
                    ui.label("Incluye EQ, filtro pasa altos, trim, polaridad, panorama, gate, dinamica y grupos; no incluye fuente, envios ni fader.");
                });
            });

        self.selected_eq_band = selected_band;
        self.selected_eq_preset = selected_preset;
    }
}
