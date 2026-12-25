//! Candidate native-only bridge. Not registered in the invoke handler.
//! The future owner must retain the exact cancellation control and revoke it
//! on window lifecycle changes; that owner and real GUI recipe are still due.
//! No path, confirmation, or automatic launch originates in renderer IPC.

use diskforge_native::transfer::sync_schedule::ScheduleOptions;
use diskforge_native::transfer::{
    BackupQuota, NativeTransferState, TransferSnapshot, scheduled_backup::BackupScheduleControl,
    sync_schedule::NativeScheduleState,
};
use tauri::WebviewWindow;

pub(crate) const SCHEDULED_BACKUP_RUNTIME_ALLOWED: bool = false;
const UNAVAILABLE: &str = "Sauvegarde planifiée native indisponible : recette Windows en attente.";

#[cfg(windows)]
fn owned_window(window: &WebviewWindow) -> bool {
    SCHEDULED_BACKUP_RUNTIME_ALLOWED
        && window.hwnd().is_ok_and(|hwnd| !hwnd.0.is_null())
        && window
            .url()
            .is_ok_and(|url| super::fileforge_queue::trusted_origin(window.label(), &url))
}

/// Dormant native host candidate; there is deliberately no IPC handler,
/// renderer call site or state/startup registration. The future native owner
/// must supply the typed finite options, shared transfer/schedule state and
/// a cloned control kept for cancellation throughout this one-shot operation.
#[allow(dead_code)]
pub(crate) async fn choose_and_confirm_native_scheduled_backup(
    window: WebviewWindow,
    transfer: NativeTransferState,
    scheduler: NativeScheduleState,
    control: BackupScheduleControl,
    quota: BackupQuota,
    options: ScheduleOptions,
) -> Result<Option<TransferSnapshot>, String> {
    // Refuse before any data path, picker, state mutation or dispatch.
    if !SCHEDULED_BACKUP_RUNTIME_ALLOWED {
        return Err(UNAVAILABLE.into());
    }
    #[cfg(not(windows))]
    {
        let _ = (window, transfer, scheduler, control, quota, options);
        Err(UNAVAILABLE.into())
    }
    #[cfg(windows)]
    {
        use diskforge_native::transfer::scheduled_backup::choose_confirm_and_schedule_backup_native;
        use tauri::Manager;
        use tauri_plugin_dialog::{DialogExt, FilePath, MessageDialogButtons};

        if !owned_window(&window) {
            return Err(UNAVAILABLE.into());
        }
        let journal = super::transfer_journal_path(window.app_handle())?;
        tauri::async_runtime::spawn_blocking(move || {
            choose_confirm_and_schedule_backup_native(
                &transfer,
                &scheduler,
                &journal,
                &control,
                quota,
                options,
                || {
                    if !owned_window(&window) {
                        return Err(UNAVAILABLE.into());
                    }
                    let selected = window
                        .dialog()
                        .file()
                        .set_parent(&window)
                        .set_title("SyncForge — choisir un fichier source (aucune copie)")
                        .blocking_pick_file();
                    if !owned_window(&window) {
                        return Err(UNAVAILABLE.into());
                    }
                    match selected {
                        None => Ok(None),
                        Some(FilePath::Path(path)) => Ok(Some(path)),
                        Some(_) => Err("Chemin local requis.".into()),
                    }
                },
                || {
                    if !owned_window(&window) {
                        return Err(UNAVAILABLE.into());
                    }
                    let selected = window
                        .dialog()
                        .file()
                        .set_parent(&window)
                        .set_title("SyncForge — choisir le dossier cible (aucune copie)")
                        .set_can_create_directories(false)
                        .blocking_pick_folder();
                    if !owned_window(&window) {
                        return Err(UNAVAILABLE.into());
                    }
                    match selected {
                        None => Ok(None),
                        Some(FilePath::Path(path)) => Ok(Some(path)),
                        Some(_) => Err("Chemin local requis.".into()),
                    }
                },
                |preview| {
                    if !owned_window(&window) {
                        return false;
                    }
                    let accepted = window
                        .dialog()
                        .message(preview)
                        .title("SyncForge — confirmer la sauvegarde distincte planifiée")
                        .parent(&window)
                        .buttons(MessageDialogButtons::OkCancel)
                        .blocking_show();
                    accepted && owned_window(&window)
                },
            )
        })
        .await
        .map_err(|_| "Confirmation native de sauvegarde interrompue.".to_owned())?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scheduled_backup_runtime_is_hard_disabled() {
        assert!(!SCHEDULED_BACKUP_RUNTIME_ALLOWED);
    }
}
