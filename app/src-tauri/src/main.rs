// Unter Windows soll kein Konsolenfenster mit aufgehen.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    logik_lab_app::run();
}
