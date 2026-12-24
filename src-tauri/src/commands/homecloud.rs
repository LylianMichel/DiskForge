//! Exact optional IPC surface. Local epochs only fence stale observations;
//! they are not credential or authority. Native owner is Tauri-injected.
use crate::services::homecloud_host::HomeCloudState;
use diskforge_homecloud::host_session::{HostError, HostView};
use tauri::{State, WebviewWindow};

fn safe_error(error: HostError) -> String {
    match error {
        HostError::Busy => "Opération HomeCloud déjà en cours.",
        HostError::Refused => "Accès HomeCloud refusé.",
        HostError::Invalidated => "Observation HomeCloud expirée.",
        HostError::Unavailable => "Hôte HomeCloud indisponible.",
    }
    .to_owned()
}

#[tauri::command]
pub fn homecloud_session_snapshot(
    window: WebviewWindow,
    state: State<'_, HomeCloudState>,
) -> Result<HostView, String> {
    state.snapshot(&window).map_err(safe_error)
}
#[tauri::command]
pub async fn homecloud_begin_connect(
    window: WebviewWindow,
    state: State<'_, HomeCloudState>,
    epoch: String,
) -> Result<HostView, String> {
    state.connect(window, &epoch).await.map_err(safe_error)
}
#[tauri::command]
pub async fn homecloud_list_roots(
    window: WebviewWindow,
    state: State<'_, HomeCloudState>,
    epoch: String,
) -> Result<HostView, String> {
    state.roots(&window, &epoch).await.map_err(safe_error)
}
#[tauri::command]
pub async fn homecloud_open_root(
    window: WebviewWindow,
    state: State<'_, HomeCloudState>,
    epoch: String,
    revision: String,
    slot: u16,
) -> Result<HostView, String> {
    state
        .open_root(&window, &epoch, &revision, slot)
        .await
        .map_err(safe_error)
}
#[tauri::command]
pub async fn homecloud_disconnect(
    window: WebviewWindow,
    state: State<'_, HomeCloudState>,
    epoch: String,
) -> Result<HostView, String> {
    state.disconnect(&window, &epoch).await.map_err(safe_error)
}
