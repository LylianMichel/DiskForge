//! Metadata-only projection over existing scan. No path, scanner start or disk writes.
use diskforge_native::{
    NativeScanState,
    fileforge_live::NativeFileForgeState,
    fileforge_search::{
        DirectoryChoices, NativeFileForgeSearchState, SearchPage, SearchQuery, SearchScope,
    },
};
use tauri::State;

#[tauri::command]
pub async fn fileforge_search_enable(
    root_id: String,
    scan_id: u64,
    search: State<'_, NativeFileForgeSearchState>,
    fileforge: State<'_, NativeFileForgeState>,
    scans: State<'_, NativeScanState>,
) -> Result<SearchScope, String> {
    let (search, fileforge, scans) = (
        search.inner().clone(),
        fileforge.inner().clone(),
        scans.inner().clone(),
    );
    tauri::async_runtime::spawn_blocking(move || {
        search.enable(root_id, scan_id, &fileforge, &scans)
    })
    .await
    .map_err(|_| "Activation de la recherche interrompue.".to_owned())?
}

#[tauri::command]
pub async fn fileforge_search_query(
    request: SearchQuery,
    job_id: u64,
    search: State<'_, NativeFileForgeSearchState>,
    fileforge: State<'_, NativeFileForgeState>,
    scans: State<'_, NativeScanState>,
) -> Result<SearchPage, String> {
    let (search, fileforge, scans) = (
        search.inner().clone(),
        fileforge.inner().clone(),
        scans.inner().clone(),
    );
    tauri::async_runtime::spawn_blocking(move || search.query(request, job_id, &fileforge, &scans))
        .await
        .map_err(|_| "Recherche interrompue.".to_owned())?
}

#[tauri::command]
pub async fn fileforge_search_directories(
    scope: SearchScope,
    page: usize,
    search: State<'_, NativeFileForgeSearchState>,
    fileforge: State<'_, NativeFileForgeState>,
    scans: State<'_, NativeScanState>,
) -> Result<DirectoryChoices, String> {
    let (search, fileforge, scans) = (
        search.inner().clone(),
        fileforge.inner().clone(),
        scans.inner().clone(),
    );
    tauri::async_runtime::spawn_blocking(move || {
        search.directories(scope, page, &fileforge, &scans)
    })
    .await
    .map_err(|_| "Lecture des dossiers interrompue.".to_owned())?
}

#[tauri::command]
pub async fn fileforge_search_set_exclusion(
    scope: SearchScope,
    directory_index: usize,
    excluded: bool,
    search: State<'_, NativeFileForgeSearchState>,
    fileforge: State<'_, NativeFileForgeState>,
    scans: State<'_, NativeScanState>,
) -> Result<SearchScope, String> {
    let (search, fileforge, scans) = (
        search.inner().clone(),
        fileforge.inner().clone(),
        scans.inner().clone(),
    );
    tauri::async_runtime::spawn_blocking(move || {
        search.set_exclusion(scope, directory_index, excluded, &fileforge, &scans)
    })
    .await
    .map_err(|_| "Exclusion interrompue.".to_owned())?
}

#[tauri::command]
pub async fn fileforge_search_clear(
    scope: SearchScope,
    search: State<'_, NativeFileForgeSearchState>,
) -> Result<(), String> {
    let search = search.inner().clone();
    tauri::async_runtime::spawn_blocking(move || search.clear(scope))
        .await
        .map_err(|_| "Effacement de la projection interrompu.".to_owned())?
}

#[tauri::command]
pub async fn fileforge_search_cancel(
    scope: SearchScope,
    job_id: u64,
    search: State<'_, NativeFileForgeSearchState>,
) -> Result<(), String> {
    let search = search.inner().clone();
    tauri::async_runtime::spawn_blocking(move || search.cancel(scope, job_id))
        .await
        .map_err(|_| "Annulation de la recherche interrompue.".to_owned())?
}
