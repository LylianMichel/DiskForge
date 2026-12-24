//! Dedicated report commands; selection and confirmation are native-only.
use diskforge_native::transfer::{NativeTransferState, reports};
use tauri::{AppHandle, Manager, State};

fn journal_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|dir| dir.join("transfer-journal.sqlite3"))
        .map_err(|_| "Dossier du journal indisponible.".into())
}

#[tauri::command]
pub async fn list_reports(app: AppHandle) -> Result<Vec<reports::ReportRow>, String> {
    let path = journal_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || reports::recent_reports(&path))
        .await
        .map_err(|_| "Lecture des rapports interrompue.".to_owned())?
}

#[tauri::command]
pub async fn export_report(
    app: AppHandle,
    id: u64,
    format: String,
    state: State<'_, NativeTransferState>,
) -> Result<Option<String>, String> {
    let format = reports::ReportFormat::try_from(format.as_str())?;
    #[cfg(not(windows))]
    {
        let _ = (app, id, format, state);
        Err("Export natif disponible uniquement sur Windows NTFS.".into())
    }
    #[cfg(windows)]
    {
        use tauri_plugin_dialog::{DialogExt, FilePath, MessageDialogButtons};
        let path = journal_path(&app)?;
        // Serialize with the existing native transfer operation; no competing
        // dialogs or writes from separate renderer invocations.
        let permit = state.begin_selection()?;
        tauri::async_runtime::spawn_blocking(move || {
            let _permit = permit;
            let dest = match app
                .dialog()
                .file()
                .set_title("DiskForge — choisissez le dossier de rapport")
                .set_can_create_directories(false)
                .blocking_pick_folder()
            {
                None => return Ok(None),
                Some(FilePath::Path(p)) => p,
                Some(_) => return Err("Chemin local requis.".into()),
            };
            let plan = reports::prepare_export(&path, id, format, dest)?;
            if !app
                .dialog()
                .message(plan.preview())
                .title("DiskForge — confirmer l’export")
                .buttons(MessageDialogButtons::OkCancel)
                .blocking_show()
            {
                return Ok(None);
            }
            plan.publish().map(Some)
        })
        .await
        .map_err(|_| "Export interrompu, résultat non confirmé.".to_owned())?
    }
}

#[tauri::command]
pub async fn list_sync_journal(app: AppHandle) -> Result<Vec<reports::ReportRow>, String> {
    let path = journal_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || reports::recent_sync_reports(&path))
        .await
        .map_err(|_| "Lecture du journal SyncForge interrompue.".to_owned())?
}

#[tauri::command]
pub async fn export_sync_journal(
    app: AppHandle,
    format: String,
    state: State<'_, NativeTransferState>,
) -> Result<Option<String>, String> {
    let format = reports::ReportFormat::try_from(format.as_str())?;
    #[cfg(not(windows))]
    {
        let _ = (app, format, state);
        Err("Export natif disponible uniquement sur Windows NTFS.".into())
    }
    #[cfg(windows)]
    {
        use tauri_plugin_dialog::{DialogExt, FilePath, MessageDialogButtons};
        let permit = state.begin_selection()?;
        let path = journal_path(&app)?;
        tauri::async_runtime::spawn_blocking(move || {
            let _permit = permit;
            let dest = match app.dialog().file().set_title("SyncForge — choisissez le dossier d’export").set_can_create_directories(false).blocking_pick_folder() {
                None => return Ok(None),
                Some(FilePath::Path(p)) => p,
                Some(_) => return Err("Chemin local requis.".into()),
            };
            let plan = reports::prepare_sync_journal_export(&path, format, dest)?;
            if !app.dialog().message(format!("Export des 100 dernières opérations SyncForge identifiées au maximum, hors historique non attribué.\n\n{}",plan.preview())).title("SyncForge — confirmer l’export du journal").buttons(MessageDialogButtons::OkCancel).blocking_show() {
                return Ok(None);
            }
            plan.publish().map(Some)
        }).await.map_err(|_| "Export interrompu, résultat non confirmé.".to_owned())?
    }
}

#[tauri::command]
pub async fn restore_report(
    app: AppHandle,
    id: u64,
    state: State<'_, NativeTransferState>,
) -> Result<Option<reports::ReportRow>, String> {
    run_restore(app, id, state, false).await
}

#[tauri::command]
pub async fn restore_sync_backup(
    app: AppHandle,
    id: u64,
    state: State<'_, NativeTransferState>,
) -> Result<Option<reports::ReportRow>, String> {
    run_restore(app, id, state, true).await
}

async fn run_restore(
    app: AppHandle,
    id: u64,
    state: State<'_, NativeTransferState>,
    sync_only: bool,
) -> Result<Option<reports::ReportRow>, String> {
    #[cfg(not(windows))]
    {
        let _ = (app, id, state, sync_only);
        Err("Restauration native disponible uniquement sur Windows NTFS.".into())
    }
    #[cfg(windows)]
    {
        use tauri_plugin_dialog::{DialogExt, FilePath, MessageDialogButtons};
        let permit = state.begin_selection()?;
        let path = journal_path(&app)?;
        tauri::async_runtime::spawn_blocking(move || {
            let _permit = permit;
            if sync_only {
                reports::validate_sync_restore_id(&path, id)?;
            }
            let backup = match app
                .dialog()
                .file()
                .set_title("DiskForge — choisissez la sauvegarde à vérifier")
                .blocking_pick_file()
            {
                None => return Ok(None),
                Some(FilePath::Path(p)) => p,
                Some(_) => return Err("Chemin local requis.".into()),
            };
            let dest = match app
                .dialog()
                .file()
                .set_title("DiskForge — choisissez un dossier de restauration vide")
                .set_can_create_directories(false)
                .blocking_pick_folder()
            {
                None => return Ok(None),
                Some(FilePath::Path(p)) => p,
                Some(_) => return Err("Chemin local requis.".into()),
            };
            let plan = if sync_only {
                reports::prepare_sync_restore(&path, id, backup, dest)?
            } else {
                reports::prepare_restore(&path, id, backup, dest)?
            };
            if !app
                .dialog()
                .message(plan.preview())
                .title(if sync_only {
                    "SyncForge — confirmer la récupération mono-fichier"
                } else {
                    "DiskForge — confirmer la copie de restauration"
                })
                .buttons(MessageDialogButtons::OkCancel)
                .blocking_show()
            {
                return Ok(None);
            }
            plan.publish(&path).map(Some)
        })
        .await
        .map_err(|_| "Restauration interrompue, résultat non confirmé.".to_owned())?
    }
}
