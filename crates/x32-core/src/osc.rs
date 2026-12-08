use crate::model::*;
pub fn apply_bus_eq_message(
    states: &mut [BusEq],
    bus: usize,
    path: &str,
    value: &OscValue,
) -> bool {
    let Some(state) = bus.checked_sub(1).and_then(|index| states.get_mut(index)) else {
        return false;
    };
    let prefix = format!("/bus/{bus:02}/eq/");
    let Some(relative) = path.strip_prefix(&prefix) else {
        return false;
    };
    let matched = if relative == "on" {
        if let OscValue::Int(on) = value {
            state.on = *on != 0;
        }
        true
    } else {
        let mut parts = relative.split('/');
        let Some(index) = parts
            .next()
            .and_then(|part| part.parse::<usize>().ok())
            .and_then(|n| n.checked_sub(1))
        else {
            return false;
        };
        let Some(parameter) = parts.next() else {
            return false;
        };
        if parts.next().is_some() {
            return false;
        }
        let Some(band) = state.bands.get_mut(index) else {
            return false;
        };
        match parameter {
            "on" => {
                if let OscValue::Int(on) = value {
                    band.on = *on != 0;
                }
                true
            }
            "type" => {
                if let OscValue::Int(kind) = value {
                    band.kind = (*kind).clamp(0, 5);
                }
                true
            }
            "f" => {
                if let OscValue::Float(raw) = value {
                    band.frequency = raw.clamp(0.0, 1.0);
                }
                true
            }
            "g" => {
                if let OscValue::Float(raw) = value {
                    band.gain = raw.clamp(0.0, 1.0);
                }
                true
            }
            "q" => {
                if let OscValue::Float(raw) = value {
                    band.q = raw.clamp(0.0, 1.0);
                }
                true
            }
            _ => false,
        }
    };
    if matched {
        state.seen = true;
    }
    matched
}

pub fn apply_fx_message(slots: &mut [FxSlot], path: &str, value: &OscValue) -> bool {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    if parts.len() < 3 || parts[0] != "fx" {
        return false;
    }
    let Some(slot_index) = parts[1]
        .parse::<usize>()
        .ok()
        .and_then(|slot| slot.checked_sub(1))
    else {
        return false;
    };
    let Some(slot) = slots
        .get_mut(slot_index)
        .filter(|_| slot_index < FX_ENGINES)
    else {
        return false;
    };
    match parts.as_slice() {
        ["fx", _, "type"] => {
            if let OscValue::Int(effect_type) = value {
                if slot.effect_type != *effect_type {
                    slot.parameters_seen = [false; 12];
                }
                slot.effect_type = *effect_type;
                slot.type_seen = true;
                true
            } else {
                false
            }
        }
        ["fx", _, "source", "l"] => {
            if let OscValue::Int(source) = value {
                slot.source_left = (*source).clamp(0, 17);
                slot.source_seen = true;
                true
            } else {
                false
            }
        }
        ["fx", _, "source", "r"] => {
            if let OscValue::Int(source) = value {
                slot.source_right = (*source).clamp(0, 17);
                slot.source_seen = true;
                true
            } else {
                false
            }
        }
        ["fx", _, "par", parameter] => {
            let Some(index) = parameter
                .parse::<usize>()
                .ok()
                .and_then(|number| number.checked_sub(1))
                .filter(|index| *index < 12)
            else {
                return false;
            };
            match value {
                OscValue::Int(raw) => {
                    slot.parameters[index] = *raw as f32;
                    slot.parameter_int[index] = true;
                }
                OscValue::Float(raw) => {
                    slot.parameters[index] = *raw;
                    slot.parameter_int[index] = false;
                }
                _ => return false,
            }
            slot.parameters_seen[index] = true;
            true
        }
        _ => false,
    }
}

