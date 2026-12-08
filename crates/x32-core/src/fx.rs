use crate::{
    codec::{Message, Value},
    model::{
        FxFloatSpec, HALL_REVERB_PARAMS, PLATE_REVERB_PARAMS, STEREO_CHORUS_PARAMS,
        STEREO_DELAY_PARAMS, fx_type_name,
    },
    state::Error,
};
use serde::{Deserialize, Serialize};
pub fn specs(algorithm: i32) -> &'static [FxFloatSpec] {
    match algorithm {
        0 => &HALL_REVERB_PARAMS,
        5 => &PLATE_REVERB_PARAMS,
        10 => &STEREO_DELAY_PARAMS,
        13 => &STEREO_CHORUS_PARAMS,
        _ => &[],
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FxParameter {
    pub index: u8,
    pub label: String,
    pub raw: Option<f32>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FxSlot {
    pub slot: u8,
    pub algorithm: Option<i32>,
    pub name: String,
    pub parameters: Vec<FxParameter>,
    pub supported: bool,
}
pub struct Rack {
    pub slots: Vec<FxSlot>,
}
impl Default for Rack {
    fn default() -> Self {
        Self {
            slots: (1..=8)
                .map(|slot| FxSlot {
                    slot,
                    algorithm: None,
                    name: "Desconocido".into(),
                    parameters: vec![],
                    supported: false,
                })
                .collect(),
        }
    }
}
impl Rack {
    pub fn queries() -> Vec<String> {
        let mut queries = vec![];
        for slot in 1..=4 {
            queries.push(format!("/fx/{slot:02}/type"));
            for index in 1..=12 {
                queries.push(format!("/fx/{slot:02}/par/{index:02}"));
            }
        }
        queries
    }
    pub fn observe(&mut self, message: &Message) -> bool {
        let parts: Vec<_> = message.address.split('/').collect();
        let ["", "fx", slot, tail @ ..] = parts.as_slice() else {
            return false;
        };
        let Ok(slot) = slot.parse::<usize>() else {
            return false;
        };
        if !(1..=4).contains(&slot) {
            return false;
        }
        let current = &mut self.slots[slot - 1];
        match (tail, message.values.as_slice()) {
            (["type"], [Value::Int(algorithm)]) => {
                if current.algorithm != Some(*algorithm) {
                    current.algorithm = Some(*algorithm);
                    current.name = fx_type_name(*algorithm).into();
                    current.supported = !specs(*algorithm).is_empty();
                    current.parameters = specs(*algorithm)
                        .iter()
                        .map(|spec| FxParameter {
                            index: spec.index as u8 + 1,
                            label: spec.label.into(),
                            raw: None,
                        })
                        .collect();
                }
                true
            }
            (["par", index], [Value::Float(raw)])
                if (0.0..=1.0).contains(raw) && raw.is_finite() =>
            {
                let Ok(index) = index.parse::<u8>() else {
                    return false;
                };
                if let Some(parameter) = current.parameters.iter_mut().find(|p| p.index == index) {
                    parameter.raw = Some(*raw);
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
    pub fn prepare(&self, write: &FxWrite) -> Result<Message, Error> {
        if !(1..=4).contains(&write.slot)
            || !write.raw.is_finite()
            || !(0.0..=1.0).contains(&write.raw)
        {
            return Err(Error::Range);
        }
        let slot = &self.slots[write.slot as usize - 1];
        if slot.algorithm != Some(write.algorithm) || !slot.supported {
            return Err(Error::StaleSession);
        }
        if !slot
            .parameters
            .iter()
            .any(|p| p.index == write.index && p.raw.is_some())
        {
            return Err(Error::Unknown);
        }
        Ok(Message {
            address: format!("/fx/{:02}/par/{:02}", write.slot, write.index),
            values: vec![Value::Float(write.raw)],
        })
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FxWrite {
    pub session_id: String,
    pub slot: u8,
    pub algorithm: i32,
    pub index: u8,
    pub raw: f32,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn algorithm_change_invalidates_parameter_write() {
        let mut rack = Rack::default();
        rack.observe(&Message {
            address: "/fx/01/type".into(),
            values: vec![Value::Int(0)],
        });
        rack.observe(&Message {
            address: "/fx/01/par/01".into(),
            values: vec![Value::Float(0.5)],
        });
        let write = FxWrite {
            session_id: "1".into(),
            slot: 1,
            algorithm: 0,
            index: 1,
            raw: 0.6,
        };
        assert!(rack.prepare(&write).is_ok());
        rack.observe(&Message {
            address: "/fx/01/type".into(),
            values: vec![Value::Int(5)],
        });
        assert!(rack.prepare(&write).is_err());
        assert!(rack.prepare(&FxWrite { slot: 5, ..write }).is_err());
    }
}
