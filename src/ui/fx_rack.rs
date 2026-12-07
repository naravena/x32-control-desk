use super::*;

impl X32App {
    pub(super) fn fx_rack_ui(&mut self, ui: &mut egui::Ui) {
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
                                let response = columns[index % 2].add(egui::Slider::new(&mut value, spec.minimum..=spec.maximum).logarithmic(spec.logarithmic).suffix(suffix).text(spec.label));
                                let wheel_changed = wheel_adjust_numeric(&columns[index % 2], &response, &mut value, spec.minimum, spec.maximum, ((spec.maximum - spec.minimum) / 100.0).max(0.001), spec.logarithmic);
                                if response.changed() || wheel_changed {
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
                                let response = columns[index % 2].add(egui::Slider::new(&mut value, spec.minimum..=spec.maximum).logarithmic(spec.logarithmic).suffix(suffix).text(spec.label));
                                let wheel_changed = wheel_adjust_numeric(&columns[index % 2], &response, &mut value, spec.minimum, spec.maximum, ((spec.maximum - spec.minimum) / 100.0).max(0.001), spec.logarithmic);
                                if response.changed() || wheel_changed {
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
                                let response = columns[index % 2].add(egui::Slider::new(&mut value, spec.minimum..=spec.maximum).logarithmic(spec.logarithmic).suffix(suffix).text(spec.label));
                                let wheel_changed = wheel_adjust_numeric(&columns[index % 2], &response, &mut value, spec.minimum, spec.maximum, ((spec.maximum - spec.minimum) / 100.0).max(0.001), spec.logarithmic);
                                if response.changed() || wheel_changed {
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
}
