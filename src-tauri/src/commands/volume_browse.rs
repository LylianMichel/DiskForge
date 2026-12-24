//! Selection of a local-volume token, never an arbitrary path.
use diskforge_native::{
    NativeScanState,
    fileforge_live::{Breadcrumb, CataloguePage, EntryMetadata, EntryReference, PageRequest},
    volume_browse::{NativeVolumeBrowseState, VolumeOption, VolumeSelection},
};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
#[tauri::command]
pub async fn fileforge_volume_options(
    state: State<'_, NativeVolumeBrowseState>,
) -> Result<Vec<VolumeOption>, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.options())
        .await
        .map_err(|_| "Inventaire interrompu.".to_owned())?
}
#[tauri::command]
pub async fn fileforge_select_volume(
    volume_id: String,
    app: AppHandle,
    state: State<'_, NativeVolumeBrowseState>,
    scans: State<'_, NativeScanState>,
) -> Result<Option<VolumeSelection>, String> {
    let state = state.inner().clone();
    let scans = scans.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let permit = state.begin(&volume_id)?;
        if !app
            .dialog()
            .message(permit.preview())
            .title("FileForge — confirmer le volume")
            .buttons(MessageDialogButtons::OkCancel)
            .blocking_show()
        {
            return Ok(None);
        }
        permit.finish_after_confirmation(&scans).map(Some)
    })
    .await
    .map_err(|_| "Sélection de volume interrompue.".to_owned())?
}
#[tauri::command]
pub async fn fileforge_volume_list(
    request: PageRequest,
    state: State<'_, NativeVolumeBrowseState>,
) -> Result<CataloguePage, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.list(request))
        .await
        .map_err(|_| "Lecture de volume interrompue.".to_owned())?
}
#[tauri::command]
pub async fn fileforge_volume_inspect(
    entry: EntryReference,
    state: State<'_, NativeVolumeBrowseState>,
) -> Result<EntryMetadata, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.inspect(entry))
        .await
        .map_err(|_| "Lecture des métadonnées interrompue.".to_owned())?
}
#[tauri::command]
pub async fn fileforge_volume_breadcrumb(
    root_id: String,
    parent: Option<EntryReference>,
    state: State<'_, NativeVolumeBrowseState>,
) -> Result<Vec<Breadcrumb>, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.breadcrumb(root_id, parent))
        .await
        .map_err(|_| "Navigation de volume interrompue.".to_owned())?
}
#[tauri::command]
pub async fn fileforge_volume_close(
    root_id: String,
    state: State<'_, NativeVolumeBrowseState>,
) -> Result<(), String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.close(root_id))
        .await
        .map_err(|_| "Fermeture de volume interrompue.".to_owned())?
}
