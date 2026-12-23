//! Logik-Lab als Desktop-App. Der Rechenkern läuft wie im Browser als WebAssembly im Fenster.
//! Hier kommt nur dazu, was ein Browser nicht kann: echte Projektordner und ein Menü.

mod commands;
#[cfg(target_os = "macos")]
mod menu;
mod projects;

use std::error::Error;
use std::path::PathBuf;

use tauri::{App, Manager};

use crate::projects::Projects;

/// Anderer Ort für alle Projekte, etwa ein Netzlaufwerk in der Schule.
const FOLDER_VARIABLE: &str = "LOGIKLAB_ORDNER";

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            commands::list_projects,
            commands::create_project,
            commands::load_project,
            commands::open_folder,
            commands::write_file,
            commands::make_folder,
            commands::move_entry,
            commands::remove_entry,
            commands::remove_project,
            commands::save_copy,
        ])
        .run(tauri::generate_context!())
        .expect("Logik-Lab konnte nicht starten");
}

fn setup(app: &mut App) -> Result<(), Box<dyn Error>> {
    let home = match std::env::var_os(FOLDER_VARIABLE) {
        Some(folder) => PathBuf::from(folder),
        None => app.path().document_dir()?.join("Logik-Lab"),
    };
    let memory = app.path().app_config_dir()?.join("geoeffnete-ordner.json");
    app.manage(Projects::new(home, memory));
    #[cfg(target_os = "macos")]
    menu::install(app)?;
    Ok(())
}
