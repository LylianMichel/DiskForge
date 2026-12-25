//! Native effect command. No free path or renderer approval flag.
use diskforge_native::{
    NativeScanState,
    fileforge_edits::{NativeEditRequest, NativeEditResult},
    fileforge_live::NativeFileForgeState,
};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

#[tauri::command]
pub async fn fileforge_edit_native(
    app: AppHandle,
    request: NativeEditRequest,
    state: State<'_, NativeFileForgeState>,
    scans: State<'_, NativeScanState>,
) -> Result<NativeEditResult, String> {
    let state = state.inner().clone();
    let scans = scans.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.edit(&scans, request, |preview| {
            app.dialog()
                .message(preview.text())
                .title("FileForge — confirmation de l’opération locale")
                .buttons(MessageDialogButtons::OkCancel)
                .blocking_show()
        })
    })
    .await
    .map_err(|_| "Opération FileForge interrompue.".to_owned())?
}
