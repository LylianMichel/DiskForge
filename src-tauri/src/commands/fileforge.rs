//! Native root chooser and read-only FileForge IPC. No renderer path parameter.
use diskforge_native::{
    NativeScanState,
    fileforge_live::{
        AnalysisOrigin, Breadcrumb, CataloguePage, EntryMetadata, EntryReference, LiveSelection,
        NativeFileForgeState, PageRequest,
    },
};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::{DialogExt, FilePath};

#[tauri::command]
pub async fn choose_fileforge_root(
    app: AppHandle,
    origin: Option<AnalysisOrigin>,
    state: State<'_, NativeFileForgeState>,
    scans: State<'_, NativeScanState>,
) -> Result<Option<LiveSelection>, String> {
    let permit = state.begin_selection()?;
    let scans = scans.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let title = if origin.is_some() {
            "FileForge — sélectionnez à nouveau la racine du scan natif"
        } else {
            "FileForge — choisissez un dossier local (lecture seule)"
        };
        match app
            .dialog()
            .file()
            .set_title(title)
            .set_can_create_directories(false)
            .blocking_pick_folder()
        {
            None => Ok(None),
            Some(FilePath::Path(selected)) => permit.finish(&selected, origin, &scans).map(Some),
            Some(_) => Err("Seuls les dossiers locaux sont pris en charge.".into()),
        }
    })
    .await
    .map_err(|_| "Sélection FileForge interrompue.".to_owned())?
}

#[tauri::command]
pub async fn fileforge_list(
    request: PageRequest,
    state: State<'_, NativeFileForgeState>,
) -> Result<CataloguePage, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.list(request))
        .await
        .map_err(|_| "Lecture FileForge interrompue.".to_owned())?
}

#[tauri::command]
pub async fn fileforge_inspect(
    entry: EntryReference,
    state: State<'_, NativeFileForgeState>,
) -> Result<EntryMetadata, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.inspect(entry))
        .await
        .map_err(|_| "Lecture des métadonnées interrompue.".to_owned())?
}

#[tauri::command]
pub async fn fileforge_breadcrumb(
    root_id: String,
    parent: Option<EntryReference>,
    state: State<'_, NativeFileForgeState>,
) -> Result<Vec<Breadcrumb>, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.breadcrumb(root_id, parent))
        .await
        .map_err(|_| "Lecture du fil d’Ariane interrompue.".to_owned())?
}

#[tauri::command]
pub async fn fileforge_close(
    root_id: String,
    state: State<'_, NativeFileForgeState>,
) -> Result<(), String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.close(root_id))
        .await
        .map_err(|_| "Fermeture de la sélection interrompue.".to_owned())?
}
