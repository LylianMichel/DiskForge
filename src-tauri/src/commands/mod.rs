//! Native IPC: no renderer-supplied path, no filesystem plugin permissions.
pub mod directory_compare;
pub mod fileforge;
pub mod fileforge_edits;
pub mod fileforge_queue;
pub mod fileforge_resume;
pub mod fileforge_search;
pub mod fileforge_session;
#[cfg(windows)]
pub(crate) mod fileforge_txt;
pub mod games_discovery;
#[cfg(all(windows, feature = "homecloud-native"))]
pub mod homecloud;
pub(crate) mod reports;
pub(crate) mod scheduled_backup;
pub mod volume_browse;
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

fn transfer_journal_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|dir| dir.join("transfer-journal.sqlite3"))
        .map_err(|_| "Dossier du journal indisponible.".into())
}

#[tauri::command]
pub async fn choose_and_start_transfer(
    app: AppHandle,
    state: State<'_, diskforge_native::transfer::NativeTransferState>,
) -> Result<Option<diskforge_native::transfer::TransferSnapshot>, String> {
    run_native_copy(app, state, CopyMode::Standard).await
}

#[tauri::command]
pub async fn choose_and_start_distinct_copy(
    app: AppHandle,
    state: State<'_, diskforge_native::transfer::NativeTransferState>,
) -> Result<Option<diskforge_native::transfer::TransferSnapshot>, String> {
    run_native_copy(app, state, CopyMode::Distinct).await
}

#[tauri::command]
pub async fn choose_and_start_sync_backup(
    app: AppHandle,
    state: State<'_, diskforge_native::transfer::NativeTransferState>,
    quota_mib: u32,
) -> Result<Option<diskforge_native::transfer::TransferSnapshot>, String> {
    let quota = diskforge_native::transfer::BackupQuota::from_mib(quota_mib)?;
    run_native_copy(app, state, CopyMode::Backup(quota)).await
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum CopyMode {
    Standard,
    Distinct,
    Backup(diskforge_native::transfer::BackupQuota),
}

async fn run_native_copy(
    app: AppHandle,
    state: State<'_, diskforge_native::transfer::NativeTransferState>,
    mode: CopyMode,
) -> Result<Option<diskforge_native::transfer::TransferSnapshot>, String> {
    #[cfg(not(windows))]
    {
        let _ = (app, state, mode);
        return Err("Copie native V0.4 réservée à Windows NTFS local.".into());
    }
    #[cfg(windows)]
    {
        use tauri_plugin_dialog::MessageDialogButtons;
        let permit = state.begin_selection()?;
        let journal = transfer_journal_path(&app)?;
        tauri::async_runtime::spawn_blocking(move || {
            let source = match app
                .dialog()
                .file()
                .set_title("DiskForge — choisissez un fichier source")
                .blocking_pick_file()
            {
                None => return Ok(None),
                Some(FilePath::Path(p)) => p,
                Some(_) => return Err("Chemin local requis.".into()),
            };
            let dest = match app
                .dialog()
                .file()
                .set_title("DiskForge — choisissez le dossier cible")
                .set_can_create_directories(false)
                .blocking_pick_folder()
            {
                None => return Ok(None),
                Some(FilePath::Path(p)) => p,
                Some(_) => return Err("Chemin local requis.".into()),
            };
            let plan=match mode{
                CopyMode::Standard=>diskforge_native::transfer::prepare_transfer(source,dest)?,
                CopyMode::Distinct=>diskforge_native::transfer::prepare_distinct_transfer(source,dest)?,
                CopyMode::Backup(quota)=>diskforge_native::transfer::prepare_sync_backup_with_quota(source,dest,quota)?,
            };
            let (preview,title)=match mode{
                CopyMode::Standard=>(plan.preview(),"DiskForge — confirmer la copie"),
                CopyMode::Distinct=>(format!("Conserver une copie distincte : le nom proposé ci-dessous est figé. En cas de collision tardive la publication est refusée ; aucun remplacement ni changement de nom automatique.\n\n{}",plan.preview()),"SyncForge — confirmer la copie distincte"),
                CopyMode::Backup(quota)=>(format!("Sauvegarder un seul fichier (quota choisi : {} Mio de données logiques, marge de sécurité : 64 Kio) en copie distincte vérifiée. Le nom est figé ; aucun remplacement, aucune suppression, aucune sauvegarde complète de dossier. Le journal local conservera la preuve de copie.\n\n{}",quota.mib(),plan.preview()),"SyncForge — confirmer la sauvegarde mono-fichier"),
            };
            if !app
                .dialog()
                .message(preview)
                .title(title)
                .buttons(MessageDialogButtons::OkCancel)
                .blocking_show()
            {
                return Ok(None);
            }
            permit.start(plan, &journal).map(Some)
        })
        .await
        .map_err(|_| "Sélection du transfert interrompue.".to_owned())?
    }
}

#[tauri::command]
pub fn transfer_status(
    state: State<'_, diskforge_native::transfer::NativeTransferState>,
) -> Result<Option<diskforge_native::transfer::TransferSnapshot>, String> {
    state.snapshot()
}

#[tauri::command]
pub fn cancel_transfer(
    id: u64,
    state: State<'_, diskforge_native::transfer::NativeTransferState>,
) -> Result<(), String> {
    state.cancel(id)
}

#[tauri::command]
pub fn set_transfer_paused(
    id: u64,
    paused: bool,
    state: State<'_, diskforge_native::transfer::NativeTransferState>,
) -> Result<(), String> {
    state.set_paused(id, paused)
}

#[tauri::command]
pub async fn transfer_history(
    app: AppHandle,
) -> Result<Vec<diskforge_native::transfer::TransferRecord>, String> {
    let path = transfer_journal_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        diskforge_native::transfer::recent_transfers(&path)
    })
    .await
    .map_err(|_| "Lecture du journal interrompue.".to_owned())?
}

#[tauri::command]
pub async fn choose_game_library(
    app: AppHandle,
    client: diskforge_native::games::GameClient,
) -> Result<Option<diskforge_native::games::LibraryReport>, String> {
    #[cfg(not(windows))]
    {
        let _ = (app, client);
        Err("Inventaire natif des jeux réservé à Windows.".into())
    }
    #[cfg(windows)]
    {
        let folder = client.folder()?;
        tauri::async_runtime::spawn_blocking(move || {
            let _guard = games_discovery::LIBRARY_ACCESS
                .try_lock()
                .map_err(|_| "Une bibliothèque est déjà en cours de lecture.")?;
            let selection = app
                .dialog()
                .file()
                .set_title(format!("DiskForge — choisissez le dossier {folder}"))
                .set_can_create_directories(false)
                .blocking_pick_folder();
            match selection {
                None => Ok(None),
                Some(FilePath::Path(path)) => {
                    diskforge_native::games::inspect_selected_library(path, client).map(Some)
                }
                Some(_) => Err("Chemin local requis.".into()),
            }
        })
        .await
        .map_err(|_| "Lecture des bibliothèques interrompue.".to_owned())?
    }
}
