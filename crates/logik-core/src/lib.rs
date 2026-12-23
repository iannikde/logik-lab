//! Kern von Logik-Lab: Sprache, Prüfung, Optimierer, Übersetzer und Zeitlupe.
//!
//! Der Kern bekommt Texte und liefert Ergebnisse. Er greift nicht auf Dateien, Fenster oder Uhrzeit zu.

pub mod asm;
pub mod ast;
pub mod bdd;
pub mod bench;
pub mod build;
pub mod compile;
pub mod connect;
pub mod design;
pub mod diag;
pub mod elab;
pub mod image;
pub mod lexer;
pub mod netlist;
pub mod opt;
pub mod parser;
pub mod project;
pub mod prove;
pub mod route;
pub mod schematic;
pub mod sim;
pub mod wasm;
