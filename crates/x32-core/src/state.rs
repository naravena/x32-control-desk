use crate::codec::{Message, Value};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Paquete OSC inválido")]
    Packet,
    #[error("Valor fuera de rango")]
    Range,
    #[error("Estado o capacidad desconocidos")]
    Unknown,
    #[error("Sesión caducada")]
    StaleSession,
    #[error("Acción no permitida")]
    Permission,
    #[error("Cola llena o sesión cerrada")]
    Queue,
    #[error("Formato no compatible")]
    Version,
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Target {
    Channel { index: u8 },
    Send { index: u8, bus: u8 },
    Aux { index: u8 },
    FxReturn { index: u8 },
    Bus { index: u8 },
    Dca { index: u8 },
    Matrix { index: u8 },
    Main,
    Mono,
    MuteGroup { index: u8 },
    Monitor,
    TalkA,
    TalkB,
    Analyzer,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum Parameter {
    Fader,
    Mute,
    Solo,
    Name,
    Color,
    Level,
    Dim,
    Mono,
    Latch,
    Pan,
    Source,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Setting {
    Number(f32),
    Bool(bool),
    Text(String),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Control {
    pub target: Target,
    pub parameter: Parameter,
    pub observed: Option<Setting>,
    pub pending: Option<Setting>,
    pub outcome: crate::safety::ApplyOutcome,
}
pub fn prefix(target: &Target) -> Result<String, Error> {
    if let Target::Send { index, bus } = target {
        if !(1..=32).contains(index) || !(1..=16).contains(bus) {
            return Err(Error::Range);
        }
        return Ok(format!("/ch/{index:02}/mix/{bus:02}"));
    }
    let (name, index, max) = match target {
        Target::Channel { index } => ("ch", *index, 32),
        Target::Aux { index } => ("auxin", *index, 8),
        Target::FxReturn { index } => ("fxrtn", *index, 8),
        Target::Bus { index } => ("bus", *index, 16),
        Target::Dca { index } => ("dca", *index, 8),
        Target::Matrix { index } => ("mtx", *index, 6),
        Target::MuteGroup { index } => ("config/mute", *index, 6),
        Target::Main => return Ok("/main/st".into()),
        Target::Mono => return Ok("/main/m".into()),
        Target::Monitor => return Ok("/config/solo".into()),
        Target::TalkA => return Ok("/config/talk/A".into()),
        Target::TalkB => return Ok("/config/talk/B".into()),
        Target::Analyzer => return Ok("/-prefs/rta".into()),
        Target::Send { .. } => return Err(Error::Range),
    };
    if index == 0 || index > max {
        return Err(Error::Range);
    }
    Ok(if name == "dca" || name == "config/mute" {
        format!("/{name}/{index}")
    } else {
        format!("/{name}/{index:02}")
    })
}
pub fn address(target: &Target, parameter: Parameter) -> Result<String, Error> {
    let base = prefix(target)?;
    if matches!(target, Target::Analyzer) {
        return if parameter == Parameter::Source {
            Ok(format!("{base}/source"))
        } else {
            Err(Error::Permission)
        };
    }
    if parameter == Parameter::Pan {
        return if matches!(target, Target::Channel { .. }) {
            Ok(format!("{base}/mix/pan"))
        } else {
            Err(Error::Permission)
        };
    }
    if matches!(target, Target::Send { .. }) {
        return Ok(format!(
            "{base}/{}",
            match parameter {
                Parameter::Fader => "level",
                Parameter::Mute => "on",
                _ => return Err(Error::Permission),
            }
        ));
    }
    if matches!(target, Target::Monitor | Target::TalkA | Target::TalkB) {
        let suffix = match parameter {
            Parameter::Level => "level",
            Parameter::Dim => "dim",
            Parameter::Mute if matches!(target, Target::Monitor) => "mute",
            Parameter::Mono if matches!(target, Target::Monitor) => "mono",
            Parameter::Latch if !matches!(target, Target::Monitor) => "latch",
            _ => return Err(Error::Permission),
        };
        return Ok(format!("{base}/{suffix}"));
    }
    if let Target::MuteGroup { .. } = target {
        return if parameter == Parameter::Mute {
            Ok(base)
        } else {
            Err(Error::Permission)
        };
    }
    if parameter == Parameter::Solo {
        let index = match target {
            Target::Channel { index } => *index,
            Target::Aux { index } => 32 + index,
            Target::FxReturn { index } => 40 + index,
            Target::Bus { index } => 48 + index,
            Target::Matrix { index } => 64 + index,
            Target::Main => 71,
            Target::Mono => 72,
            _ => return Err(Error::Permission),
        };
        return Ok(format!("/-stat/solosw/{index:02}"));
    }
    Ok(format!(
        "{base}/{}",
        match parameter {
            Parameter::Fader =>
                if matches!(target, Target::Dca { .. }) {
                    "fader"
                } else {
                    "mix/fader"
                },
            Parameter::Mute =>
                if matches!(target, Target::Dca { .. }) {
                    "on"
                } else {
                    "mix/on"
                },
            Parameter::Name => "config/name",
            Parameter::Color => "config/color",
            _ => return Err(Error::Permission),
        }
    ))
}
pub fn targets() -> Vec<Target> {
    let mut result = Vec::new();
    for index in 1..=32 {
        result.push(Target::Channel { index });
        for bus in 1..=16 {
            result.push(Target::Send { index, bus });
        }
    }
    for index in 1..=8 {
        result.extend([
            Target::Aux { index },
            Target::FxReturn { index },
            Target::Dca { index },
        ]);
    }
    for index in 1..=16 {
        result.push(Target::Bus { index });
    }
    for index in 1..=6 {
        result.extend([Target::Matrix { index }, Target::MuteGroup { index }]);
    }
    result.push(Target::Analyzer);
    result.extend([
        Target::Main,
        Target::Mono,
        Target::Monitor,
        Target::TalkA,
        Target::TalkB,
    ]);
    result
}
pub fn fader_db(raw: f32) -> Result<f32, Error> {
    if !raw.is_finite() || !(0.0..=1.0).contains(&raw) {
        return Err(Error::Range);
    }
    Ok(if raw >= 0.5 {
        raw * 40.0 - 30.0
    } else if raw >= 0.25 {
        raw * 80.0 - 50.0
    } else if raw >= 0.0625 {
        raw * 160.0 - 70.0
    } else {
        raw * 480.0 - 90.0
    })
}
pub fn fader_raw(db: f32) -> Result<f32, Error> {
    if !db.is_finite() || !(-90.0..=10.0).contains(&db) {
        return Err(Error::Range);
    }
    Ok(if db >= -10.0 {
        (db + 30.0) / 40.0
    } else if db >= -30.0 {
        (db + 50.0) / 80.0
    } else if db >= -60.0 {
        (db + 70.0) / 160.0
    } else {
        (db + 90.0) / 480.0
    })
}
pub fn to_value(target: &Target, parameter: Parameter, setting: &Setting) -> Result<Value, Error> {
    address(target, parameter)?;
    match (parameter, setting) {
        (Parameter::Fader, Setting::Number(v)) => Ok(Value::Float(fader_raw(*v)?)),
        (Parameter::Mute, Setting::Bool(v)) => Ok(Value::Int(i32::from(
            if matches!(target, Target::MuteGroup { .. } | Target::Monitor) {
                *v
            } else {
                !*v
            },
        ))),
        (Parameter::Solo, Setting::Bool(v)) => Ok(Value::Int(i32::from(*v))),
        (Parameter::Source, Setting::Number(v))
            if v.is_finite() && v.fract() == 0.0 && crate::rta::valid_source(*v as i32) =>
        {
            Ok(Value::Int(*v as i32))
        }
        (Parameter::Dim | Parameter::Mono | Parameter::Latch, Setting::Bool(v)) => {
            Ok(Value::Int(i32::from(*v)))
        }
        (Parameter::Level | Parameter::Pan, Setting::Number(v))
            if v.is_finite() && (0.0..=1.0).contains(v) =>
        {
            Ok(Value::Float(*v))
        }
        (Parameter::Name, Setting::Text(v))
            if v.chars().count() <= 12 && !v.contains(['\0', '\n', '\r']) =>
        {
            Ok(Value::Text(v.clone()))
        }
        (Parameter::Color, Setting::Number(v))
            if v.is_finite() && (0.0..=15.0).contains(v) && v.fract() == 0.0 =>
        {
            Ok(Value::Int(*v as i32))
        }
        _ => Err(Error::Range),
    }
}
pub struct State {
    pub controls: Vec<Control>,
    lookup: BTreeMap<String, usize>,
    pending_since: BTreeMap<usize, std::time::Instant>,
}
impl Default for State {
    fn default() -> Self {
        let mut controls = Vec::new();
        let mut lookup = BTreeMap::new();
        for target in targets() {
            for parameter in [
                Parameter::Fader,
                Parameter::Mute,
                Parameter::Solo,
                Parameter::Name,
                Parameter::Color,
                Parameter::Level,
                Parameter::Dim,
                Parameter::Mono,
                Parameter::Latch,
                Parameter::Pan,
                Parameter::Source,
            ] {
                if let Ok(path) = address(&target, parameter) {
                    lookup.insert(path, controls.len());
                    controls.push(Control {
                        target: target.clone(),
                        parameter,
                        observed: None,
                        pending: None,
                        outcome: crate::safety::ApplyOutcome::Unknown,
                    });
                }
            }
        }
        Self {
            controls,
            lookup,
            pending_since: BTreeMap::new(),
        }
    }
}
impl State {
    pub fn control_at(&self, path: &str) -> Option<&Control> {
        self.lookup
            .get(path)
            .and_then(|index| self.controls.get(*index))
    }
    pub fn queries(&self) -> impl Iterator<Item = &str> {
        self.lookup.keys().map(String::as_str)
    }
    pub fn observe(&mut self, message: &Message) -> bool {
        let Some(index) = self.lookup.get(&message.address).copied() else {
            return false;
        };
        let control = &mut self.controls[index];
        let value = match (control.parameter, message.values.as_slice()) {
            (Parameter::Source, [Value::Int(v)]) if crate::rta::valid_source(*v) => {
                Setting::Number(*v as f32)
            }
            (Parameter::Level | Parameter::Pan, [Value::Float(v)])
                if v.is_finite() && (0.0..=1.0).contains(v) =>
            {
                Setting::Number(*v)
            }
            (Parameter::Dim | Parameter::Mono | Parameter::Latch, [Value::Int(v)])
                if *v == 0 || *v == 1 =>
            {
                Setting::Bool(*v == 1)
            }
            (Parameter::Fader, [Value::Float(v)]) => match fader_db(*v) {
                Ok(db) => Setting::Number(db),
                Err(_) => return false,
            },
            (Parameter::Mute, [Value::Int(v)]) if *v == 0 || *v == 1 => Setting::Bool(
                if matches!(control.target, Target::MuteGroup { .. } | Target::Monitor) {
                    *v == 1
                } else {
                    *v == 0
                },
            ),
            (Parameter::Solo, [Value::Int(v)]) if *v == 0 || *v == 1 => Setting::Bool(*v == 1),
            (Parameter::Name, [Value::Text(v)]) if v.chars().count() <= 12 => {
                Setting::Text(v.clone())
            }
            (Parameter::Color, [Value::Int(v)]) if (0..=15).contains(v) => {
                Setting::Number(*v as f32)
            }
            _ => return false,
        };
        if control
            .pending
            .as_ref()
            .is_some_and(|pending| match (pending, &value) {
                (Setting::Number(left), Setting::Number(right)) => (*left - *right).abs() <= 0.0001,
                _ => pending == &value,
            })
        {
            control.pending = None;
            self.pending_since.remove(&index);
        }
        control.outcome = if control.pending.is_some() {
            crate::safety::ApplyOutcome::Pending
        } else {
            crate::safety::ApplyOutcome::Observed
        };
        control.observed = Some(value);
        true
    }
    pub fn prepare(
        &mut self,
        target: &Target,
        parameter: Parameter,
        value: Setting,
    ) -> Result<Message, Error> {
        let path = address(target, parameter)?;
        let wire = to_value(target, parameter, &value)?;
        let index = *self.lookup.get(&path).ok_or(Error::Unknown)?;
        if self.controls[index].observed.is_none() {
            return Err(Error::Unknown);
        }
        self.controls[index].pending = Some(value);
        self.controls[index].outcome = crate::safety::ApplyOutcome::Pending;
        self.pending_since.insert(index, std::time::Instant::now());
        Ok(Message {
            address: path,
            values: vec![wire],
        })
    }
    pub fn expire_pending(&mut self, now: std::time::Instant) -> Vec<Control> {
        let expired: Vec<_> = self
            .pending_since
            .iter()
            .filter(|(_, since)| {
                now.saturating_duration_since(**since) > std::time::Duration::from_secs(3)
            })
            .map(|(index, _)| *index)
            .collect();
        let mut changes = vec![];
        for index in expired {
            self.pending_since.remove(&index);
            if let Some(control) = self.controls.get_mut(index) {
                control.pending = None;
                control.outcome = crate::safety::ApplyOutcome::Unknown;
                changes.push(control.clone());
            }
        }
        changes
    }
}
