//! Dormant FileForge resume candidate: only native dialogs may authorize a
//! new root. No renderer path, preview token, digest, or confirmation flag.
use diskforge_native::{
    fileforge_live::{EntryReference, LiveResumedSession, NativeFileForgeState},
    fileforge_session::{
        SessionLayout,
        resume::{PaneSession, ResumeStore},
    },
};
use serde::Deserialize;
use std::path as fs_path;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::{DialogExt, FilePath, MessageDialogButtons};

const RESUME_RUNTIME_ALLOWED: bool = false;

fn require_runtime() -> Result<(), String> {
    if !RESUME_RUNTIME_ALLOWED {
        return Err("La reprise de session FileForge n’est pas encore disponible.".into());
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResumeSaveRequest {
    root_id: String,
    layout: SessionLayout,
    tabs: Vec<PaneSession<EntryReference>>,
    #[serde(deserialize_with = "required_right")]
    right: Option<PaneSession<EntryReference>>,
}

fn required_right<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<PaneSession<EntryReference>>, D::Error> {
    Option::<PaneSession<EntryReference>>::deserialize(deserializer)
}

// Shared dialog/owner pipeline. It grants no renderer authority: production
// IPC checks its constant-false guard before this function. The separate
// fixture executable uses only its own verified app directory and chooser.
pub(crate) fn save_selected_session(
    app: &AppHandle,
    state: &NativeFileForgeState,
    dir: &fs_path::Path,
    request: ResumeSaveRequest,
    on_confirmed: impl FnOnce(),
) -> Result<bool, String> {
    if !app
        .dialog()
        .message(
            "Enregistrer cette session FileForge ? Les emplacements sont conservés sous forme d’empreintes locales salées, sans chemin en clair ni autorisation d’accès. Une reprise nécessite une nouvelle sélection native.",
        )
        .title("FileForge — confirmation de l’enregistrement de session")
        .buttons(MessageDialogButtons::OkCancel)
        .blocking_show()
    {
        return Ok(false);
    }
    on_confirmed();
    state.save_workspace_session(
        &ResumeStore::default(),
        dir,
        &request.root_id,
        request.layout,
        &request.tabs,
        request.right,
    )?;
    Ok(true)
}

pub(crate) fn pick_resume_folder(
    app: &AppHandle,
    initial: Option<&fs_path::Path>,
) -> Result<Option<fs_path::PathBuf>, String> {
    let chooser = app
        .dialog()
        .file()
        .set_title("FileForge — choisissez à nouveau exactement le dossier d’origine")
        .set_can_create_directories(false);
    let chooser = match initial {
        Some(directory) => chooser.set_directory(directory),
        None => chooser,
    };
    match chooser.blocking_pick_folder() {
        None => Ok(None),
        Some(FilePath::Path(selected)) => Ok(Some(selected)),
        Some(_) => Err("Seuls les dossiers locaux sont pris en charge.".into()),
    }
}

pub(crate) fn resume_selected_session(
    app: &AppHandle,
    state: &NativeFileForgeState,
    dir: &fs_path::Path,
    on_summary: impl FnOnce(),
    choose: impl FnOnce() -> Result<Option<fs_path::PathBuf>, String>,
) -> Result<Option<LiveResumedSession>, String> {
    state.resume_with_confirmation(
        &ResumeStore::default(),
        dir,
        |summary| {
            on_summary();
            let message = format!(
                "Reprendre la session enregistrée : {} onglet(s), {} visite(s) et {} favori(s). Choisissez ensuite vous-même exactement le dossier d’origine. Si le disque est absent ou un emplacement a changé, toute reprise est refusée et la session enregistrée reste intacte.",
                summary.layout.tabs.len(),
                summary.history_entries.iter().sum::<usize>(),
                summary.favorite_entries.iter().sum::<usize>(),
            );
            app.dialog()
                .message(message)
                .title("FileForge — reprendre la session enregistrée")
                .buttons(MessageDialogButtons::OkCancel)
                .blocking_show()
        },
        choose,
    )
}

#[tauri::command]
pub async fn fileforge_resume_save(
    app: AppHandle,
    state: State<'_, NativeFileForgeState>,
    request: ResumeSaveRequest,
) -> Result<bool, String> {
    require_runtime()?;
    let dir = app
        .path()
        .app_local_data_dir()
        .map_err(|_| "Dossier de données local indisponible.".to_owned())?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        save_selected_session(&app, &state, &dir, request, || {})
    })
    .await
    .map_err(|_| "Enregistrement de la session interrompu.".to_owned())?
}

#[tauri::command]
pub async fn fileforge_resume_choose(
    app: AppHandle,
    state: State<'_, NativeFileForgeState>,
) -> Result<Option<LiveResumedSession>, String> {
    require_runtime()?;
    let dir = app
        .path()
        .app_local_data_dir()
        .map_err(|_| "Dossier de données local indisponible.".to_owned())?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        resume_selected_session(&app, &state, &dir, || {}, || pick_resume_folder(&app, None))
    })
    .await
    .map_err(|_| "Reprise de la session interrompue.".to_owned())?
}

#[cfg(test)]
mod tests {
    #[test]
    fn resume_desktop_runtime_remains_refused() {
        assert!(super::require_runtime().is_err());
    }
}
