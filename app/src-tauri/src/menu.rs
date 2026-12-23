//! Menüleiste auf dem Mac. Ohne sie gehen dort nicht einmal Kopieren und Einfügen.
//! Alles, was zum Programm gehört, steht im Fenster und ist damit auf jedem System gleich.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{App, Manager};

const QUIT: &str = "quit";

pub fn install(app: &mut App) -> tauri::Result<()> {
    let handle = app.handle();
    // Ein eigener Eintrag, weil der eingebaute sofort beendet. So schließt erst das Fenster und speichert dabei.
    let quit = MenuItem::with_id(handle, QUIT, "Logik-Lab beenden", true, Some("Cmd+Q"))?;
    let program = Submenu::with_items(
        handle,
        "Logik-Lab",
        true,
        &[
            &PredefinedMenuItem::about(handle, Some("Über Logik-Lab"), None)?,
            &PredefinedMenuItem::separator(handle)?,
            &PredefinedMenuItem::hide(handle, Some("Logik-Lab ausblenden"))?,
            &PredefinedMenuItem::hide_others(handle, Some("Andere ausblenden"))?,
            &PredefinedMenuItem::show_all(handle, Some("Alle einblenden"))?,
            &PredefinedMenuItem::separator(handle)?,
            &quit,
        ],
    )?;
    // Widerrufen fehlt mit Absicht: Das macht der Editor selbst, ein Menüeintrag nähme ihm die Taste weg.
    let edit = Submenu::with_items(
        handle,
        "Bearbeiten",
        true,
        &[
            &PredefinedMenuItem::cut(handle, Some("Ausschneiden"))?,
            &PredefinedMenuItem::copy(handle, Some("Kopieren"))?,
            &PredefinedMenuItem::paste(handle, Some("Einfügen"))?,
            &PredefinedMenuItem::select_all(handle, Some("Alles auswählen"))?,
        ],
    )?;
    let window = Submenu::with_items(
        handle,
        "Fenster",
        true,
        &[
            &PredefinedMenuItem::minimize(handle, Some("Im Dock ablegen"))?,
            &PredefinedMenuItem::fullscreen(handle, Some("Vollbild"))?,
            &PredefinedMenuItem::separator(handle)?,
            &PredefinedMenuItem::close_window(handle, Some("Schließen"))?,
        ],
    )?;
    app.set_menu(Menu::with_items(handle, &[&program, &edit, &window])?)?;
    app.on_menu_event(|app, event| {
        if event.id() == QUIT {
            for window in app.webview_windows().values() {
                let _ = window.close();
            }
        }
    });
    Ok(())
}
