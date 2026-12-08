use crate::*;
use crate::osc::{eq_frequency_to_raw, eq_gain_to_raw, eq_q_to_raw};
use std::path::PathBuf;
pub(super) fn make_eq_preset(
    name: &str,
    hpf: Option<f32>,
    bands: [(bool, i32, f32, f32, f32); 4],
) -> EqPreset {
    let mut state = ChannelEq::new();
    state.eq_on = true;
    state.hpf_on = hpf.is_some();
    state.hpf = eq_frequency_to_raw(hpf.unwrap_or(80.0), 20.0, 400.0);
    for (band, (on, kind, frequency, gain, q)) in state.bands.iter_mut().zip(bands) {
        band.on = on;
        band.kind = kind;
        band.frequency = eq_frequency_to_raw(frequency, 20.0, 20_000.0);
        band.gain = eq_gain_to_raw(gain);
        band.q = eq_q_to_raw(q);
    }
    EqPreset {
        name: name.into(),
        built_in: true,
        state,
    }
}

pub(super) fn built_in_eq_presets() -> Vec<EqPreset> {
    let neutral = (true, 2, 1_000.0, 0.0, 1.0);
    vec![
        make_eq_preset(
            "Plano",
            None,
            [
                (true, 2, 100.0, 0.0, 1.0),
                (true, 2, 500.0, 0.0, 1.0),
                (true, 2, 3_000.0, 0.0, 1.0),
                (true, 2, 10_000.0, 0.0, 1.0),
            ],
        ),
        make_eq_preset(
            "Voz - punto de partida",
            Some(100.0),
            [
                (true, 2, 120.0, 0.0, 1.0),
                (true, 2, 280.0, -1.5, 1.0),
                (true, 2, 3_500.0, 1.5, 0.9),
                (true, 4, 10_000.0, 0.5, 0.7),
            ],
        ),
        make_eq_preset(
            "Coros - punto de partida",
            Some(120.0),
            [
                (true, 2, 150.0, 0.0, 1.0),
                (true, 2, 320.0, -1.0, 1.0),
                (true, 2, 4_000.0, 1.0, 0.9),
                (true, 4, 10_000.0, 0.5, 0.7),
            ],
        ),
        make_eq_preset(
            "Bombo - punto de partida",
            None,
            [
                (true, 1, 75.0, 1.0, 0.8),
                (true, 2, 280.0, -1.5, 1.1),
                (true, 2, 3_500.0, 1.0, 1.0),
                (true, 2, 9_000.0, 0.0, 1.0),
            ],
        ),
        make_eq_preset(
            "Caja - punto de partida",
            Some(90.0),
            [
                (true, 2, 180.0, 1.0, 0.9),
                (true, 2, 500.0, -1.5, 1.0),
                (true, 2, 3_000.0, 1.5, 0.9),
                (true, 4, 8_000.0, 0.5, 0.7),
            ],
        ),
        make_eq_preset(
            "Bajo - punto de partida",
            Some(35.0),
            [
                (true, 1, 80.0, 0.5, 0.8),
                (true, 2, 250.0, -1.0, 1.0),
                (true, 2, 800.0, 0.5, 1.0),
                (true, 2, 2_500.0, 0.5, 1.0),
            ],
        ),
        make_eq_preset(
            "Guitarra electrica - punto de partida",
            Some(90.0),
            [
                (true, 2, 120.0, 0.0, 1.0),
                (true, 2, 300.0, -1.0, 1.0),
                (true, 2, 2_500.0, 1.0, 0.9),
                (true, 2, 8_000.0, 0.0, 1.0),
            ],
        ),
        make_eq_preset(
            "Guitarra acustica - punto de partida",
            Some(90.0),
            [
                (true, 2, 150.0, 0.0, 1.0),
                (true, 2, 300.0, -1.0, 1.0),
                (true, 2, 3_000.0, 1.0, 0.9),
                (true, 4, 9_000.0, 0.5, 0.8),
            ],
        ),
        make_eq_preset(
            "Piano - punto de partida",
            Some(50.0),
            [
                (true, 2, 120.0, 0.0, 1.0),
                (true, 2, 300.0, -1.0, 1.0),
                (true, 2, 2_500.0, 0.5, 1.0),
                (true, 4, 8_000.0, 0.5, 0.8),
            ],
        ),
        make_eq_preset("Personalizado neutro", None, [neutral; 4]),
    ]
}

pub(super) fn eq_presets_path() -> Option<PathBuf> {
    settings_path().map(|path| path.with_file_name("eq-presets.tsv"))
}

pub(super) fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    }
}

