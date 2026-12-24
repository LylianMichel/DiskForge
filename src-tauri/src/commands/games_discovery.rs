//! Single explicit local inventory operation; no renderer-provided paths.
use diskforge_native::games::discovery::{self, DiscoveryReport};

#[cfg(windows)]
pub(super) static LIBRARY_ACCESS: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[tauri::command]
pub async fn discover_game_libraries() -> Result<DiscoveryReport, String> {
    tauri::async_runtime::spawn_blocking(|| {
        #[cfg(windows)]
        let _guard = LIBRARY_ACCESS
            .try_lock()
            .map_err(|_| "Une bibliothèque est déjà en cours de lecture.".to_owned())?;
        Ok(discovery::discover_game_libraries())
    })
    .await
    .map_err(|_| "Détection des bibliothèques interrompue.".to_owned())?
}
