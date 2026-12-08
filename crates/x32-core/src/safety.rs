//! Sensitive-operation guard. No new OSC path is enabled by this module.
use crate::state::Error;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PreampResolution {
    pub physical_id: String,
    pub affected_channels: Vec<u8>,
    pub routing_revision: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Confirmation {
    pub session_id: String,
    pub routing_revision: u64,
    pub physical_id: String,
    pub affected_channels: Vec<u8>,
}
impl PreampResolution {
    pub fn validate(&self) -> Result<(), Error> {
        if self.physical_id.is_empty()
            || self.affected_channels.is_empty()
            || self.affected_channels.iter().any(|c| !(1..=32).contains(c))
        {
            return Err(Error::Unknown);
        }
        let mut channels = self.affected_channels.clone();
        channels.sort_unstable();
        channels.dedup();
        if channels.len() != self.affected_channels.len() {
            return Err(Error::Range);
        }
        Ok(())
    }
    pub fn confirm(&self, session: &str) -> Result<Confirmation, Error> {
        self.validate()?;
        if session.is_empty() {
            return Err(Error::StaleSession);
        }
        Ok(Confirmation {
            session_id: session.into(),
            routing_revision: self.routing_revision,
            physical_id: self.physical_id.clone(),
            affected_channels: self.affected_channels.clone(),
        })
    }
    pub fn revalidate(&self, session: &str, confirmation: &Confirmation) -> Result<(), Error> {
        if &self.confirm(session)? != confirmation {
            return Err(Error::StaleSession);
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingCapability {
    pub firmware: Option<String>,
    pub preamp: Option<PreampResolution>,
    pub write_supported: bool,
    pub reason: String,
}
impl Default for RoutingCapability {
    fn default() -> Self {
        Self {
            firmware: None,
            preamp: None,
            write_supported: false,
            reason: "Routage physique et firmware non vérifiés".into(),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ApplyOutcome {
    Observed,
    Pending,
    Unknown,
    Rejected,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn confirmation_invalidated_by_destination_or_shared_channels() {
        let mut map = PreampResolution {
            physical_id: "synthetic:A:1".into(),
            affected_channels: vec![1, 2],
            routing_revision: 1,
        };
        let confirmation = map.confirm("1").expect("fixture");
        assert!(map.revalidate("1", &confirmation).is_ok());
        map.affected_channels.push(3);
        assert!(map.revalidate("1", &confirmation).is_err());
        map.affected_channels.pop();
        map.routing_revision += 1;
        assert!(map.revalidate("1", &confirmation).is_err());
        assert!(map.revalidate("2", &confirmation).is_err());
    }
    #[test]
    fn unknown_physical_source_cannot_be_confirmed() {
        assert!(
            PreampResolution {
                physical_id: String::new(),
                affected_channels: vec![],
                routing_revision: 0
            }
            .confirm("1")
            .is_err()
        );
        assert!(!RoutingCapability::default().write_supported);
    }
}
