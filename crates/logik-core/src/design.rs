//! Die ausgebreitete Schaltung mit ihrer Hierarchie: Grundlage für Schaltplan, Zeitlupe und Übersetzer.

use serde::Serialize;

use crate::diag::Span;
use crate::netlist::{Id, Node};

pub type SigId = u32;
pub type InstId = u32;

/// Benannte Leitung. `pieces` sagt, welches Bauteil welche Bits treibt.
#[derive(Clone, Debug)]
pub struct Sig {
    pub name: String,
    pub width: u32,
    pub inst: InstId,
    pub span: Span,
    pub kind: SigKind,
    pub pieces: Vec<Piece>,
    pub used: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SigKind {
    In,
    Out,
    Wire,
    /// Der Wert eines Registers für den nächsten Takt.
    Next,
    /// Verweis auf ein Register: gelesen wird sein Inhalt.
    Reg(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub low: u32,
    pub width: u32,
    pub id: Id,
}

#[derive(Clone, Debug)]
pub struct Port {
    pub name: String,
    pub width: u32,
    pub sig: SigId,
}

/// Ein eingesetzter Chip.
#[derive(Clone, Debug)]
pub struct Inst {
    pub parent: Option<InstId>,
    pub name: String,
    pub chip: String,
    pub params: Vec<(String, i64)>,
    pub file: u32,
    /// Wo der Chip eingesetzt wurde.
    pub span: Span,
    /// Wo der Chip beschrieben ist.
    pub definition: Span,
    pub inputs: Vec<Port>,
    pub outputs: Vec<Port>,
    pub children: Vec<InstId>,
    pub sigs: Vec<SigId>,
    pub regs: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct Reg {
    pub name: String,
    pub inst: InstId,
    pub width: u32,
    pub init: u64,
    /// Knoten, der den gespeicherten Wert liefert.
    pub q: Id,
    /// Leitung mit dem Wert für den nächsten Takt.
    pub next: SigId,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Mem {
    pub name: String,
    pub inst: InstId,
    pub depth: u32,
    pub width: u32,
    /// Datei mit dem Anfangsinhalt.
    pub from: Option<(String, Span)>,
    pub writes: Vec<Write>,
    pub span: Span,
}

#[derive(Clone, Copy, Debug)]
pub struct Write {
    pub addr: Id,
    pub data: Id,
    pub enable: Id,
    pub span: Span,
}

/// Geräte des Hauptchips. Zahlen verweisen auf Speicher, Eingänge oder Ausgänge der Schaltung.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Device {
    Screen {
        mem: u32,
        width: u32,
        height: u32,
        start: u32,
    },
    TextScreen {
        mem: u32,
        columns: u32,
        rows: u32,
        start: u32,
    },
    Keyboard {
        code: u32,
        count: u32,
        down: u32,
    },
    Mouse {
        x: u32,
        y: u32,
        down: u32,
    },
    /// Echte Zeit seit dem Start, unabhängig vom Takt.
    Clock {
        ms: u32,
        seconds: u32,
    },
    Button {
        label: String,
        input: u32,
    },
    Switch {
        label: String,
        input: u32,
    },
    Lamp {
        label: String,
        output: u32,
    },
    Display {
        label: String,
        output: u32,
        width: u32,
    },
}

#[derive(Clone, Debug, Default)]
pub struct Design {
    pub nodes: Vec<Node>,
    /// Zu jedem Knoten: in welchem Chip und aus welcher Zeile.
    pub origins: Vec<(InstId, Span)>,
    pub sigs: Vec<Sig>,
    pub insts: Vec<Inst>,
    pub regs: Vec<Reg>,
    pub mems: Vec<Mem>,
    /// Von außen gesetzte Werte: Name und Breite.
    pub inputs: Vec<(String, u32)>,
    /// Nach außen gezeigte Werte.
    pub outputs: Vec<(String, u32, Id)>,
    pub devices: Vec<Device>,
}

impl Design {
    /// Name mit Weg durch die Hierarchie, zum Beispiel `alu.adder.c`.
    pub fn path(&self, inst: InstId) -> String {
        let mut parts = Vec::new();
        let mut current = inst;
        while let Some(parent) = self.insts[current as usize].parent {
            parts.push(self.insts[current as usize].name.clone());
            current = parent;
        }
        parts.reverse();
        parts.join(".")
    }

    pub fn full_name(&self, inst: InstId, name: &str) -> String {
        let path = self.path(inst);
        if path.is_empty() { name.to_string() } else { format!("{path}.{name}") }
    }
}
