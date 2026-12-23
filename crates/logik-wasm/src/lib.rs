//! Der Kern für die Oberfläche: Aufträge kommen als JSON, Antworten gehen als JSON zurück.
//!
//! Große Daten (Module, Speicherinhalte) laufen als rohe Bytes daneben.

mod memory;
mod reply;
mod session;

pub use session::{Reply, Session};
