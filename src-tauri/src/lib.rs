mod adapters;
mod commands;
pub mod domain;
pub mod services;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use diskforge_native::transfer::{NativeTransferState, queue::owner::QueueOwner};
    use tauri::Manager;
    let transfer = NativeTransferState::default();
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(diskforge_native::fileforge_search::NativeFileForgeSearchState::default())
        .manage(diskforge_native::fileforge_session::LayoutStore::default())
        .manage(diskforge_native::NativeScanState::default())
        .manage(diskforge_native::volume_browse::NativeVolumeBrowseState::default())
        .manage(diskforge_native::fileforge_live::NativeFileForgeState::default())
        .manage(QueueOwner::new(transfer.clone()))
        .manage(transfer)
        .manage(
            diskforge_native::transfer::directory_compare::NativeDirectoryComparisonState::default(
            ),
        )
        .manage(diskforge_native::transfer::sync_schedule::NativeScheduleState::default());
    #[cfg(windows)]
    let builder = builder.manage(commands::fileforge_txt::TxtOwnerState::default());
    // The dormant path adds no visible menu, menu handler or navigation hook.
    #[cfg(windows)]
    let builder = if commands::fileforge_txt::TXT_COMMAND_ALLOWED {
        builder
            .plugin(commands::fileforge_txt::navigation_plugin())
            .menu(|app| {
                tauri::menu::MenuBuilder::new(app)
                    .text(
                        commands::fileforge_txt::TXT_MENU_SIGNAL_ID,
                        "Vérifier un texte…",
                    )
                    .build()
            })
            .on_menu_event(|app, event| {
                if !commands::fileforge_txt::TXT_COMMAND_ALLOWED {
                    return;
                }
                if event.id() == commands::fileforge_txt::TXT_MENU_SIGNAL_ID {
                    commands::fileforge_txt::menu_signal(app);
                }
            })
    } else {
        builder
    };
    #[cfg(all(windows, feature = "homecloud-native"))]
    let builder = builder.manage(services::homecloud_host::HomeCloudState::default());
    builder
        .on_page_load(|webview, payload| {
            let finished = payload.event() == tauri::webview::PageLoadEvent::Finished;
            #[cfg(windows)]
            if commands::fileforge_txt::TXT_COMMAND_ALLOWED {
                if let Some(owner) = webview.try_state::<commands::fileforge_txt::TxtOwnerState>() {
                    commands::fileforge_txt::page_load(
                        &owner,
                        webview.label(),
                        finished,
                        payload.url(),
                    );
                }
            }
            // No state lookup, queue lock, or lifecycle operation while dormant.
            if commands::fileforge_queue::QUEUE_RUNTIME_ALLOWED {
                if let Some(state) = webview.try_state::<QueueOwner>() {
                    state.page_load(
                        webview.label(),
                        finished,
                        commands::fileforge_queue::trusted_origin(webview.label(), payload.url()),
                    );
                }
            }
            #[cfg(all(windows, feature = "homecloud-native"))]
            if let Some(state) = webview.try_state::<services::homecloud_host::HomeCloudState>() {
                state.page_load(webview.label(), finished, payload.url());
            }
        })
        .on_window_event(|window, event| {
            if matches!(
                event,
                tauri::WindowEvent::Destroyed | tauri::WindowEvent::CloseRequested { .. }
            ) {
                #[cfg(windows)]
                if commands::fileforge_txt::TXT_COMMAND_ALLOWED {
                    if let Some(owner) =
                        window.try_state::<commands::fileforge_txt::TxtOwnerState>()
                    {
                        commands::fileforge_txt::close(&owner, window.label());
                    }
                }
                if commands::fileforge_queue::QUEUE_RUNTIME_ALLOWED {
                    if let Some(state) = window.try_state::<QueueOwner>() {
                        state.close(window.label());
                    }
                }
                #[cfg(all(windows, feature = "homecloud-native"))]
                if let Some(state) = window.try_state::<services::homecloud_host::HomeCloudState>()
                {
                    state.close(window.label());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::fileforge_search::fileforge_search_enable,
            commands::fileforge_search::fileforge_search_query,
            commands::fileforge_search::fileforge_search_cancel,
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
            commands::fileforge_queue::fileforge_queue_snapshot,
            commands::fileforge_queue::fileforge_queue_pick,
            commands::fileforge_queue::fileforge_queue_dispatch,
            commands::fileforge_queue::fileforge_queue_cancel,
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
            commands::fileforge_resume::fileforge_resume_save,
            commands::fileforge_resume::fileforge_resume_choose,
            commands::fileforge_session::fileforge_layout_load,
            commands::fileforge_session::fileforge_layout_save,
            commands::fileforge_session::fileforge_layout_clear,
            commands::volume_browse::fileforge_volume_options,
            commands::volume_browse::fileforge_select_volume,
            commands::volume_browse::fileforge_volume_list,
            commands::volume_browse::fileforge_volume_inspect,
            commands::volume_browse::fileforge_volume_breadcrumb,
            commands::volume_browse::fileforge_volume_close,
            commands::fileforge_edits::fileforge_edit_native,
            #[cfg(all(windows, feature = "homecloud-native"))]
            commands::homecloud::homecloud_session_snapshot,
            #[cfg(all(windows, feature = "homecloud-native"))]
            commands::homecloud::homecloud_begin_connect,
            #[cfg(all(windows, feature = "homecloud-native"))]
            commands::homecloud::homecloud_list_roots,
            #[cfg(all(windows, feature = "homecloud-native"))]
            commands::homecloud::homecloud_open_root,
            #[cfg(all(windows, feature = "homecloud-native"))]
            commands::homecloud::homecloud_disconnect,
        ])
        .run(tauri::generate_context!())
        .expect("Impossible de lancer DiskForge");
}
