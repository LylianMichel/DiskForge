//! Native-only folder picker, explicit confirmation and read-only verification.
#[cfg(windows)]
use diskforge_native::transfer::directory_compare::prepare_directory_comparison;
use diskforge_native::transfer::{
    NativeTransferState,
    directory_compare::{DirectoryComparisonReport, NativeDirectoryComparisonState},
};
use tauri::{AppHandle, State};
#[cfg(windows)]
use tauri_plugin_dialog::{DialogExt, FilePath, MessageDialogButtons};

#[tauri::command]
pub async fn choose_and_compare_directories(
    app: AppHandle,
    state: State<'_, NativeDirectoryComparisonState>,
    transfer: State<'_, NativeTransferState>,
) -> Result<Option<DirectoryComparisonReport>, String> {
    #[cfg(not(windows))]
    {
        let _ = (app, state, transfer);
        return Err("Comparaison native réservée à Windows NTFS local.".into());
    }
    #[cfg(windows)]
    {
        // Hold the existing transfer picker reservation through comparison; no
        // application's own transfer can run concurrently in a selected folder.
        let transfer_permit = transfer.begin_selection()?;
        let permit = state.begin()?;
        tauri::async_runtime::spawn_blocking(move || {
            let _transfer_permit = transfer_permit;
            let reference = match app
                .dialog()
                .file()
                .set_title("DiskForge — choisissez le dossier de référence")
                .set_can_create_directories(false)
                .blocking_pick_folder()
            {
                None => return Ok(None),
                Some(FilePath::Path(path)) => path,
                Some(_) => return Err("Chemin local requis.".into()),
            };
            if permit.is_cancelled() {
                return Ok(None);
            }
            let destination = match app
                .dialog()
                .file()
                .set_title("DiskForge — choisissez le dossier à comparer")
                .set_can_create_directories(false)
                .blocking_pick_folder()
            {
                None => return Ok(None),
                Some(FilePath::Path(path)) => path,
                Some(_) => return Err("Chemin local requis.".into()),
            };
            if permit.is_cancelled() {
                return Ok(None);
            }
            let plan = prepare_directory_comparison(reference, destination)?;
            if !app
                .dialog()
                .message(plan.preview())
                .title("DiskForge — confirmer la comparaison en lecture seule")
                .buttons(MessageDialogButtons::OkCancel)
                .blocking_show()
            {
                return Ok(None);
            }
            if permit.is_cancelled() {
                return Ok(None);
            }
            permit.execute(plan).map(Some)
        })
        .await
        .map_err(|_| "Comparaison interrompue ; aucun résultat confirmé.".to_owned())?
    }
}

#[tauri::command]
pub fn cancel_directory_comparison(
    state: State<'_, NativeDirectoryComparisonState>,
) -> Result<(), String> {
    state.cancel()
}

/// Live manual SyncForge comparison. Reuses existing native selection,
/// content manifest limits, transfer reservation and cancellation permit.
#[tauri::command]
pub async fn choose_and_preview_local_sync(
    app: AppHandle,
    state: State<'_, NativeDirectoryComparisonState>,
    transfer: State<'_, NativeTransferState>,
) -> Result<Option<diskforge_native::transfer::sync_preview::LocalSyncPreview>, String> {
    run_local_sync(app, state, transfer, false).await
}

#[tauri::command]
pub async fn choose_and_record_local_sync(
    app: AppHandle,
    state: State<'_, NativeDirectoryComparisonState>,
    transfer: State<'_, NativeTransferState>,
) -> Result<Option<diskforge_native::transfer::sync_preview::LocalSyncPreview>, String> {
    run_local_sync(app, state, transfer, true).await
}