pub(super) fn load_eq_presets() -> Vec<EqPreset> {
    let mut presets = built_in_eq_presets();
    let Some(path) = eq_presets_path() else {
        return presets;
    };
    let Ok(contents) = std::fs::read_to_string(path) else {
        return presets;
    };
    for line in contents.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 24 || fields[0].trim().is_empty() {
            continue;
        }
        let Some(eq_on) = parse_bool(fields[1]) else {
            continue;
        };
        let Some(hpf_on) = parse_bool(fields[2]) else {
            continue;
        };
        let Ok(hpf) = fields[3].parse::<f32>() else {
            continue;
        };
        let mut state = ChannelEq::new();
        state.eq_on = eq_on;
        state.hpf_on = hpf_on;
        state.hpf = hpf.clamp(0.0, 1.0);
        let mut valid = true;
        for (index, band) in state.bands.iter_mut().enumerate() {
            let offset = 4 + index * 5;
            let Some(on) = parse_bool(fields[offset]) else {
                valid = false;
                break;
            };
            let (Ok(kind), Ok(frequency), Ok(gain), Ok(q)) = (
                fields[offset + 1].parse::<i32>(),
                fields[offset + 2].parse::<f32>(),
                fields[offset + 3].parse::<f32>(),
                fields[offset + 4].parse::<f32>(),
            ) else {
                valid = false;
                break;
            };
            band.on = on;
            band.kind = kind.clamp(0, 5);
            band.frequency = frequency.clamp(0.0, 1.0);
            band.gain = gain.clamp(0.0, 1.0);
            band.q = q.clamp(0.0, 1.0);
        }
        if valid {
            presets.push(EqPreset {
                name: fields[0].to_owned(),
                built_in: false,
                state,
            });
        }
    }
    presets
}

pub(super) fn save_custom_eq_presets(presets: &[EqPreset]) {
    let Some(path) = eq_presets_path() else {
        return;
    };
    let Some(parent) = path.parent() else { return };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let mut contents = String::new();
    for preset in presets.iter().filter(|preset| !preset.built_in) {
        let clean_name = preset
            .name
            .replace(['\t', '\r', '\n'], " ")
            .trim()
            .to_owned();
        if clean_name.is_empty() {
            continue;
        }
        contents.push_str(&format!(
            "{}\t{}\t{}\t{:.6}",
            clean_name,
            u8::from(preset.state.eq_on),
            u8::from(preset.state.hpf_on),
            preset.state.hpf
        ));
        for band in preset.state.bands {
            contents.push_str(&format!(
                "\t{}\t{}\t{:.6}\t{:.6}\t{:.6}",
                u8::from(band.on),
                band.kind,
                band.frequency,
                band.gain,
                band.q
            ));
        }
        contents.push('\n');
    }
    let _ = std::fs::write(path, contents);
}

pub(super) fn channel_presets_path() -> Option<PathBuf> {
    settings_path().map(|path| path.with_file_name("channel-presets.tsv"))
}

