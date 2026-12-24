//! Dormant module identification, intended for the existing pure domain crate after gate #135.
//! No commands, sockets, file access or integration.
pub const MODULE_NAME: &str = "SyncForge";
pub const MODE_NOTICE: &str = "Maquette dry-run : données fictives, aucune synchronisation.";
pub fn module_banner() -> String {
    format!("{MODULE_NAME} — {MODE_NOTICE}")
}

pub mod sync_contract;

pub mod fixture_scope;

pub mod index_observation;

pub mod version_store;

pub mod watcher;

pub mod index_session;
