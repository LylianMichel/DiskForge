//! Native IPC: no renderer-supplied path, no filesystem plugin permissions.
use diskforge_native::{
    FileFilters, FilePage, NativeScanState, NativeVolume, ScanSnapshot, ScanStart,
};
use tauri::{AppHandle, Manager, State};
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

fn cache_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|dir| dir.join("scan-cache.sqlite3"))
        .map_err(|_| "Dossier de données local indisponible.".into())
}

#[tauri::command]
pub async fn save_scan_cache(
    app: AppHandle,
    scan_id: u64,
    state: State<'_, NativeScanState>,
) -> Result<(), String> {
    let path = cache_path(&app)?;
    let native_state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || native_state.save_cache(scan_id, &path))
        .await
        .map_err(|_| "Enregistrement du cache interrompu.".to_owned())?
}

#[tauri::command]
pub async fn load_scan_cache(
    app: AppHandle,
    state: State<'_, NativeScanState>,
) -> Result<Option<ScanSnapshot>, String> {
    let path = cache_path(&app)?;
    let native_state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || native_state.load_cache(&path))
        .await
        .map_err(|_| "Lecture du cache interrompue.".to_owned())?
}

#[tauri::command]
pub async fn clear_scan_cache(
    app: AppHandle,
    state: State<'_, NativeScanState>,
) -> Result<(), String> {
    let path = cache_path(&app)?;
    let native_state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || native_state.clear_cache(&path))
        .await
        .map_err(|_| "Effacement du cache interrompu.".to_owned())?
}

#[tauri::command]
pub async fn start_duplicates(
    scan_id: u64,
    state: State<'_, NativeScanState>,
) -> Result<diskforge_native::DuplicateSummary, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.start_duplicates(scan_id))
        .await
        .map_err(|_| "Démarrage interrompu.".to_owned())?
}
#[tauri::command]
pub async fn duplicate_summary(
    job_id: u64,
    state: State<'_, NativeScanState>,
) -> Result<diskforge_native::DuplicateSummary, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.duplicate_summary(job_id))
        .await
        .map_err(|_| "Lecture interrompue.".to_owned())?
}
#[tauri::command]
pub async fn cancel_duplicates(
    job_id: u64,
    state: State<'_, NativeScanState>,
) -> Result<(), String> {
    state.cancel_duplicates(job_id)
}
#[tauri::command]
pub async fn duplicate_groups(
    job_id: u64,
    page: usize,
    state: State<'_, NativeScanState>,
) -> Result<diskforge_native::DuplicatePage, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.duplicate_groups(job_id, page))
        .await
        .map_err(|_| "Lecture interrompue.".to_owned())?
}
#[tauri::command]
pub async fn duplicate_paths(
    job_id: u64,
    group_index: usize,
    page: usize,
    state: State<'_, NativeScanState>,
) -> Result<diskforge_native::DuplicatePaths, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.duplicate_paths(job_id, group_index, page))
        .await
        .map_err(|_| "Lecture interrompue.".to_owned())?
}

#[tauri::command]
pub async fn review_duplicate_group(
    job_id: u64,
    group_index: usize,
    keep_index: Option<usize>,
    confirmed: bool,
    state: State<'_, NativeScanState>,
) -> Result<diskforge_native::GroupDecision, String> {
    state.review_duplicate_group(job_id, group_index, keep_index, confirmed)
}