pub(super) fn load_channel_presets() -> Vec<ChannelPreset> {
    let Some(path) = channel_presets_path() else {
        return Vec::new();
    };
    let Ok(contents) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut presets = Vec::new();
    for line in contents.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        if !matches!(fields.len(), 49 | 51) || fields[0].trim().is_empty() {
            continue;
        }
        let mut eq = ChannelEq::new();
        let Some(eq_on) = parse_bool(fields[1]) else {
            continue;
        };
        let Some(hpf_on) = parse_bool(fields[2]) else {
            continue;
        };
        let (Ok(hpf), Ok(trim), Some(invert), Ok(pan), Ok(dca_mask), Ok(mute_mask)) = (
            fields[3].parse::<f32>(),
            fields[24].parse::<f32>(),
            parse_bool(fields[25]),
            fields[26].parse::<f32>(),
            fields[27].parse::<i32>(),
            fields[28].parse::<i32>(),
        ) else {
            continue;
        };
        eq.eq_on = eq_on;
        eq.hpf_on = hpf_on;
        eq.hpf = hpf.clamp(0.0, 1.0);
        let mut valid = true;
        for (index, band) in eq.bands.iter_mut().enumerate() {
            let offset = 4 + index * 5;
            let Some(on) = parse_bool(fields[offset]) else {
                valid = false;
                break;
            };
            let (Ok(kind), Ok(frequency), Ok(gain), Ok(q)) = (
                fields[offset + 1].parse::<i32>(),
                fields[offset + 2].parse::<f32>(),
                fields[offset + 3].parse::<f32>(),
                fields[offset + 4].parse::<f32>(),
            ) else {
                valid = false;
                break;
            };
            band.on = on;
            band.kind = kind.clamp(0, 5);
            band.frequency = frequency.clamp(0.0, 1.0);
            band.gain = gain.clamp(0.0, 1.0);
            band.q = q.clamp(0.0, 1.0);
        }
        if !valid {
            continue;
        }

        let (
            Some(gate_on),
            Ok(gate_mode),
            Ok(gate_thr),
            Ok(gate_range),
            Ok(gate_attack),
            Ok(gate_hold),
            Ok(gate_release),
        ) = (
            parse_bool(fields[29]),
            fields[30].parse::<i32>(),
            fields[31].parse::<f32>(),
            fields[32].parse::<f32>(),
            fields[33].parse::<f32>(),
            fields[34].parse::<f32>(),
            fields[35].parse::<f32>(),
        )
        else {
            continue;
        };
        let (
            Some(dyn_on),
            Ok(dyn_mode),
            Ok(detector),
            Ok(envelope),
            Ok(dyn_thr),
            Ok(ratio),
            Ok(knee),
            Ok(makeup),
            Ok(dyn_attack),
            Ok(dyn_hold),
            Ok(dyn_release),
            Ok(mix),
            Some(auto),
        ) = (
            parse_bool(fields[36]),
            fields[37].parse::<i32>(),
            fields[38].parse::<i32>(),
            fields[39].parse::<i32>(),
            fields[40].parse::<f32>(),
            fields[41].parse::<i32>(),
            fields[42].parse::<f32>(),
            fields[43].parse::<f32>(),
            fields[44].parse::<f32>(),
            fields[45].parse::<f32>(),
            fields[46].parse::<f32>(),
            fields[47].parse::<f32>(),
            parse_bool(fields[48]),
        )
        else {
            continue;
        };
        let processing = ChannelProcessing {
            seen: false,
            trim: trim.clamp(0.0, 1.0),
            invert,
            pan: pan.clamp(0.0, 1.0),
            dca_mask: dca_mask & 0xff,
            mute_mask: mute_mask & 0x3f,
            gate: GateState {
                on: gate_on,
                mode: gate_mode.clamp(0, 4),
                threshold: gate_thr.clamp(0.0, 1.0),
                range: gate_range.clamp(0.0, 1.0),
                attack: gate_attack.clamp(0.0, 1.0),
                hold: gate_hold.clamp(0.0, 1.0),
                release: gate_release.clamp(0.0, 1.0),
            },
            dynamics: DynamicsState {
                on: dyn_on,
                mode: dyn_mode.clamp(0, 1),
                detector: detector.clamp(0, 1),
                envelope: envelope.clamp(0, 1),
                threshold: dyn_thr.clamp(0.0, 1.0),
                ratio: ratio.clamp(0, 11),
                knee: knee.clamp(0.0, 1.0),
                makeup: makeup.clamp(0.0, 1.0),
                attack: dyn_attack.clamp(0.0, 1.0),
                hold: dyn_hold.clamp(0.0, 1.0),
                release: dyn_release.clamp(0.0, 1.0),
                mix: mix.clamp(0.0, 1.0),
                auto,
            },
        };
        presets.push(ChannelPreset {
            name: fields[0].to_owned(),
            eq,
            processing,
            channel_name: (fields.len() == 51).then(|| fields[49].to_string()),
            channel_color: fields.get(50).and_then(|color| color.parse::<i32>().ok()).filter(|color| (0..=15).contains(color)),
        });
    }
    presets
}

pub(super) fn save_channel_presets(presets: &[ChannelPreset]) {
    let Some(path) = channel_presets_path() else {
        return;
    };
    let Some(parent) = path.parent() else { return };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let mut contents = String::new();
    for preset in presets {
        let name = preset
            .name
            .replace(['\t', '\r', '\n'], " ")
            .trim()
            .to_owned();
        if name.is_empty() {
            continue;
        }
        let eq = &preset.eq;
        let p = &preset.processing;
        contents.push_str(&format!(
            "{}\t{}\t{}\t{:.6}",
            name,
            u8::from(eq.eq_on),
            u8::from(eq.hpf_on),
            eq.hpf
        ));
        for band in eq.bands {
            contents.push_str(&format!(
                "\t{}\t{}\t{:.6}\t{:.6}\t{:.6}",
                u8::from(band.on),
                band.kind,
                band.frequency,
                band.gain,
                band.q
            ));
        }
        contents.push_str(&format!(
            "\t{:.6}\t{}\t{:.6}\t{}\t{}",
            p.trim,
            u8::from(p.invert),
            p.pan,
            p.dca_mask,
            p.mute_mask
        ));
        contents.push_str(&format!(
            "\t{}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}",
            u8::from(p.gate.on),
            p.gate.mode,
            p.gate.threshold,
            p.gate.range,
            p.gate.attack,
            p.gate.hold,
            p.gate.release
        ));
        contents.push_str(&format!(
            "\t{}\t{}\t{}\t{}\t{:.6}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{}",
            u8::from(p.dynamics.on),
            p.dynamics.mode,
            p.dynamics.detector,
            p.dynamics.envelope,
            p.dynamics.threshold,
            p.dynamics.ratio,
            p.dynamics.knee,
            p.dynamics.makeup,
            p.dynamics.attack,
            p.dynamics.hold,
            p.dynamics.release,
            p.dynamics.mix,
            u8::from(p.dynamics.auto)
        ));
        if let (Some(channel_name), Some(channel_color)) = (&preset.channel_name, preset.channel_color) {
            let clean_channel_name = channel_name.replace(['\t', '\r', '\n'], " ").chars().take(12).collect::<String>();
            contents.push_str(&format!("\t{}\t{}", clean_channel_name, channel_color.clamp(0, 15)));
        }
        contents.push('\n');
    }
    let _ = std::fs::write(path, contents);
}
