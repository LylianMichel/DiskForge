//! HomeCloud's dormant common domain. No server, network, IO or activation.
pub const MODULE_NAME: &str = "HomeCloud";
pub const MODE_NOTICE: &str = "Préparation locale : données fictives, aucune connexion.";

pub fn module_banner() -> String {
    format!("{MODULE_NAME} — {MODE_NOTICE}")
}

pub mod contract;
pub mod fixture;
