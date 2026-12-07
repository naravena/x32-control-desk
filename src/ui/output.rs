use super::*;

impl X32App {
    pub(super) fn output_routes_ui(&mut self, ui: &mut egui::Ui) {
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
}
