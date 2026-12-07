use super::*;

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
}

