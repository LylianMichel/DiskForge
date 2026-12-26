//! Optional HomeCloud service substrate. No network or desktop entry point.

pub mod accounts;
pub mod local_service;
pub mod metadata;
pub mod sessions;

#[cfg(target_os = "linux")]
mod blob_store;

mod storage_limits;

#[cfg(target_os = "linux")]
pub mod storage_service;

#[cfg(target_os = "linux")]
pub mod shares;

#[cfg(target_os = "linux")]
pub mod share_audit;

#[cfg(target_os = "linux")]
mod backup;

#[cfg(target_os = "linux")]
mod backup_journal;

pub mod transport_policy;

#[cfg(any(feature = "loopback-server", feature = "loopback-client"))]
mod transport_pem;

pub mod rate_limit;

// Shared TLS dependency, candidate SyncForge pairing only. No listener or IPC.
#[cfg(any(feature = "loopback-server", feature = "loopback-client"))]
pub mod sync_pairing;

// Dormant device/folder grant candidate; no transport or native file authority.
#[cfg(any(feature = "loopback-server", feature = "loopback-client"))]
pub mod sync_device_grant;

// Local verification contract only; no downloader, updater or trust key.
#[cfg(any(feature = "loopback-server", feature = "loopback-client"))]
pub mod update_validation;

#[cfg(target_os = "linux")]
pub mod durable;

#[cfg(all(target_os = "linux", feature = "loopback-server"))]
pub mod loopback;

#[cfg(feature = "loopback-client")]
pub mod remote_client;

// PostgreSQL is a distinct, optional foundation. No service selects it yet.
#[cfg(all(target_os = "linux", feature = "postgres-metadata"))]
mod postgres_metadata;

#[cfg(feature = "loopback-client")]
pub mod explorer_bridge;

#[cfg(feature = "loopback-client")]
pub mod desktop_session;
#[cfg(all(windows, feature = "native-windows-login"))]
pub mod windows_login;

#[cfg(feature = "desktop-host-candidate")]
pub mod host_session;

#[cfg(feature = "desktop-host-candidate")]
pub mod desktop_host;

// Native-selected public CA reader; no picker or IPC is registered.
#[cfg(all(windows, feature = "native-windows-login"))]
pub mod windows_ca;
