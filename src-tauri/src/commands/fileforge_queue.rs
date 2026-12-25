//! Candidate ordinary-file queue IPC, main WebviewWindow owner only.
//! No renderer-provided file path, native confirmation or implicit dispatch.
//! Activation remains blocked until an independently approved Windows recipe.
use diskforge_native::transfer::queue::owner::{Action, QueueOwner, QueueView};
use tauri::{State, Url, WebviewWindow};

// Both ordinary dev and release must refuse all queue IPC until review.
pub(crate) const QUEUE_RUNTIME_ALLOWED: bool = false;
const UNAVAILABLE: &str = "File native de copies indisponible : recette Windows en attente.";

pub(crate) fn trusted_origin(label: &str, url: &Url) -> bool {
    crate::services::homecloud_guard::trusted_origin(
        label,
        url.scheme(),
        url.host_str(),
        url.port(),
        url.username(),
        url.password().is_some(),
        tauri::is_dev() && cfg!(debug_assertions),
    )
}
fn trusted(window: &WebviewWindow) -> bool {
    if !QUEUE_RUNTIME_ALLOWED || !cfg!(windows) {
        return false;
    }
    window
        .url()
        .is_ok_and(|url| trusted_origin(window.label(), &url))
}
#[cfg(windows)]
fn owned_window(window: &WebviewWindow) -> bool {
    trusted(window) && window.hwnd().is_ok_and(|hwnd| !hwnd.0.is_null())
}

#[tauri::command]
pub fn fileforge_queue_snapshot(
    window: WebviewWindow,
    state: State<'_, QueueOwner>,
) -> Result<QueueView, String> {
    if !trusted(&window) {
        return Err(UNAVAILABLE.into());
    }
    state.snapshot(true)
}

#[tauri::command]
pub async fn fileforge_queue_pick(
    window: WebviewWindow,
    state: State<'_, QueueOwner>,
    epoch: u64,
    revision: u64,
) -> Result<QueueView, String> {
    #[cfg(not(windows))]
    {
        let _ = (window, state, epoch, revision);
        Err(UNAVAILABLE.into())
    }
    #[cfg(windows)]
    {
        use tauri_plugin_dialog::{DialogExt, FilePath};
        if !owned_window(&window) {
            return Err(UNAVAILABLE.into());
        }
        let lease = state.begin(true, epoch, revision, Action::Pick)?;
        tauri::async_runtime::spawn_blocking(move || {
            lease.check(owned_window(&window))?;
            let selection = window
                .dialog()
                .file()
                .set_parent(&window)
                .set_title("FileForge — choisir un fichier à mettre en attente (aucune copie)")
                .blocking_pick_file();
            lease.check(owned_window(&window))?;
            let source = match selection {
                None => return lease.finish(owned_window(&window)),
                Some(FilePath::Path(p)) => p,
                Some(_) => return Err("Chemin local requis.".into()),
            };
            let selection = window
                .dialog()
                .file()
                .set_parent(&window)
                .set_title("FileForge — choisir un dossier cible (aucune copie)")
                .set_can_create_directories(false)
                .blocking_pick_folder();
            lease.check(owned_window(&window))?;
            let dest = match selection {
                None => return lease.finish(owned_window(&window)),
                Some(FilePath::Path(p)) => p,
                Some(_) => return Err("Chemin local requis.".into()),
            };
            let plan = diskforge_native::transfer::prepare_transfer(source, dest)
                .map_err(|_| "Sélection native refusée : vérifier le type, les droits, la collision et l’espace disponible.".to_owned())?;
            lease.enqueue(plan, owned_window(&window))
        })
        .await
        .map_err(|_| "Sélection native de file interrompue.".to_owned())?
    }
}

#[tauri::command]
pub async fn fileforge_queue_dispatch(
    window: WebviewWindow,
    state: State<'_, QueueOwner>,
    epoch: u64,
    revision: u64,
    id: u64,
) -> Result<QueueView, String> {
    #[cfg(not(windows))]
    {
        let _ = (window, state, epoch, revision, id);
        Err(UNAVAILABLE.into())
    }
    #[cfg(windows)]
    {
        use tauri::Manager;
        use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
        if !owned_window(&window) {
            return Err(UNAVAILABLE.into());
        }
        let lease = state.begin(true, epoch, revision, Action::Dispatch(id))?;
        let journal = super::transfer_journal_path(window.app_handle())?;
        tauri::async_runtime::spawn_blocking(move || {
            lease.dispatch(
                &journal,
                owned_window(&window),
                |preview| {
                    if !owned_window(&window) {
                        return false;
                    }
                    window
                        .dialog()
                        .message(preview)
                        .title("FileForge — confirmer cette copie en attente")
                        .parent(&window)
                        .buttons(MessageDialogButtons::OkCancel)
                        .blocking_show()
                },
                || owned_window(&window),
            )
        })
        .await
        .map_err(|_| "Confirmation native de file interrompue.".to_owned())?
    }
}

#[tauri::command]
pub fn fileforge_queue_cancel(
    window: WebviewWindow,
    state: State<'_, QueueOwner>,
    epoch: u64,
    revision: u64,
    id: u64,
) -> Result<QueueView, String> {
    if !trusted(&window) {
        return Err(UNAVAILABLE.into());
    }
    state
        .begin(true, epoch, revision, Action::Cancel(id))?
        .cancel(trusted(&window))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn candidate_runtime_remains_disabled() {
        assert!(!QUEUE_RUNTIME_ALLOWED);
    }
}
