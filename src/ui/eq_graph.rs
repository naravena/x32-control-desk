use crate::*;
use crate::osc::*;
use crate::theme::{text_size, theme, text_on_color, x32_color_rgb, x32_color_text};
use eframe::egui::{self, Align2, Stroke, Vec2};
#[derive(Clone, Copy)]
pub(super) enum EqGraphEdit {
    Band { index: usize, frequency: f32, gain: f32 },
    BandGainReset { index: usize },
    BandQ { index: usize, q: f32 },
    Hpf { frequency: f32 },
}

fn eq_x(frequency: f32, rect: egui::Rect) -> f32 {
    let t = eq_frequency_to_raw(frequency, 20.0, 20_000.0);
    rect.left() + t * rect.width()
}

fn eq_y(gain: f32, rect: egui::Rect) -> f32 {
    rect.center().y - gain.clamp(-18.0, 18.0) / 36.0 * rect.height()
}

fn eq_graph_gain_at(frequency: f32, bands: &[EqBand], hpf: Option<f32>) -> f32 {
    let mut gain = 0.0;
    if let Some(cutoff) = hpf {
        gain += -10.0 * (1.0 + (cutoff / frequency.max(1.0)).powi(2)).log10();
    }
    for band in bands.iter().filter(|band| band.on) {
        let center = eq_frequency_from_raw(band.frequency, 20.0, 20_000.0);
        let band_gain = eq_gain_from_raw(band.gain);
        if band.kind == 0 {
            gain += -10.0 * (1.0 + (center / frequency.max(1.0)).powi(2)).log10();
            continue;
        }
        if band.kind == 5 {
            gain += -10.0 * (1.0 + (frequency / center.max(1.0)).powi(2)).log10();
            continue;
        }
        let octaves = (frequency / center.max(1.0)).log2();
        let width = (0.72 / eq_q_from_raw(band.q).sqrt()).clamp(0.10, 1.25);
        let shape = (-0.5 * (octaves / width).powi(2)).exp();
        let contribution = match band.kind {
            1 => band_gain * (1.0 / (1.0 + (frequency / center.max(1.0)).powf(2.5))),
            4 => band_gain * (1.0 / (1.0 + (center / frequency.max(1.0)).powf(2.5))),
            _ => band_gain * shape,
        };
        gain += contribution;
    }
    gain.clamp(-24.0, 24.0)
}