pub fn apply_channel_processing_message(
    states: &mut [ChannelProcessing],
    channel: usize,
    path: &str,
    value: &OscValue,
) -> bool {
    let Some(state) = channel
        .checked_sub(1)
        .and_then(|index| states.get_mut(index))
    else {
        return false;
    };
    let prefix = format!("/ch/{channel:02}/");
    let Some(relative) = path.strip_prefix(&prefix) else {
        return false;
    };
    let matched = match relative {
        "preamp/trim" => {
            if let OscValue::Float(raw) = value {
                state.trim = raw.clamp(0.0, 1.0);
            }
            true
        }
        "preamp/invert" => {
            if let OscValue::Int(on) = value {
                state.invert = *on != 0;
            }
            true
        }
        "mix/pan" => {
            if let OscValue::Float(raw) = value {
                state.pan = raw.clamp(0.0, 1.0);
            }
            true
        }
        "grp/dca" => {
            if let OscValue::Int(mask) = value {
                state.dca_mask = *mask & 0xff;
            }
            true
        }
        "grp/mute" => {
            if let OscValue::Int(mask) = value {
                state.mute_mask = *mask & 0x3f;
            }
            true
        }
        "gate/on" => {
            if let OscValue::Int(on) = value {
                state.gate.on = *on != 0;
            }
            true
        }
        "gate/mode" => {
            if let OscValue::Int(mode) = value {
                state.gate.mode = (*mode).clamp(0, 4);
            }
            true
        }
        "gate/thr" => {
            if let OscValue::Float(raw) = value {
                state.gate.threshold = raw.clamp(0.0, 1.0);
            }
            true
        }
        "gate/range" => {
            if let OscValue::Float(raw) = value {
                state.gate.range = raw.clamp(0.0, 1.0);
            }
            true
        }
        "gate/attack" => {
            if let OscValue::Float(raw) = value {
                state.gate.attack = raw.clamp(0.0, 1.0);
            }
            true
        }
        "gate/hold" => {
            if let OscValue::Float(raw) = value {
                state.gate.hold = raw.clamp(0.0, 1.0);
            }
            true
        }
        "gate/release" => {
            if let OscValue::Float(raw) = value {
                state.gate.release = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/on" => {
            if let OscValue::Int(on) = value {
                state.dynamics.on = *on != 0;
            }
            true
        }
        "dyn/mode" => {
            if let OscValue::Int(mode) = value {
                state.dynamics.mode = (*mode).clamp(0, 1);
            }
            true
        }
        "dyn/det" => {
            if let OscValue::Int(detector) = value {
                state.dynamics.detector = (*detector).clamp(0, 1);
            }
            true
        }
        "dyn/env" => {
            if let OscValue::Int(envelope) = value {
                state.dynamics.envelope = (*envelope).clamp(0, 1);
            }
            true
        }
        "dyn/thr" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.threshold = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/ratio" => {
            if let OscValue::Int(ratio) = value {
                state.dynamics.ratio = (*ratio).clamp(0, 11);
            }
            true
        }
        "dyn/knee" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.knee = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/mgain" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.makeup = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/attack" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.attack = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/hold" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.hold = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/release" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.release = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/mix" => {
            if let OscValue::Float(raw) = value {
                state.dynamics.mix = raw.clamp(0.0, 1.0);
            }
            true
        }
        "dyn/auto" => {
            if let OscValue::Int(on) = value {
                state.dynamics.auto = *on != 0;
            }
            true
        }
        _ => false,
    };
    if matched {
        state.seen = true;
    }
    matched
}

pub fn linear_from_raw(raw: f32, minimum: f32, maximum: f32) -> f32 {
    minimum + raw.clamp(0.0, 1.0) * (maximum - minimum)
}

pub fn linear_to_raw(value: f32, minimum: f32, maximum: f32) -> f32 {
    ((value.clamp(minimum, maximum) - minimum) / (maximum - minimum)).clamp(0.0, 1.0)
}

pub fn logarithmic_from_raw(raw: f32, minimum: f32, maximum: f32) -> f32 {
    minimum * (maximum / minimum).powf(raw.clamp(0.0, 1.0))
}

pub fn logarithmic_to_raw(value: f32, minimum: f32, maximum: f32) -> f32 {
    (value.clamp(minimum, maximum) / minimum).ln() / (maximum / minimum).ln()
}

