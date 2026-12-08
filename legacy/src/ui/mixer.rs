use super::*;

fn x32_color_label(color: i32) -> &'static str {
    [
        "Sin color", "Rojo", "Verde", "Amarillo", "Azul", "Magenta", "Cian", "Blanco",
        "Sin color inv.", "Rojo inv.", "Verde inv.", "Amarillo inv.", "Azul inv.",
        "Magenta inv.", "Cian inv.", "Blanco inv.",
    ][color.clamp(0, 15) as usize]
}

impl X32App {
    pub(super) fn channel_strip(&mut self, ui: &mut egui::Ui, index: usize, send_mode: bool, available_height: f32) {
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
        let target_strips = if send_mode { &self.send_strips } else { &self.strips };
        let Some(target_channel) = target_strips.get(index) else { return; };
        let fader_external = self.external_change_recent(&target_channel.fader_path());
        let mute_external = self.external_change_recent(&target_channel.on_path());
        let solo_external = target_channel.solo_path().as_deref().is_some_and(|path| self.external_change_recent(path));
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
        let gate_gr_db = channel.gate_gr_db;
        let comp_gr_db = channel.comp_gr_db;
        let gr_seen = channel.gr_seen;
        let connected = self.online;
        let compact = strip_width < 68.0;
        let button_height = settings.button_height.clamp(40.0, 72.0);
        let max_height = (available_height - button_height * 2.0 - 150.0).max(24.0);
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
        let color_path = channel.color_path();
        let on_path = channel.on_path();
        let solo_path = channel.solo_path();
        let channel_kind = channel.kind;
        let channel_number = channel.number;
        let show_eq_button =
            matches!(channel_kind, StripKind::Input | StripKind::Bus) && !send_mode;
        let mut open_eq = false;
        let mut open_bus_eq = false;
        let mut request_rename = false;
        let mut select_channel = false;
        let selection_progress = ui.ctx().animate_bool(ui.make_persistent_id(("strip_selected", index)), self.selected_strip == index && !send_mode);
        let mut card = glass_frame(14, x32_color_tint(channel_color));
        if selection_progress > 0.0 {
            let selection_color = if channel_color.rem_euclid(8) == 0 { theme().selection } else { x32_color_text(channel_color, theme().surface) };
            card = card.stroke(Stroke::new(1.0 + selection_progress, blend_color(theme().outline, selection_color, selection_progress)));
        }
        let command_sender = self.commands.clone();
        card.show(ui, |ui| {
            ui.set_min_width(strip_width);
            ui.set_max_width(strip_width);
            ui.set_min_height(meter_height + button_height * 2.0 + 100.0);
            let stripe = egui::Rect::from_min_size(ui.cursor().left_top(), Vec2::new((strip_width - 24.0).max(1.0), 6.0));
            ui.painter().rect_filled(stripe, 3.0, x32_color_rgb(channel_color));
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
                        theme().neutral
                    };
                    if channel.clip {
                        let flashing = !self.settings.reduce_animations && ((ui.ctx().input(|input| input.time) * 2.0) as i64 % 2 == 0);
                        if flashing { ui.ctx().request_repaint_after(Duration::from_millis(500)); }
                        if ui.add(egui::Button::new(RichText::new("CLIP").size(text_size(12.0)).strong().color(if flashing { theme().on_accent } else { theme().danger })).fill(if flashing { theme().danger } else { theme().surface_alt })).on_hover_text("Se detectó saturación. Pulsa para reconocer y borrar el indicador.").clicked() { channel.clip = false; }
                    }
                    ui.add_space(if compact { 0.0 } else { 16.0 });
                    ui.painter().circle_filled(
                        ui.cursor().left_top() + Vec2::new(0.0, 6.0),
                        3.2,
                        led,
                    );
                });
                ui.add_space(8.0);
                let channel_title = if compact {
                    let chars: Vec<char> = name.chars().collect();
                    if chars.len() > 6 { format!("{}…", chars.iter().take(5).collect::<String>()) } else { name.clone() }
                } else { name.clone() };
                let title_response = ui.add_sized(
                    [strip_width - 20.0, 38.0],
                    egui::Button::new(RichText::new(channel_title)
                        .size(text_size(if compact { 12.0 } else { 14.0 }))
                        .strong().color(x32_color_text(channel_color, x32_color_tint(channel_color))))
                        .fill(x32_color_tint(channel_color))
                        .stroke(Stroke::new(1.0, x32_color_rgb(channel_color)))
                        .corner_radius(8),
                ).on_hover_text(format!("{} · doble clic para editar el nombre", name));
                if title_response.clicked() && !send_mode { select_channel = true; }
                if title_response.double_clicked() && !send_mode { request_rename = true; }
                if !send_mode {
                    ui.add_space(4.0);
                    let mut selected_color = channel.color.clamp(0, 15);
                    egui::ComboBox::from_id_salt(("channel_color", channel_kind as u8, channel_number))
                        .width((strip_width - 20.0).max(64.0))
                        .selected_text(format!("Color: {}", x32_color_label(selected_color)))
                        .show_ui(ui, |ui| {
                            for color in 0..=15 {
                                ui.selectable_value(&mut selected_color, color, x32_color_label(color));
                            }
                        });
                    if selected_color != channel.color {
                        channel.color = selected_color;
                        if connected {
                            let _ = command_sender.send(Command::Send(color_path.clone(), OscValue::Int(selected_color)));
                        }
                    }
                }
                if show_eq_button {
                    ui.add_space(6.0);
                    let eq_response = ui.add(
                            egui::Button::new(RichText::new("EQ").strong().color(theme().accent_text))
                                .corner_radius(7)
                                .min_size(Vec2::new(strip_width - 20.0, 38.0)),
                        );
                    eq_response.widget_info(|| egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        connected,
                        format!("Abrir ecualizador del canal {} {}", channel_number, name),
                    ));
                    if eq_response.on_hover_text("Abrir EQ de este canal").clicked() {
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
                    let meter_width = 10.0;
                    let show_gr = matches!(channel_kind, StripKind::Input | StripKind::Bus | StripKind::Matrix | StripKind::MainStereo | StripKind::MainMono);
                    let meter_slot_width = if show_gr { if compact { 58.0 } else { 66.0 } } else if compact { 34.0 } else { 42.0 };
                    let (meter_slot_rect, meter_response) = ui.allocate_exact_size(
                        Vec2::new(meter_slot_width, meter_height),
                        egui::Sense::hover(),
                    );
                    let meter_rect = egui::Rect::from_min_size(meter_slot_rect.min, Vec2::new(meter_width, meter_height));
                    let painter = ui.painter();
                    painter.rect_filled(meter_rect, 2.0, theme().meter_track);
                    for db_mark in [-60.0_f32, -40.0, -20.0, -10.0, -6.0, 0.0] {
                        let y = meter_rect.bottom() - meter_height * ((db_mark + 60.0) / 60.0);
                        painter.line_segment([egui::pos2(meter_rect.left(), y), egui::pos2(meter_rect.right(), y)], Stroke::new(1.0, theme().outline));
                        painter.text(egui::pos2(meter_rect.right() + if show_gr { 27.0 } else { 3.0 }, y), egui::Align2::LEFT_CENTER, format!("{db_mark:.0}"), egui::FontId::proportional(text_size(12.0)), theme().text_secondary);
                    }
                    let fraction = meter_fraction(channel.meter);
                    if fraction > 0.0 {
                        let fill_height = meter_rect.height() * fraction;
                        let fill_rect = egui::Rect::from_min_max(
                            egui::pos2(meter_rect.left(), meter_rect.bottom() - fill_height),
                            meter_rect.right_bottom(),
                        );
                        let db = meter_db(channel.meter).unwrap_or(-60.0);
                        let color = if db >= 0.0 { theme().danger } else if db >= -6.0 { theme().meter_caution } else { theme().success };
                        painter.rect_filled(fill_rect, 2.0, color);
                    }
                    let peak_y = meter_rect.bottom() - meter_height * meter_fraction(channel.meter_peak);
                    painter.line_segment([egui::pos2(meter_rect.left(), peak_y), egui::pos2(meter_rect.right(), peak_y)], Stroke::new(2.0, theme().warning));
                    if show_gr {
                        let gate_rect = egui::Rect::from_min_max(
                            egui::pos2(meter_rect.right() + 4.0, meter_rect.top()),
                            egui::pos2(meter_rect.right() + 9.0, meter_rect.bottom()),
                        );
                        let comp_rect = egui::Rect::from_min_max(
                            egui::pos2(meter_rect.right() + 13.0, meter_rect.top()),
                            egui::pos2(meter_rect.right() + 18.0, meter_rect.bottom()),
                        );
                        painter.text(egui::pos2(gate_rect.center().x, gate_rect.top() + 2.0), egui::Align2::CENTER_TOP, "G", egui::FontId::proportional(text_size(12.0)), theme().text_secondary);
                        painter.text(egui::pos2(comp_rect.center().x, comp_rect.top() + 2.0), egui::Align2::CENTER_TOP, "C", egui::FontId::proportional(text_size(12.0)), theme().text_secondary);
                        let gate_track = egui::Rect::from_min_max(egui::pos2(gate_rect.left(), gate_rect.top() + 16.0), gate_rect.right_bottom());
                        let comp_track = egui::Rect::from_min_max(egui::pos2(comp_rect.left(), comp_rect.top() + 16.0), comp_rect.right_bottom());
                        painter.rect_filled(gate_track, 2.0, theme().meter_track);
                        painter.rect_filled(comp_track, 2.0, theme().meter_track);
                        if gr_seen {
                            let gate_height = gate_track.height() * (gate_gr_db / 18.0).clamp(0.0, 1.0);
                            let comp_height = comp_track.height() * (comp_gr_db / 18.0).clamp(0.0, 1.0);
                            painter.rect_filled(egui::Rect::from_min_max(gate_track.min, egui::pos2(gate_track.right(), gate_track.top() + gate_height)), 2.0, theme().warning);
                            painter.rect_filled(egui::Rect::from_min_max(comp_track.min, egui::pos2(comp_track.right(), comp_track.top() + comp_height)), 2.0, theme().meter_caution);
                        }
                        let gr_text = if gr_seen { format!("Gate: -{gate_gr_db:.1} dB · Comp: -{comp_gr_db:.1} dB") } else { "Reducción de ganancia: esperando datos".into() };
                        meter_response.on_hover_text(gr_text);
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
                    fader_response.widget_info(|| egui::WidgetInfo::slider(
                        connected,
                        f64::from(channel.fader),
                        format!("Fader canal {} {}", channel_number, name),
                    ));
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
                    if fader_response.hovered() {
                        let (wheel_y, modifiers) = ui.input(|input| {
                            let wheel_y = input.raw.events.iter().filter_map(|event| {
                                if let egui::Event::MouseWheel { delta, .. } = event { Some(delta.y) } else { None }
                            }).sum::<f32>();
                            (wheel_y, input.modifiers)
                        });
                        if wheel_y.abs() > f32::EPSILON {
                            let step = if modifiers.ctrl { 0.05 } else if modifiers.shift { 0.002 } else { 0.01 };
                            channel.fader = (channel.fader - wheel_y.signum() * step).clamp(0.0, 1.0);
                            fader_finished = true;
                        }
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
                        Stroke::new(1.0, theme().neutral),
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
                    painter.circle_filled(knob_center, half_knob, theme().on_accent);
                    painter.circle_stroke(
                        knob_center,
                        half_knob,
                        Stroke::new(
                            if fader_response.hovered() { 2.5 } else { 2.0 },
                            if fader_response.hovered() { theme().accent } else { theme().text_main },
                        ),
                    );
                    if fader_external {
                        painter.circle_stroke(knob_center, half_knob + 4.0, Stroke::new(2.0, theme().selection));
                    }
                    if fader_response.dragged() {
                        if let Some(pointer) = ui.input(|input| input.pointer.interact_pos()) {
                            let value = fader_db(channel.fader).map(|db| format!("{db:+.1} dB"))
                                .unwrap_or_else(|| "−∞ dB".into());
                            let label_pos = pointer + Vec2::new(18.0, -16.0);
                            let galley = painter.layout_no_wrap(value, egui::FontId::proportional(text_size(13.0)), theme().text_main);
                            let rect = egui::Rect::from_min_size(label_pos - Vec2::new(5.0, 3.0), galley.size() + Vec2::splat(10.0));
                            painter.rect_filled(rect, 5.0, theme().surface_alt);
                            painter.rect_stroke(rect, 5.0, Stroke::new(1.0, theme().outline_bright), egui::StrokeKind::Inside);
                            painter.galley(rect.min + Vec2::splat(5.0), galley, theme().text_main);
                        }
                    }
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
                    theme().success
                } else if !send_mode && !channel.on {
                    theme().danger
                } else {
                    theme().neutral
                };
                let mute_progress = ui.ctx().animate_bool(ui.make_persistent_id(("mute_state", channel_kind as u8, channel_number)), if send_mode { channel.on } else { !channel.on });
                let mute_fill = if send_mode || !channel.on { blend_color(theme().neutral, mute_fill, mute_progress) } else { mute_fill };
                let mute_text_color = if (send_mode && channel.on) || (!send_mode && !channel.on) {
                    theme().on_accent
                } else {
                    theme().text_main
                };
                let mute_response = ui
                    .add_enabled(
                        connected,
                        egui::Button::new(
                            RichText::new(mute_text)
                            .size(text_size(14.0))
                            .strong()
                            .color(mute_text_color),
                        )
                        .fill(mute_fill)
                        .stroke(Stroke::new(if mute_external || (send_mode && channel.on) || (!send_mode && !channel.on) { 2.0 } else { 1.0 }, if mute_external { theme().selection } else if (send_mode && channel.on) || (!send_mode && !channel.on) { theme().on_accent } else { theme().outline }))
                        .corner_radius(7)
                        .min_size(Vec2::new(strip_width - 20.0, button_height)),
                    )
                    .on_hover_text(if send_mode {
                        format!("Activar o desactivar el envío al bus {send_bus:02}")
                    } else {
                        "Silenciar o activar este canal".into()
                    });
                mute_response.widget_info(|| egui::WidgetInfo::labeled(
                    egui::Role::Button,
                    connected,
                    if send_mode { format!("Envío canal {} al bus {send_bus:02}", channel_number) }
                    else { format!("Silenciar canal {} {}", channel_number, name) },
                ));
                if mute_response.clicked() {
                    channel.on = !channel.on;
                    let _ = command_sender.send(Command::Send(
                        on_path.clone(),
                        OscValue::Int(if channel.on { 1 } else { 0 }),
                    ));
                }
                let solo_progress = ui.ctx().animate_bool(ui.make_persistent_id(("solo_state", channel_kind as u8, channel_number)), channel.solo);
                let solo_fill = blend_color(theme().neutral, theme().warning, solo_progress);
                if let Some(solo_path) = solo_path {
                    let solo_response = ui
                        .add_enabled(
                            connected,
                            egui::Button::new(
                                RichText::new(if compact { "S" } else { "SOLO" })
                                    .size(text_size(14.0))
                                    .strong()
                                    .color(theme().text_main),
                            )
                            .fill(solo_fill)
                            .stroke(Stroke::new(if solo_external || channel.solo { 2.0 } else { 1.0 }, if solo_external { theme().selection } else if channel.solo { theme().on_accent } else { theme().outline }))
                            .corner_radius(7)
                            .min_size(Vec2::new(strip_width - 20.0, button_height)),
                        )
                        .on_hover_text("Activar o quitar solo en este canal");
                    solo_response.widget_info(|| egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        connected,
                        format!("Solo canal {} {}", channel_number, name),
                    ));
                    if solo_response.clicked() {
                        channel.solo = !channel.solo;
                        let _ = command_sender.send(Command::Send(
                            solo_path,
                            OscValue::Int(if channel.solo { 1 } else { 0 }),
                        ));
                    }
                }
            });
        });
        if select_channel { self.selected_strip = index; }
        if request_rename {
            self.rename_target = Some(index);
            self.rename_draft = name;
        }
        if open_eq {
            self.selected_processing_channel = index.min(CHANNELS - 1);
            self.selected_strip = index;
            self.eq_open = Some(index);
            self.preamp_open = None;
            self.gate_open = None;
            self.dynamics_open = None;
            self.processing_panel_open = true;
            let _ = command_sender.send(Command::RequestEq(channel_number));
            let _ = command_sender.send(Command::RequestChannelProcessing(channel_number));
        }
        if open_bus_eq {
            self.bus_eq_open = Some(channel_number - 1);
            let _ = command_sender.send(Command::RequestBusEq(channel_number));
        }
    }
}








