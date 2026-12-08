//! Bounded ordered discrete state, separate from latest-value meters/snapshots.
use crate::{
    details::DetailView,
    fx::FxSlot,
    state::{Control, Error},
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Change {
    Control { control: Control },
    Details { view: DetailView },
    Fx { slots: Vec<FxSlot> },
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub sequence: String,
    pub change: Change,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    pub session_id: String,
    pub cursor: String,
    pub resync: bool,
    pub events: Vec<Event>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateBatch {
    pub snapshot: crate::session::Snapshot,
    #[serde(flatten)]
    pub batch: Batch,
}
#[derive(Default)]
pub struct Log {
    sequence: u64,
    events: VecDeque<Event>,
}
impl Log {
    pub fn cursor(&self) -> String {
        self.sequence.to_string()
    }
    pub fn push(&mut self, change: Change) {
        let Some(next) = self.sequence.checked_add(1) else {
            return;
        };
        self.sequence = next;
        if self.events.len() == 256 {
            self.events.pop_front();
        }
        self.events.push_back(Event {
            sequence: next.to_string(),
            change,
        });
    }
    pub fn batch(&self, session_id: String, after: &str) -> Result<Batch, Error> {
        let after: u64 = after.parse().map_err(|_| Error::Range)?;
        if after > self.sequence {
            return Err(Error::Range);
        }
        let resync = self
            .events
            .front()
            .and_then(|event| event.sequence.parse::<u64>().ok())
            .is_some_and(|first| after < first.saturating_sub(1));
        Ok(Batch {
            session_id,
            cursor: self.sequence.to_string(),
            resync,
            events: if resync {
                vec![]
            } else {
                self.events
                    .iter()
                    .filter(|event| {
                        event
                            .sequence
                            .parse::<u64>()
                            .is_ok_and(|sequence| sequence > after)
                    })
                    .cloned()
                    .collect()
            },
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discrete_overflow_is_explicit_not_silently_latest() {
        let mut log = Log::default();
        for _ in 0..257 {
            log.push(Change::Fx { slots: vec![] });
        }
        assert!(log.batch("1".into(), "0").expect("fixture").resync);
        let batch = log.batch("1".into(), "255").expect("fixture");
        assert_eq!(
            batch
                .events
                .iter()
                .map(|event| event.sequence.as_str())
                .collect::<Vec<_>>(),
            vec!["256", "257"]
        );
        assert!(log.batch("1".into(), "258").is_err());
    }
}
