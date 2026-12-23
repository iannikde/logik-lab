//! Anfangsinhalt von Speichern: `.hex`, `.txt` und `.asm`.

use std::sync::Arc;

use crate::design::{Design, Mem};
use crate::diag::{Diagnostic, Span};
use crate::netlist::mask;
use crate::project::Project;

pub fn load_images(project: &Project, design: &Design) -> Result<Vec<Arc<Vec<u64>>>, Diagnostic> {
    design.mems.iter().map(|mem| load_image(project, design, mem).map(Arc::new)).collect()
}

fn load_image(project: &Project, design: &Design, mem: &Mem) -> Result<Vec<u64>, Diagnostic> {
    let Some((path, span)) = &mem.from else { return Ok(Vec::new()) };
    let from = design.insts[mem.inst as usize].file;
    let Some(file) = project.resolve(from, path, ".hex") else {
        return Err(Diagnostic::error(*span, format!("Die Datei „{path}“ gibt es nicht."))
            .hint("Der Name beginnt beim Projektordner, zum Beispiel „programme/start.asm“."));
    };
    let source = &project.files[file as usize];
    let ending = source.path.rsplit('.').next().unwrap_or_default();
    let cells = match ending {
        "hex" => hex(file, &source.text)?,
        "txt" => source.text.chars().map(|c| c as u64).collect(),
        "asm" => crate::asm::assemble(project, file)?.words,
        _ => return Err(Diagnostic::error(*span, "Ein Speicher lässt sich mit .asm, .hex oder .txt füllen.")),
    };
    if cells.len() > mem.depth as usize {
        let message = format!("„{path}“ hat {} Werte, der Speicher nur {} Zellen.", cells.len(), mem.depth);
        return Err(Diagnostic::error(*span, message));
    }
    if let Some(value) = cells.iter().find(|v| **v > mask(mem.width)) {
        let message = format!("Der Wert {value} aus „{path}“ passt nicht in eine Zelle mit {} Bit.", mem.width);
        return Err(Diagnostic::error(*span, message));
    }
    Ok(cells)
}

/// Hexadezimale Zahlen, durch Leerzeichen oder Zeilen getrennt. `//` leitet einen Kommentar ein.
fn hex(file: u32, text: &str) -> Result<Vec<u64>, Diagnostic> {
    let mut cells = Vec::new();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let code = line.split("//").next().unwrap_or_default();
        for word in code.split_whitespace() {
            let start = offset + (word.as_ptr() as usize - line.as_ptr() as usize);
            let span = Span { file, start: start as u32, end: (start + word.len()) as u32 };
            let digits = word.trim_start_matches("0x").replace('_', "");
            let value = u64::from_str_radix(&digits, 16)
                .map_err(|_| Diagnostic::error(span, format!("„{word}“ ist keine hexadezimale Zahl.")))?;
            cells.push(value);
        }
        offset += line.len();
    }
    Ok(cells)
}
