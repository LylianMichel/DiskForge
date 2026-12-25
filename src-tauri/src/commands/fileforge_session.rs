//! Layout-only preferences over an app-owned SQLite path. No root or path
//! argument, and deliberately no catalogue/scan/transfer state.
use diskforge_native::fileforge_session::{LayoutStore, SessionLayout};
use tauri::{AppHandle, Manager, State};

fn app_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map_err(|_| "Dossier de données local indisponible.".into())
}

#[tauri::command]
pub async fn fileforge_layout_load(
    app: AppHandle,
    state: State<'_, LayoutStore>,
) -> Result<Option<SessionLayout>, String> {
    let dir = app_dir(&app)?;
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.load(&dir))
        .await
        .map_err(|_| "Lecture de la disposition interrompue.".to_owned())?
}

#[tauri::command]
pub async fn fileforge_layout_save(
    app: AppHandle,
    state: State<'_, LayoutStore>,
    layout: SessionLayout,
) -> Result<(), String> {
    let dir = app_dir(&app)?;
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.save(&dir, layout))
        .await
        .map_err(|_| "Enregistrement de la disposition interrompu.".to_owned())?
}

#[tauri::command]
pub async fn fileforge_layout_clear(
    app: AppHandle,
    state: State<'_, LayoutStore>,
) -> Result<(), String> {
    let dir = app_dir(&app)?;
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.clear(&dir))
        .await
        .map_err(|_| "Effacement de la disposition interrompu.".to_owned())?
}
