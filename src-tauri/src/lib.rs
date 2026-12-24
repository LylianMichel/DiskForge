mod adapters;
mod commands;
pub mod domain;
pub mod services;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(diskforge_native::fileforge_search::NativeFileForgeSearchState::default())
        .manage(diskforge_native::NativeScanState::default())
        .manage(diskforge_native::volume_browse::NativeVolumeBrowseState::default())
        .manage(diskforge_native::fileforge_live::NativeFileForgeState::default())
        .manage(diskforge_native::transfer::NativeTransferState::default())
        .manage(
            diskforge_native::transfer::directory_compare::NativeDirectoryComparisonState::default(
            ),
        )
        .manage(diskforge_native::transfer::sync_schedule::NativeScheduleState::default())
        .invoke_handler(tauri::generate_handler![
            commands::fileforge_search::fileforge_search_enable,
            commands::fileforge_search::fileforge_search_query,
            commands::fileforge_search::fileforge_search_directories,
            commands::fileforge_search::fileforge_search_set_exclusion,
            commands::fileforge_search::fileforge_search_clear,
            commands::list_native_volumes,
            commands::choose_and_start_scan,
            commands::scan_snapshot,
            commands::scan_files,
            commands::save_scan_cache,
            commands::load_scan_cache,
            commands::clear_scan_cache,
            commands::cancel_native_scan,
            commands::start_duplicates,
            commands::duplicate_summary,
            commands::cancel_duplicates,
            commands::duplicate_groups,
            commands::duplicate_paths,
            commands::review_duplicate_group,
            commands::choose_and_start_transfer,
            commands::choose_and_start_distinct_copy,
            commands::choose_and_start_sync_backup,
            commands::transfer_status,
            commands::cancel_transfer,
            commands::set_transfer_paused,
            commands::transfer_history,
            commands::directory_compare::choose_and_compare_directories,
            commands::directory_compare::choose_and_preview_local_sync,
            commands::directory_compare::choose_and_record_local_sync,
            commands::directory_compare::choose_and_watch_local_sync,
            commands::directory_compare::choose_and_schedule_local_sync,
            commands::directory_compare::set_sync_schedule_paused,
            commands::directory_compare::choose_and_inspect_sync_conflicts,
            commands::directory_compare::clear_local_sync_history,
            commands::directory_compare::cancel_directory_comparison,
            commands::choose_game_library,
            commands::games_discovery::discover_game_libraries,
            commands::reports::list_reports,
            commands::reports::export_report,
            commands::reports::restore_report,
            commands::reports::restore_sync_backup,
            commands::reports::list_sync_journal,
            commands::reports::export_sync_journal,
            commands::fileforge::choose_fileforge_root,
            commands::fileforge::fileforge_list,
            commands::fileforge::fileforge_inspect,
            commands::fileforge::fileforge_breadcrumb,
            commands::fileforge::fileforge_close,
            commands::volume_browse::fileforge_volume_options,
            commands::volume_browse::fileforge_select_volume,
            commands::volume_browse::fileforge_volume_list,
            commands::volume_browse::fileforge_volume_inspect,
            commands::volume_browse::fileforge_volume_breadcrumb,
            commands::volume_browse::fileforge_volume_close,
            commands::fileforge_edits::fileforge_edit_native,
        ])
        .run(tauri::generate_context!())
        .expect("Impossible de lancer DiskForge");
}
