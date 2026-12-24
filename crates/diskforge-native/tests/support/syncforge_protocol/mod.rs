//! Offline SyncForge wire projection. No transport, native access or effects.
//! Integration waits for #151 and reviewed S15 contracts.
mod wire;
pub use wire::*;
mod exchange;
pub use exchange::*;
mod preview;
pub use preview::*;
#[cfg(test)]
mod protocol_gate;
mod scope;
