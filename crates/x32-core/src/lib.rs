//! Domain boundary for v2. No network or mixing writes in phase 0.
pub mod codec;
pub mod details;
pub mod discovery;
pub mod emulator;
pub mod errors;
pub mod events;
pub mod fx;
pub mod meters;
pub mod model;
pub mod osc;
pub mod presets;
pub mod rta;
pub mod safety;
pub mod session;
pub mod show;
pub mod state;

pub const CONTRACT_VERSION: u16 = 1;

/// No implemented hardware or simulation capability in phase 0.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Capabilities {
    pub read_state: bool,
    pub write_mix: bool,
    pub meters: bool,
    pub physical_preamp: bool,
}

/// Reject incompatible clients before any side effect.
pub fn validate_version(version: u16) -> Result<(), VersionMismatch> {
    if version == CONTRACT_VERSION {
        Ok(())
    } else {
        Err(VersionMismatch { received: version })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionMismatch {
    pub received: u16,
}

impl std::fmt::Display for VersionMismatch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "Versión de contrato no compatible: {}",
            self.received
        )
    }
}

impl std::error::Error for VersionMismatch {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incompatible_clients_are_rejected() {
        assert!(validate_version(CONTRACT_VERSION).is_ok());
        assert!(validate_version(0).is_err());
        assert!(validate_version(CONTRACT_VERSION + 1).is_err());
    }

    #[test]
    fn startup_never_advertises_write_permission() {
        assert!(!Capabilities::default().write_mix);
        assert!(!Capabilities::default().physical_preamp);
    }
}
