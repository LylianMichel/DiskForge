//! FileForge preparation inside the existing pure DiskForge domain crate.
//! No OS, filesystem, network, IPC, or mutation adapters are registered here.

pub const MODULE_NAME: &str = "FileForge";
pub const FIXTURE_NOTICE: &str = "Maquette locale : données fictives, aucune opération système.";

pub fn module_banner() -> String {
    format!("{MODULE_NAME} — {FIXTURE_NOTICE}")
}

mod fixture;
mod models;
mod navigation;
mod panes;
pub use fixture::FixtureCatalog;
pub use models::*;
pub use navigation::*;
pub use panes::*;

pub mod open_policy;

mod analysis_bridge;
pub use analysis_bridge::*;

mod operation_draft;
pub use operation_draft::*;
