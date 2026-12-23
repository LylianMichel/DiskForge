mod adapters;
mod commands;
pub mod domain;
pub mod services;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("Impossible de lancer DiskForge");
}
