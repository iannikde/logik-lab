//! Befehle für die Oberfläche. Jeder Fehler kommt dort als fertiger deutscher Satz an.
//!
//! `async` heißt hier: nicht im Fenster-Thread, sonst friert die App beim Lesen und Warten ein.

use std::collections::BTreeMap;
use std::fs;

use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_dialog::{DialogExt, FilePath};

use crate::projects::{LoadedProject, ProjectError, ProjectRef, Projects};

type Answer<T> = Result<T, String>;

fn say<T>(result: Result<T, ProjectError>) -> Answer<T> {
    result.map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn list_projects(projects: State<'_, Projects>) -> Answer<Vec<ProjectRef>> {
    say(projects.list())
}

#[tauri::command(async)]
pub fn create_project(
    projects: State<'_, Projects>,
    name: &str,
    files: BTreeMap<String, String>,
) -> Answer<LoadedProject> {
    say(projects.create(name, &files))
}

#[tauri::command(async)]
pub fn load_project(projects: State<'_, Projects>, root: &str) -> Answer<LoadedProject> {
    say(projects.load(root))
}

/// Fragt nach einem Ordner. Ohne Auswahl kommt nichts zurück.
#[tauri::command(async)]
pub fn open_folder<R: Runtime>(app: AppHandle<R>, projects: State<'_, Projects>) -> Answer<Option<LoadedProject>> {
    let picked = app.dialog().file().set_title("Projektordner öffnen").blocking_pick_folder();
    let Some(folder) = picked.and_then(|path: FilePath| path.into_path().ok()) else { return Ok(None) };
    say(projects.open(&folder)).map(Some)
}

#[tauri::command(async)]
pub fn write_file(projects: State<'_, Projects>, root: &str, path: &str, text: &str) -> Answer<()> {
    say(projects.write_file(root, path, text))
}

#[tauri::command(async)]
pub fn make_folder(projects: State<'_, Projects>, root: &str, path: &str) -> Answer<()> {
    say(projects.make_folder(root, path))
}

#[tauri::command(async)]
pub fn move_entry(projects: State<'_, Projects>, root: &str, from: &str, to: &str) -> Answer<()> {
    say(projects.move_entry(root, from, to))
}

#[tauri::command(async)]
pub fn remove_entry(projects: State<'_, Projects>, root: &str, path: &str) -> Answer<()> {
    say(projects.remove_entry(root, path))
}

#[tauri::command(async)]
pub fn remove_project(projects: State<'_, Projects>, root: &str) -> Answer<()> {
    say(projects.remove_project(root))
}

/// Speichert eine Kopie dort, wo der Mensch es möchte. `false` heißt: abgebrochen.
#[tauri::command(async)]
pub fn save_copy<R: Runtime>(app: AppHandle<R>, file_name: String, data: Vec<u8>) -> Answer<bool> {
    let mut dialog = app.dialog().file().set_title("Kopie speichern").set_file_name(file_name);
    if let Ok(downloads) = app.path().download_dir() {
        dialog = dialog.set_directory(downloads);
    }
    let Some(target) = dialog.blocking_save_file().and_then(|path| path.into_path().ok()) else { return Ok(false) };
    fs::write(target, data).map_err(|_| {
        "Die Kopie konnte nicht gespeichert werden. Prüfe, ob der Ordner gesperrt oder die Festplatte voll ist."
            .to_string()
    })?;
    Ok(true)
}