pub fn channel_eq_messages(channel: usize, state: &ChannelEq) -> Vec<(String, OscValue)> {
    let prefix = format!("/ch/{channel:02}");
    let mut messages = vec![
        (
            format!("{prefix}/eq/on"),
            OscValue::Int(i32::from(state.eq_on)),
        ),
        (
            format!("{prefix}/preamp/hpon"),
            OscValue::Int(i32::from(state.hpf_on)),
        ),
        (
            format!("{prefix}/preamp/hpf"),
            OscValue::Float(state.hpf.clamp(0.0, 1.0)),
        ),
    ];
    for (index, band) in state.bands.iter().enumerate() {
        let band_prefix = format!("{prefix}/eq/{}", index + 1);
        messages.extend([
            (
                format!("{band_prefix}/on"),
                OscValue::Int(i32::from(band.on)),
            ),
            (
                format!("{band_prefix}/type"),
                OscValue::Int(band.kind.clamp(0, 5)),
            ),
            (
                format!("{band_prefix}/f"),
                OscValue::Float(band.frequency.clamp(0.0, 1.0)),
            ),
            (
                format!("{band_prefix}/g"),
                OscValue::Float(band.gain.clamp(0.0, 1.0)),
            ),
            (
                format!("{band_prefix}/q"),
                OscValue::Float(band.q.clamp(0.0, 1.0)),
            ),
        ]);
    }
    messages
}

pub fn channel_processing_messages(
    channel: usize,
    state: &ChannelProcessing,
) -> Vec<(String, OscValue)> {
    let prefix = format!("/ch/{channel:02}");
    vec![
        (format!("{prefix}/preamp/trim"), OscValue::Float(state.trim)),
        (
            format!("{prefix}/preamp/invert"),
            OscValue::Int(i32::from(state.invert)),
        ),
        (format!("{prefix}/mix/pan"), OscValue::Float(state.pan)),
        (format!("{prefix}/grp/dca"), OscValue::Int(state.dca_mask)),
        (format!("{prefix}/grp/mute"), OscValue::Int(state.mute_mask)),
        (
            format!("{prefix}/gate/on"),
            OscValue::Int(i32::from(state.gate.on)),
        ),
        (
            format!("{prefix}/gate/mode"),
            OscValue::Int(state.gate.mode),
        ),
        (
            format!("{prefix}/gate/thr"),
            OscValue::Float(state.gate.threshold),
        ),
        (
            format!("{prefix}/gate/range"),
            OscValue::Float(state.gate.range),
        ),
        (
            format!("{prefix}/gate/attack"),
            OscValue::Float(state.gate.attack),
        ),
        (
            format!("{prefix}/gate/hold"),
            OscValue::Float(state.gate.hold),
        ),
        (
            format!("{prefix}/gate/release"),
            OscValue::Float(state.gate.release),
        ),
        (
            format!("{prefix}/dyn/on"),
            OscValue::Int(i32::from(state.dynamics.on)),
        ),
        (
            format!("{prefix}/dyn/mode"),
            OscValue::Int(state.dynamics.mode),
        ),
        (
            format!("{prefix}/dyn/det"),
            OscValue::Int(state.dynamics.detector),
        ),
        (
            format!("{prefix}/dyn/env"),
            OscValue::Int(state.dynamics.envelope),
        ),
        (
            format!("{prefix}/dyn/thr"),
            OscValue::Float(state.dynamics.threshold),
        ),
        (
            format!("{prefix}/dyn/ratio"),
            OscValue::Int(state.dynamics.ratio),
        ),
        (
            format!("{prefix}/dyn/knee"),
            OscValue::Float(state.dynamics.knee),
        ),
        (
            format!("{prefix}/dyn/mgain"),
            OscValue::Float(state.dynamics.makeup),
        ),
        (
            format!("{prefix}/dyn/attack"),
            OscValue::Float(state.dynamics.attack),
        ),
        (
            format!("{prefix}/dyn/hold"),
            OscValue::Float(state.dynamics.hold),
        ),
        (
            format!("{prefix}/dyn/release"),
            OscValue::Float(state.dynamics.release),
        ),
        (
            format!("{prefix}/dyn/mix"),
            OscValue::Float(state.dynamics.mix),
        ),
        (
            format!("{prefix}/dyn/auto"),
            OscValue::Int(i32::from(state.dynamics.auto)),
        ),
    ]
}