async fn run_local_sync(
    app: AppHandle,
    state: State<'_, NativeDirectoryComparisonState>,
    transfer: State<'_, NativeTransferState>,
    persist: bool,
) -> Result<Option<diskforge_native::transfer::sync_preview::LocalSyncPreview>, String> {
    #[cfg(not(windows))]
    {
        let _ = (app, state, transfer, persist);
        return Err("Aperçu SyncForge natif réservé à Windows NTFS local.".into());
    }
    #[cfg(windows)]
    {
        use tauri::Manager;
        let transfer_permit = transfer.begin_selection()?;
        let permit = state.begin()?;
        tauri::async_runtime::spawn_blocking(move || {
            let _transfer_permit = transfer_permit;
            let Some(plan)=select_local_sync_pair(&app,&permit)? else{return Ok(None);};
            let text=if persist{
                format!("{}\n\nEnregistrer les versions dans l'index SQLite local : empreintes des noms et du contenu principal, types, tailles et révisions. Aucun nom en clair ni contenu de fichier stocké. Les empreintes restent sensibles. Historique conservé localement jusqu'à effacement explicite, aucune synchronisation réseau.",plan.sync_preview_text())
            }else{plan.sync_preview_text()};
            if !app
                .dialog()
                .message(text)
                .title("SyncForge — confirmer l'aperçu en lecture seule")
                .buttons(MessageDialogButtons::OkCancel)
                .blocking_show()
            {
                return Ok(None);
            }
            if permit.is_cancelled() {
                return Ok(None);
            }
            if persist {
                let db=app.path().app_local_data_dir().map_err(|_|"Dossier de données local indisponible.")?.join("sync-versions.sqlite3");
                permit.record_sync(plan,&db).map(Some)
            }else{permit.preview_sync(plan).map(Some)}
        })
        .await
        .map_err(|_| "Aperçu interrompu ; aucun résultat confirmé.".to_owned())?
    }
}

#[cfg(windows)]
fn select_local_sync_pair(
    app: &AppHandle,
    permit: &diskforge_native::transfer::directory_compare::DirectoryComparisonPermit,
) -> Result<
    Option<diskforge_native::transfer::directory_compare::PreparedDirectoryComparison>,
    String,
> {
    use diskforge_native::transfer::directory_compare::prepare_local_sync_preview;
    let source = match app
        .dialog()
        .file()
        .set_title("SyncForge — choisissez le dossier source")
        .set_can_create_directories(false)
        .blocking_pick_folder()
    {
        None => return Ok(None),
        Some(FilePath::Path(path)) => path,
        Some(_) => return Err("Chemin local requis.".into()),
    };
    if permit.is_cancelled() {
        return Ok(None);
    }
    let destination = match app
        .dialog()
        .file()
        .set_title("SyncForge — choisissez le dossier destination à comparer")
        .set_can_create_directories(false)
        .blocking_pick_folder()
    {
        None => return Ok(None),
        Some(FilePath::Path(path)) => path,
        Some(_) => return Err("Chemin local requis.".into()),
    };
    if permit.is_cancelled() {
        return Ok(None);
    }
    let plan = prepare_local_sync_preview(source, destination)?;
    if permit.is_cancelled() {
        return Ok(None);
    }
    Ok(Some(plan))
}

#[tauri::command]
pub async fn choose_and_watch_local_sync(
    app: AppHandle,
    state: State<'_, NativeDirectoryComparisonState>,
    transfer: State<'_, NativeTransferState>,
) -> Result<Option<diskforge_native::transfer::sync_watch::WatchReport>, String> {
    #[cfg(not(windows))]
    {
        let _ = (app, state, transfer);
        return Err("Surveillance SyncForge réservée à Windows NTFS local.".into());
    }
    #[cfg(windows)]
    {
        use tauri::Manager;
        let transfer_permit = transfer.begin_selection()?;
        let permit = state.begin()?;
        tauri::async_runtime::spawn_blocking(move || {
            let _transfer_permit = transfer_permit;
            let Some(plan) = select_local_sync_pair(&app, &permit)? else {
                return Ok(None);
            };
            if !app
                .dialog()
                .message(plan.watch_text())
                .title("SyncForge — confirmer la surveillance temporaire")
                .buttons(MessageDialogButtons::OkCancel)
                .blocking_show()
            {
                return Ok(None);
            }
            if permit.is_cancelled() {
                return Ok(None);
            }
            let db = app
                .path()
                .app_local_data_dir()
                .map_err(|_| "Dossier de données local indisponible.")?
                .join("sync-versions.sqlite3");
            permit.watch_sync(plan, &db).map(Some)
        })
        .await
        .map_err(|_| "Surveillance interrompue ; consulter l'historique local.".to_owned())?
    }
}

