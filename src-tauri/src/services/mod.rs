//! Services natifs. L’IPC n’accepte aucun chemin fourni par le renderer.
pub use diskforge_scanner as scanner;

#[cfg(any(test, all(windows, feature = "homecloud-native")))]
mod homecloud_guard;
#[cfg(all(windows, feature = "homecloud-native"))]
pub(crate) mod homecloud_host;