pub fn apply_channel_eq_message(
    states: &mut [ChannelEq],
    channel: usize,
    path: &str,
    value: &OscValue,
) -> bool {
    let Some(state) = channel
        .checked_sub(1)
        .and_then(|index| states.get_mut(index))
    else {
        return false;
    };
    let prefix = format!("/ch/{channel:02}/");
    let Some(relative) = path.strip_prefix(&prefix) else {
        return false;
    };
    let matched = match relative {
        "eq/on" => {
            if let OscValue::Int(on) = value {
                state.eq_on = *on != 0;
            }
            true
        }
        "preamp/hpon" => {
            if let OscValue::Int(on) = value {
                state.hpf_on = *on != 0;
            }
            true
        }
        "preamp/hpf" => {
            if let OscValue::Float(frequency) = value {
                state.hpf = frequency.clamp(0.0, 1.0);
            }
            true
        }
        _ => {
            let Some(remainder) = relative.strip_prefix("eq/") else {
                return false;
            };
            let mut parts = remainder.split('/');
            let Some(band_number) = parts.next().and_then(|part| part.parse::<usize>().ok()) else {
                return false;
            };
            let Some(parameter) = parts.next() else {
                return false;
            };
            if parts.next().is_some() {
                return false;
            }
            let Some(band) = band_number
                .checked_sub(1)
                .and_then(|index| state.bands.get_mut(index))
            else {
                return false;
            };
            match parameter {
                "on" => {
                    if let OscValue::Int(on) = value {
                        band.on = *on != 0;
                    }
                    true
                }
                "type" => {
                    if let OscValue::Int(kind) = value {
                        band.kind = (*kind).clamp(0, 5);
                    }
                    true
                }
                "f" => {
                    if let OscValue::Float(frequency) = value {
                        band.frequency = frequency.clamp(0.0, 1.0);
                    }
                    true
                }
                "g" => {
                    if let OscValue::Float(gain) = value {
                        band.gain = gain.clamp(0.0, 1.0);
                    }
                    true
                }
                "q" => {
                    if let OscValue::Float(q) = value {
                        band.q = q.clamp(0.0, 1.0);
                    }
                    true
                }
                _ => false,
            }
        }
    };
    if matched {
        state.seen = true;
    }
    matched
}

pub fn eq_frequency_from_raw(raw: f32, minimum: f32, maximum: f32) -> f32 {
    minimum * (maximum / minimum).powf(raw.clamp(0.0, 1.0))
}

pub fn eq_frequency_to_raw(frequency: f32, minimum: f32, maximum: f32) -> f32 {
    (frequency.clamp(minimum, maximum) / minimum).ln() / (maximum / minimum).ln()
}

pub fn eq_gain_from_raw(raw: f32) -> f32 {
    raw.clamp(0.0, 1.0) * 30.0 - 15.0
}

pub fn eq_gain_to_raw(gain: f32) -> f32 {
    (gain.clamp(-15.0, 15.0) + 15.0) / 30.0
}

pub fn eq_q_from_raw(raw: f32) -> f32 {
    10.0 * 0.03_f32.powf(raw.clamp(0.0, 1.0))
}

pub fn eq_q_to_raw(q: f32) -> f32 {
    (q.clamp(0.3, 10.0) / 10.0).ln() / 0.03_f32.ln()
}

pub fn eq_band_type_name(kind: i32) -> &'static str {
    match kind {
        0 => "Corte graves",
        1 => "Shelf graves",
        2 => "Parametrico",
        3 => "Vintage",
        4 => "Shelf agudos",
        5 => "Corte agudos",
        _ => "Parametrico",
    }
}