#[tauri::command]
pub async fn choose_and_schedule_local_sync(
    app: AppHandle,
    state: State<'_, NativeDirectoryComparisonState>,
    transfer: State<'_, NativeTransferState>,
    scheduler: State<'_, diskforge_native::transfer::sync_schedule::NativeScheduleState>,
    delay_seconds: u32,
    rate_mib: u32,
) -> Result<Option<diskforge_native::transfer::sync_schedule::ScheduleReport>, String> {
    let options =
        diskforge_native::transfer::sync_schedule::ScheduleOptions::new(delay_seconds, rate_mib)?;
    #[cfg(not(windows))]
    {
        let _ = (app, state, transfer, scheduler, options);
        return Err("Planification réservée à Windows NTFS local.".into());
    }
    #[cfg(windows)]
    {
        use tauri::Manager;
        let transfer_permit = transfer.begin_selection()?;
        let permit = state.begin()?;
        let scheduler = scheduler.inner().clone();
        tauri::async_runtime::spawn_blocking(move || {
            let _transfer_permit = transfer_permit;
            let Some(plan) = select_local_sync_pair(&app, &permit)? else {
                return Ok(None);
            };
            let text = plan.schedule_text(options);
            if !app
                .dialog()
                .message(text)
                .title("SyncForge — confirmer l’observation planifiée")
                .buttons(MessageDialogButtons::OkCancel)
                .blocking_show()
            {
                return Ok(None);
            }
            if permit.is_cancelled() {
                return Ok(None);
            }
            let scheduled = scheduler.begin(options)?;
            let db = app
                .path()
                .app_local_data_dir()
                .map_err(|_| "Dossier des données locales indisponible.")?
                .join("sync-versions.sqlite3");
            permit
                .schedule_sync(plan, &db, scheduled, options)
                .map(Some)
        })
        .await
        .map_err(|_| "Planification interrompue ; vérifier l’historique local.".to_owned())?
    }
}

#[tauri::command]
pub fn set_sync_schedule_paused(
    paused: bool,
    scheduler: State<'_, diskforge_native::transfer::sync_schedule::NativeScheduleState>,
) -> Result<(), String> {
    scheduler.set_paused(paused)
}

/// Read-only comparison against previous common observations. No renderer path,
/// no filesystem or index write, no new authority.
#[tauri::command]
pub async fn choose_and_inspect_sync_conflicts(
    app: AppHandle,
    state: State<'_, NativeDirectoryComparisonState>,
    transfer: State<'_, NativeTransferState>,
) -> Result<Option<diskforge_native::transfer::sync_conflicts::ConflictReport>, String> {
    #[cfg(not(windows))]
    {
        let _ = (app, state, transfer);
        return Err("Conflits SyncForge réservés à Windows NTFS local.".into());
    }
    #[cfg(windows)]
    {
        use tauri::Manager;
        let transfer_permit = transfer.begin_selection()?;
        let permit = state.begin()?;
        tauri::async_runtime::spawn_blocking(move || {
            let _transfer_permit = transfer_permit;
            let Some(plan) = select_local_sync_pair(&app, &permit)? else {
                return Ok(None);
            };
            if !app
                .dialog()
                .message(plan.conflict_text())
                .title("SyncForge — confirmer l'analyse des conflits")
                .buttons(MessageDialogButtons::OkCancel)
                .blocking_show()
            {
                return Ok(None);
            }
            if permit.is_cancelled() {
                return Ok(None);
            }
            let db = app
                .path()
                .app_local_data_dir()
                .map_err(|_| "Dossier de données local indisponible.")?
                .join("sync-versions.sqlite3");
            permit.inspect_sync_conflicts(plan, &db).map(Some)
        })
        .await
        .map_err(|_| "Analyse des conflits interrompue ; aucun résultat confirmé.".to_owned())?
    }
}

// Explicit app-owned history purge only, not a filesystem operation on a user folder.
#[tauri::command]
pub async fn clear_local_sync_history(
    app: AppHandle,
    state: State<'_, NativeDirectoryComparisonState>,
) -> Result<bool, String> {
    #[cfg(not(windows))]
    {
        let _ = (app, state);
        return Err("Historique SyncForge réservé à Windows.".into());
    }
    #[cfg(windows)]
    {
        use tauri::Manager;
        let permit = state.begin()?;
        tauri::async_runtime::spawn_blocking(move||{
            if !app.dialog().message("Effacer toutes les observations et versions locales SyncForge ? Aucun fichier original, copie ou sauvegarde ne sera modifié. Cette action est irréversible pour l'historique.").title("SyncForge — effacer l'historique local").buttons(MessageDialogButtons::OkCancel).blocking_show(){return Ok(false);}
            if permit.is_cancelled(){return Ok(false);}
            let db=app.path().app_local_data_dir().map_err(|_|"Dossier de données local indisponible.")?.join("sync-versions.sqlite3");
            diskforge_native::transfer::sync_versions::clear(&db)?;
            Ok(true)
        }).await.map_err(|_|"Effacement de l'historique interrompu.".to_owned())?
    }
}