pub(super) fn draw_eq_graph(
    ui: &mut egui::Ui,
    bands: &[EqBand],
    hpf: Option<f32>,
    selected_band: usize,
    enabled: bool,
    channel_color: i32,
    externally_changed: &[bool],
) -> (Option<EqGraphEdit>, Option<usize>) {
    let width = ui.available_width().max(320.0);
    let (outer, response) = ui.allocate_exact_size(
        Vec2::new(width, 258.0),
        egui::Sense::click_and_drag(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(
        egui::Role::Pane,
        enabled,
        "Gráfico del ecualizador. Selecciona una banda; arrastra para ajustar frecuencia y ganancia.",
    ));
    let painter = ui.painter_at(outer);
    painter.rect_filled(outer, 9.0, theme().eq_background);
    let plot = egui::Rect::from_min_max(
        outer.min + Vec2::new(44.0, 12.0),
        outer.max - Vec2::new(12.0, 28.0),
    );
    let grid = theme().eq_grid;
    let labels = theme().eq_grid;
    let freq_ticks = [20.0, 50.0, 100.0, 200.0, 500.0, 1_000.0, 2_000.0, 5_000.0, 10_000.0, 20_000.0];
    for db in [-18.0_f32, -12.0, -6.0, 0.0, 6.0, 12.0, 18.0] {
        let y = eq_y(db, plot);
        painter.line_segment(
            [egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)],
            Stroke::new(if db == 0.0 { 1.5 } else { 0.8 }, if db == 0.0 { theme().eq_axis } else { grid }),
        );
        painter.text(
            egui::pos2(outer.left() + 5.0, y),
            Align2::LEFT_CENTER,
            format!("{db:+.0}"),
            egui::FontId::proportional(text_size(12.0)),
            labels,
        );
    }
    for frequency in freq_ticks {
        let x = eq_x(frequency, plot);
        painter.line_segment(
            [egui::pos2(x, plot.top()), egui::pos2(x, plot.bottom())],
            Stroke::new(0.8, grid),
        );
        let label = if frequency >= 1_000.0 { format!("{}k", (frequency / 1_000.0) as usize) } else { format!("{}", frequency as usize) };
        painter.text(
            egui::pos2(x, outer.bottom() - 13.0),
            Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(text_size(12.0)),
            labels,
        );
    }
    let active_hpf = hpf.filter(|_| true);
    let curve: Vec<egui::Pos2> = (0..240)
        .map(|step| {
            let t = step as f32 / 239.0;
            let frequency = eq_frequency_from_raw(t, 20.0, 20_000.0);
            egui::pos2(eq_x(frequency, plot), eq_y(if enabled { eq_graph_gain_at(frequency, bands, active_hpf) } else { 0.0 }, plot))
        })
        .collect();
    let curve_color = if channel_color.rem_euclid(8) == 0 { theme().eq_curve } else { x32_color_text(channel_color, theme().eq_background) };
    painter.add(egui::Shape::line(curve, Stroke::new(2.6, curve_color)));

    for (index, band) in bands.iter().enumerate() {
        let frequency = eq_frequency_from_raw(band.frequency, 20.0, 20_000.0);
        let gain = eq_gain_from_raw(band.gain);
        let center = egui::pos2(eq_x(frequency, plot), eq_y(gain, plot));
        let color = if channel_color.rem_euclid(8) == 0 { theme().eq_bands[index % theme().eq_bands.len()] } else { x32_color_text(channel_color, theme().eq_background) };
        painter.circle_filled(center, if index == selected_band { 9.0 } else { 7.0 }, color);
        painter.circle_stroke(center, if index == selected_band { 10.0 } else { 8.0 }, Stroke::new(if index == selected_band { 2.5 } else { 1.5 }, if channel_color.rem_euclid(8) == 0 { theme().outline_bright } else { x32_color_rgb(channel_color) }));
        if externally_changed.get(index).copied().unwrap_or(false) {
            painter.circle_stroke(center, 13.0, Stroke::new(2.0, theme().selection));
        }
        painter.text(center, Align2::CENTER_CENTER, (index + 1).to_string(), egui::FontId::proportional(text_size(12.0)), text_on_color(color));
    }
    if let Some(cutoff) = hpf {
        let center = egui::pos2(eq_x(cutoff, plot), eq_y(0.0, plot));
        painter.circle_filled(center, 7.0, theme().eq_node);
        painter.circle_stroke(center, 8.0, Stroke::new(2.0, theme().text_main));
        painter.text(center, Align2::CENTER_CENTER, "H", egui::FontId::proportional(text_size(12.0)), theme().eq_node_text);
    }

    let mut edit = None;
    let mut selected = None;
    if let Some(pointer) = response.interact_pointer_pos() {
        let nearest_band = bands.iter().enumerate()
            .map(|(index, band)| {
                let center = egui::pos2(
                    eq_x(eq_frequency_from_raw(band.frequency, 20.0, 20_000.0), plot),
                    eq_y(eq_gain_from_raw(band.gain), plot),
                );
                (index, center.distance(pointer))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let hpf_node = hpf.map(|cutoff| (egui::pos2(eq_x(cutoff, plot), eq_y(0.0, plot)), 0.0_f32));
        let nearest_hpf = hpf_node.map(|(center, _)| center.distance(pointer));
        if response.double_clicked() {
            if let Some((index, distance)) = nearest_band.filter(|(_, distance)| *distance <= 22.0) {
                let _ = distance;
                selected = Some(index);
                edit = Some(EqGraphEdit::BandGainReset { index });
            }
        } else if response.clicked() || response.dragged() {
            if let Some((index, _distance)) = nearest_band.filter(|(_, distance)| *distance <= 22.0) {
                selected = Some(index);
                if response.dragged() {
                    let t = ((pointer.x - plot.left()) / plot.width()).clamp(0.0, 1.0);
                    let frequency = eq_frequency_from_raw(t, 20.0, 20_000.0);
                    let gain = (((plot.center().y - pointer.y) / plot.height()) * 36.0).clamp(-15.0, 15.0);
                    edit = Some(EqGraphEdit::Band { index, frequency, gain });
                }
            } else if hpf_node.is_some() && nearest_hpf.is_some_and(|distance| distance <= 22.0) {
                if response.dragged() {
                    let t = ((pointer.x - plot.left()) / plot.width()).clamp(0.0, 1.0);
                    edit = Some(EqGraphEdit::Hpf { frequency: eq_frequency_from_raw(t, 20.0, 20_000.0).clamp(20.0, 400.0) });
                }
            }
        }
        let (scroll_y, modifiers) = ui.input(|input| (input.raw.events.iter().filter_map(|event| {
            if let egui::Event::MouseWheel { delta, .. } = event { Some(delta.y) } else { None }
        }).sum::<f32>(), input.modifiers));
        let mut value_hint = None;
        if scroll_y.abs() > f32::EPSILON {
            if let Some((index, _distance)) = nearest_band.filter(|(_, distance)| *distance <= 22.0) {
                let band = &bands[index];
                let factor = if modifiers.ctrl { 1.5 } else if modifiers.shift { 1.02 } else { 1.1 };
                let q = (eq_q_from_raw(band.q) * if scroll_y > 0.0 { 1.0 / factor } else { factor }).clamp(0.3, 10.0);
                edit = Some(EqGraphEdit::BandQ { index, q });
                selected = Some(index);
                value_hint = Some(format!("Q {q:.2}"));
            }
        }
        if response.dragged() {
            let frequency = eq_frequency_from_raw(((pointer.x - plot.left()) / plot.width()).clamp(0.0, 1.0), 20.0, 20_000.0);
            let gain = ((plot.center().y - pointer.y) / plot.height() * 36.0).clamp(-15.0, 15.0);
            value_hint = Some(format!("{frequency:.0} Hz · {gain:+.1} dB"));
        }
        if let Some(label) = value_hint {
            let galley = painter.layout_no_wrap(label, egui::FontId::proportional(text_size(13.0)), theme().text_main);
            let label_pos = pointer + Vec2::new(14.0, -18.0);
            let rect = egui::Rect::from_min_size(label_pos - Vec2::new(5.0, 3.0), galley.size() + Vec2::splat(10.0));
            painter.rect_filled(rect, 5.0, theme().surface_alt);
            painter.rect_stroke(rect, 5.0, Stroke::new(1.0, theme().outline_bright), egui::StrokeKind::Inside);
            painter.galley(rect.min + Vec2::splat(5.0), galley, theme().text_main);
        }
        response.on_hover_text("Arrastra los puntos: horizontal = frecuencia; vertical = ganancia. Rueda = Q; doble clic = ganancia 0 dB. Los controles numéricos permiten ajuste preciso.");
    }
    (edit, selected)
}



