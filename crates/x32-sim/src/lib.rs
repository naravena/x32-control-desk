//! Isolated DEMO boundary, not a hardware implementation.
mod server;
pub use server::{Faults, Simulator};

pub fn capabilities() -> x32_core::Capabilities {
    x32_core::Capabilities::default()
}
