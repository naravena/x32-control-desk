//! Synthetic domain projection. Network faults belong to x32-sim, OSC knowledge only here.
use crate::{
    codec::{Message, Value},
    details::{Details, Kind},
    state::{Parameter, Setting, State, address, to_value},
};
use std::collections::BTreeMap;
pub struct Emulator {
    values: BTreeMap<String, Value>,
}
pub struct Reply {
    pub message: Message,
    pub wrote: bool,
}
impl Default for Emulator {
    fn default() -> Self {
        let mut values = BTreeMap::new();
        for control in State::default().controls {
            let initial = match control.parameter {
                Parameter::Fader => Setting::Number(-10.0),
                Parameter::Name => Setting::Text("DEMO".into()),
                Parameter::Color => Setting::Number(0.0),
                Parameter::Level | Parameter::Pan => Setting::Number(0.5),
                Parameter::Source => Setting::Number(2.0),
                _ => Setting::Bool(false),
            };
            if let (Ok(path), Ok(value)) = (
                address(&control.target, control.parameter),
                to_value(&control.target, control.parameter, &initial),
            ) {
                values.insert(path, value);
            }
        }
        for target in crate::state::targets() {
            if let Ok(details) = Details::new(target) {
                for (path, property) in details.queries().into_iter().zip(details.view.properties) {
                    values.entry(path).or_insert(match property.kind {
                        Kind::Number => Value::Float(0.5),
                        Kind::Text => Value::Text("DEMO".into()),
                        _ => Value::Int(0),
                    });
                }
            }
        }
        for slot in 1..=4 {
            values.insert(format!("/fx/{slot:02}/type"), Value::Int(0));
            for index in 1..=12 {
                values.insert(format!("/fx/{slot:02}/par/{index:02}"), Value::Float(0.5));
            }
        }
        Self { values }
    }
}
impl Emulator {
    pub fn reply(&mut self, query: &Message) -> Option<Reply> {
        let mut wrote = false;
        let mut address = query.address.clone();
        let values = match query.address.as_str() {
            "/xinfo" => vec![
                Value::Text("127.0.0.1".into()),
                Value::Text("DEMO SYNTHETIC".into()),
                Value::Text("X32".into()),
                Value::Text("synthetic".into()),
            ],
            "/showdump" => {
                address = "node".into();
                vec![Value::Text(
                    "/-show/showfile/scene/000 \"DEMO sintética\" \"No es hardware\"".into(),
                )]
            }
            "/-show/prepos/current" => vec![Value::Int(0)],
            "/meters" => {
                let [Value::Text(path), Value::Int(_)] = query.values.as_slice() else {
                    return None;
                };
                if path == "/meters/15" {
                    let mut blob = 50u32.to_le_bytes().to_vec();
                    for index in 0..100 {
                        let value = (-60i16 + (index % 10) * 2) * 256;
                        blob.extend_from_slice(&value.to_le_bytes());
                    }
                    return Some(Reply {
                        message: Message {
                            address: path.clone(),
                            values: vec![Value::Blob(blob)],
                        },
                        wrote: false,
                    });
                }
                let count: u32 = match path.as_str() {
                    "/meters/1" => 96,
                    "/meters/2" => 49,
                    _ => return None,
                };
                let mut blob = count.to_le_bytes().to_vec();
                for index in 0..count {
                    let ratio = if index < if count == 96 { 32 } else { 25 } {
                        0.1f32
                    } else {
                        1.0f32
                    };
                    blob.extend_from_slice(&ratio.to_le_bytes());
                }
                address = path.clone();
                vec![Value::Blob(blob)]
            }
            _ => {
                let current = self.values.get_mut(&query.address)?;
                if let [new] = query.values.as_slice() {
                    *current = new.clone();
                    wrote = true;
                } else if !query.values.is_empty() {
                    return None;
                }
                vec![current.clone()]
            }
        };
        Some(Reply {
            message: Message { address, values },
            wrote,
        })
    }
}
