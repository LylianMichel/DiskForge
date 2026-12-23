//! Native IPC: no renderer-supplied path, no filesystem plugin permissions.
use diskforge_native::{
    FileFilters, FilePage, NativeScanState, NativeVolume, ScanSnapshot, ScanStart,
};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::{DialogExt, FilePath};

#[tauri::command]
pub async fn list_native_volumes() -> Result<Vec<NativeVolume>, String> {
    tauri::async_runtime::spawn_blocking(diskforge_native::list_native_volumes)
        .await
        .map_err(|_| "Impossible de lire les volumes locaux.".into())
}

#[tauri::command]
pub async fn choose_and_start_scan(
    app: AppHandle,
    state: State<'_, NativeScanState>,
) -> Result<Option<ScanStart>, String> {
    let permit = state.begin_selection()?;
    // The blocking picker and root validation are kept off the main/UI thread.
    // The Rust dialog API is used directly, not the plugin's renderer command
    // that can extend the filesystem scope.
    tauri::async_runtime::spawn_blocking(move || {
        let selection = app
            .dialog()
            .file()
            .set_title("DiskForge — choisissez un dossier à analyser")
            .set_can_create_directories(false)
            .blocking_pick_folder();
        match selection {
            None => Ok(None),
            Some(FilePath::Path(path)) => permit.start(path).map(Some),
            Some(_) => Err("Seuls les chemins locaux sont pris en charge.".into()),
        }
    })
    .await
    .map_err(|_| "La sélection native a échoué.".to_owned())?
}

#[tauri::command]
pub async fn scan_snapshot(
    scan_id: u64,
    state: State<'_, NativeScanState>,
) -> Result<ScanSnapshot, String> {
    let native_state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || native_state.snapshot(scan_id))
        .await
        .map_err(|_| "Impossible de lire le résultat du scan.".to_owned())?
}

#[tauri::command]
pub async fn cancel_native_scan(
    scan_id: u64,
    state: State<'_, NativeScanState>,
) -> Result<(), String> {
    let native_state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || native_state.cancel(scan_id))
        .await
        .map_err(|_| "Impossible d'annuler le scan.".to_owned())?
}

#[tauri::command]
pub async fn scan_files(
    scan_id: u64,
    sort: String,
    page: usize,
    large_only: bool,
    filters: Option<FileFilters>,
    state: State<'_, NativeScanState>,
) -> Result<FilePage, String> {
    let native_state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        native_state.files(
            scan_id,
            &sort,
            page,
            large_only,
            &filters.unwrap_or_default(),
        )
    })
    .await
    .map_err(|_| "Impossible de lire les fichiers du scan.".to_owned())?
}
