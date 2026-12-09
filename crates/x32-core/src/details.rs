use crate::{
    codec::{Message, Value},
    model::{ChannelEq, ChannelProcessing, OscValue},
    osc::{channel_eq_messages, channel_processing_messages},
    state::{Error, Setting, Target, prefix},
};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Number,
    Integer,
    Boolean,
    Text,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Property {
    pub key: String,
    pub label: String,
    pub kind: Kind,
    pub minimum: f32,
    pub maximum: f32,
    pub unit: String,
    pub observed: Option<Setting>,
    pub physical: Option<PhysicalValue>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicalValue {
    pub value: Option<f32>,
    pub minimum: f32,
    pub maximum: f32,
    pub unit: String,
}
// Documented parameter scales, not an assertion about the console DSP transfer function.
fn scale(key: &str) -> Option<(f32, f32, bool, &'static str)> {
    match key {
        "preamp.trim" => Some((-18.0, 18.0, false, "dB")),
        "preamp.hpf" => Some((20.0, 400.0, true, "Hz")),
        "gate.thr" => Some((-80.0, 0.0, false, "dB")),
        "gate.range" => Some((3.0, 60.0, false, "dB")),
        "dyn.thr" => Some((-60.0, 0.0, false, "dB")),
        "dyn.knee" => Some((0.0, 5.0, false, "dB")),
        "dyn.mgain" => Some((0.0, 24.0, false, "dB")),
        "gate.attack" | "dyn.attack" => Some((0.0, 120.0, false, "ms")),
        "gate.hold" | "dyn.hold" => Some((0.02, 2000.0, true, "ms")),
        "gate.release" | "dyn.release" => Some((5.0, 4000.0, true, "ms")),
        "dyn.mix" => Some((0.0, 100.0, false, "%")),
        key if key.starts_with("eq.") && key.ends_with(".f") => Some((20.0, 20000.0, true, "Hz")),
        key if key.starts_with("eq.") && key.ends_with(".g") => Some((-15.0, 15.0, false, "dB")),
        key if key.starts_with("eq.") && key.ends_with(".q") => Some((10.0, 0.3, true, "Q")),
        _ => None,
    }
}
fn physical(key: &str, observed: &Option<Setting>) -> Option<PhysicalValue> {
    let (a, b, log, unit) = scale(key)?;
    let value = match observed {
        Some(Setting::Number(raw)) => Some(if log {
            a * (b / a).powf(*raw)
        } else {
            a + (b - a) * raw
        }),
        _ => None,
    };
    Some(PhysicalValue {
        value,
        minimum: a.min(b),
        maximum: a.max(b),
        unit: unit.into(),
    })
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetailView {
    pub target: Target,
    pub properties: Vec<Property>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetailWrite {
    pub session_id: String,
    pub target: Target,
    pub key: String,
    pub value: Setting,
    #[serde(default)]
    pub physical: bool,
}
pub struct Details {
    pub view: DetailView,
    paths: Vec<String>,
}
fn label(key: &str) -> String {
    let mut segments = key.split('.');
    let section = segments.next().unwrap_or("");
    let section = match section {
        "preamp" => "Previo digital / filtro",
        "eq" => "EQ",
        "gate" => "Puerta",
        "dyn" => "Dinámica",
        "grp" => "Grupos",
        "mix" => "Mezcla",
        "config" => "Identidad",
        _ => "Parámetro",
    };
    let suffix = key.rsplit('.').next().unwrap_or("");
    let suffix = match suffix {
        "on" => "Activo",
        "hpon" => "Pasaaltos activo",
        "hpf" | "f" => "Frecuencia",
        "g" => "Ganancia",
        "q" => "Q",
        "type" => "Tipo",
        "trim" => "Trim digital",
        "invert" => "Polaridad invertida",
        "pan" => "Panorama",
        "dca" => "Asignación DCA",
        "mute" => "Asignación mute groups",
        "mode" => "Modo",
        "thr" => "Umbral",
        "range" => "Rango",
        "attack" => "Ataque",
        "hold" => "Retención",
        "release" => "Liberación",
        "det" => "Detector",
        "env" => "Envolvente",
        "ratio" => "Ratio",
        "knee" => "Rodilla",
        "mgain" => "Compensación",
        "mix" => "Mezcla",
        "auto" => "Automático",
        "name" => "Nombre",
        "color" => "Color",
        _ => "Índice",
    };
    let band = key
        .split('.')
        .nth(1)
        .filter(|value| value.parse::<u8>().is_ok())
        .map(|band| format!(" · banda {band}"))
        .unwrap_or_default();
    format!("{section}{band} · {suffix}")
}
impl Details {
    pub fn from_view(view: &DetailView) -> Result<Self, Error> {
        let mut detail = Self::new(view.target.clone())?;
        for property in &mut detail.view.properties {
            property.observed = view
                .properties
                .iter()
                .find(|value| value.key == property.key)
                .and_then(|value| value.observed.clone());
            property.physical = physical(&property.key, &property.observed);
        }
        Ok(detail)
    }
    pub fn new(target: Target) -> Result<Self, Error> {
        let base = prefix(&target)?;
        let messages = match target {
            Target::Channel { index } => {
                let mut result = channel_eq_messages(index as usize, &ChannelEq::new());
                result.extend(channel_processing_messages(
                    index as usize,
                    &ChannelProcessing::new(),
                ));
                result.extend([
                    (
                        format!("{base}/config/name"),
                        OscValue::String(String::new()),
                    ),
                    (format!("{base}/config/color"), OscValue::Int(0)),
                ]);
                result
            }
            Target::Bus { .. } => {
                let mut result = vec![(format!("{base}/eq/on"), OscValue::Int(0))];
                for band in 1..=6 {
                    for (key, value) in [
                        ("on", OscValue::Int(0)),
                        ("type", OscValue::Int(2)),
                        ("f", OscValue::Float(0.5)),
                        ("g", OscValue::Float(0.5)),
                        ("q", OscValue::Float(0.5)),
                    ] {
                        result.push((format!("{base}/eq/{band}/{key}"), value));
                    }
                }
                result
            }
            _ => return Err(Error::Permission),
        };
        let mut properties = vec![];
        let mut paths = vec![];
        for (path, value) in messages {
            let key = path
                .strip_prefix(&format!("{base}/"))
                .ok_or(Error::Packet)?
                .replace('/', ".");
            // Legacy's per-band bypass has no entry in Maillot's channel/bus schema.
            if key.starts_with("eq.") && key.ends_with(".on") && key != "eq.on" {
                continue;
            }
            let boolean = path.ends_with("/on")
                || path.ends_with("/hpon")
                || path.ends_with("/invert")
                || path.ends_with("/auto");
            let (kind, maximum, unit) = match value {
                OscValue::Float(_) => (Kind::Number, 1.0, "normalizado 0–1"),
                OscValue::Int(_) => {
                    if boolean {
                        (Kind::Boolean, 1.0, "booleano")
                    } else {
                        (
                            Kind::Integer,
                            if path.ends_with("/grp/dca") {
                                255.0
                            } else if path.ends_with("/grp/mute") {
                                63.0
                            } else if path.ends_with("/gate/mode") {
                                4.0
                            } else if path.ends_with("/ratio") {
                                11.0
                            } else if path.ends_with("/type") {
                                5.0
                            } else if path.ends_with("/config/color") {
                                15.0
                            } else {
                                1.0
                            },
                            "índice/máscara",
                        )
                    }
                }
                OscValue::String(_) => (Kind::Text, 12.0, "texto, máximo 12 caracteres"),
                _ => continue,
            };
            properties.push(Property {
                physical: physical(&key, &None),
                label: label(&key),
                key,
                kind,
                minimum: 0.0,
                maximum,
                unit: unit.into(),
                observed: None,
            });
            paths.push(path);
        }
        Ok(Self {
            view: DetailView { target, properties },
            paths,
        })
    }
    pub fn queries(&self) -> Vec<String> {
        self.paths.clone()
    }
    pub fn observe(&mut self, message: &Message) -> bool {
        let Some(index) = self.paths.iter().position(|path| path == &message.address) else {
            return false;
        };
        let property = &mut self.view.properties[index];
        let value = match (&property.kind, message.values.as_slice()) {
            (Kind::Text, [Value::Text(value)])
                if value.chars().count() <= 12 && !value.chars().any(char::is_control) =>
            {
                Setting::Text(value.clone())
            }
            (Kind::Boolean, [Value::Int(v)]) if *v == 0 || *v == 1 => Setting::Bool(*v == 1),
            (Kind::Integer, [Value::Int(v)])
                if *v as f32 >= property.minimum && *v as f32 <= property.maximum =>
            {
                Setting::Number(*v as f32)
            }
            (Kind::Number, [Value::Float(v)])
                if v.is_finite() && *v >= property.minimum && *v <= property.maximum =>
            {
                Setting::Number(*v)
            }
            _ => return false,
        };
        property.observed = Some(value);
        property.physical = physical(&property.key, &property.observed);
        true
    }
    pub fn prepare(&self, write: &DetailWrite) -> Result<Message, Error> {
        if self.view.target != write.target {
            return Err(Error::StaleSession);
        }
        let index = self
            .view
            .properties
            .iter()
            .position(|p| p.key == write.key)
            .ok_or(Error::Permission)?;
        let property = &self.view.properties[index];
        if property.observed.is_none() {
            return Err(Error::Unknown);
        }
        let converted;
        let input = if write.physical {
            let (a, b, log, _) = scale(&write.key).ok_or(Error::Permission)?;
            let Setting::Number(value) = write.value else {
                return Err(Error::Range);
            };
            if !value.is_finite() || value < a.min(b) || value > a.max(b) {
                return Err(Error::Range);
            }
            converted = Setting::Number(if log {
                (value / a).ln() / (b / a).ln()
            } else {
                (value - a) / (b - a)
            });
            &converted
        } else {
            &write.value
        };
        let value = match (property.kind, input) {
            (Kind::Text, Setting::Text(value))
                if value.chars().count() <= 12 && !value.chars().any(char::is_control) =>
            {
                Value::Text(value.clone())
            }
            (Kind::Boolean, Setting::Bool(v)) => Value::Int(i32::from(*v)),
            (Kind::Number | Kind::Integer, Setting::Number(v))
                if v.is_finite() && *v >= property.minimum && *v <= property.maximum =>
            {
                match property.kind {
                    Kind::Integer if v.fract() == 0.0 => Value::Int(*v as i32),
                    Kind::Number => Value::Float(*v),
                    _ => return Err(Error::Range),
                }
            }
            _ => return Err(Error::Range),
        };
        Ok(Message {
            address: self.paths[index].clone(),
            values: vec![value],
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn physical_units_are_validated_in_core_and_unverified_band_bypass_is_absent() {
        let mut detail = Details::new(Target::Channel { index: 1 }).expect("fixture");
        assert!(
            !detail
                .queries()
                .iter()
                .any(|path| path.contains("/eq/1/on"))
        );
        assert!(detail.observe(&Message {
            address: "/ch/01/eq/1/q".into(),
            values: vec![Value::Float(0.0)]
        }));
        let command = DetailWrite {
            session_id: "1".into(),
            target: Target::Channel { index: 1 },
            key: "eq.1.q".into(),
            value: Setting::Number(0.3),
            physical: true,
        };
        let prepared = detail.prepare(&command).expect("Q endpoint");
        assert!(
            matches!(prepared.values.as_slice(),[Value::Float(value)] if (*value-1.0).abs()<0.00001)
        );
        assert!(
            detail
                .prepare(&DetailWrite {
                    value: Setting::Number(f32::NAN),
                    ..command.clone()
                })
                .is_err()
        );
        assert!(
            detail
                .prepare(&DetailWrite {
                    value: Setting::Number(10.1),
                    ..command
                })
                .is_err()
        );
        assert!(detail.observe(&Message {
            address: "/ch/01/preamp/trim".into(),
            values: vec![Value::Float(0.5)]
        }));
        let trim = detail
            .view
            .properties
            .iter()
            .find(|p| p.key == "preamp.trim")
            .expect("trim");
        assert_eq!(
            trim.physical.as_ref().and_then(|value| value.value),
            Some(0.0)
        );
    }
    #[test]
    fn unknown_and_changed_destinations_block_processing() {
        let mut detail = Details::new(Target::Channel { index: 1 }).expect("fixture");
        let command = DetailWrite {
            session_id: "1".into(),
            target: Target::Channel { index: 1 },
            key: "gate.thr".into(),
            value: Setting::Number(0.4),
            physical: false,
        };
        assert!(detail.prepare(&command).is_err());
        assert!(detail.observe(&Message {
            address: "/ch/01/gate/thr".into(),
            values: vec![Value::Float(0.3)]
        }));
        assert!(detail.prepare(&command).is_ok());
        assert!(
            detail
                .prepare(&DetailWrite {
                    target: Target::Channel { index: 2 },
                    ..command.clone()
                })
                .is_err()
        );
        assert!(
            detail
                .prepare(&DetailWrite {
                    key: "preamp.phantom".into(),
                    ..command
                })
                .is_err()
        );
        assert!(Details::new(Target::Bus { index: 17 }).is_err());
    }
}
