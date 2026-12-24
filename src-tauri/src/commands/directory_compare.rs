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
