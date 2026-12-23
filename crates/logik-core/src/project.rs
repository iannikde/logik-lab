//! Alle Dateien eines Projekts: gelesen, mit aufgelösten Importen.

use std::collections::BTreeMap;

use crate::ast::{Chip, SourceFile};
use crate::diag::{Diagnostic, Span, closest};
use crate::parser::parse;

pub const CHIP_ENDING: &str = ".chip";

pub struct ProjectFile {
    pub path: String,
    pub text: String,
    pub ast: SourceFile,
    /// Dateien, deren Chips hier benutzt werden dürfen.
    pub imports: Vec<u32>,
}

pub struct Project {
    pub files: Vec<ProjectFile>,
    pub diags: Vec<Diagnostic>,
}

/// Verweis auf einen Chip im Projekt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChipRef {
    pub file: u32,
    pub index: u32,
}

impl Project {
    pub fn new(files: BTreeMap<String, String>) -> Self {
        let mut diags = Vec::new();
        let mut parsed: Vec<ProjectFile> = Vec::with_capacity(files.len());
        for (index, (path, text)) in files.into_iter().enumerate() {
            let ast = if path.ends_with(CHIP_ENDING) {
                let (ast, mut found) = parse(index as u32, &text);
                diags.append(&mut found);
                ast
            } else {
                SourceFile::default()
            };
            parsed.push(ProjectFile { path, text, ast, imports: Vec::new() });
        }
        let mut project = Self { files: parsed, diags };
        project.link_imports();
        project.check_duplicates();
        project
    }

    fn link_imports(&mut self) {
        for index in 0..self.files.len() {
            let mut linked = Vec::new();
            for import in &self.files[index].ast.imports {
                match self.resolve(index as u32, &import.path, CHIP_ENDING) {
                    Some(target) if target as usize == index => {
                        self.diags
                            .push(Diagnostic::warning(import.span, "Eine Datei muss sich nicht selbst importieren."));
                    }
                    Some(target) => linked.push(target),
                    None => {
                        let message = format!("Die Datei „{}“ gibt es nicht.", import.path);
                        let names = self.files.iter().filter_map(|f| f.path.strip_suffix(CHIP_ENDING));
                        let wanted = import.path.trim_end_matches(CHIP_ENDING);
                        let mut diag = Diagnostic::error(import.span, message);
                        diag = match closest(wanted, names) {
                            Some(name) => diag.hint(format!("Meintest du „{name}“?")),
                            None => {
                                diag.hint("Der Name beginnt beim Projektordner, zum Beispiel „gatter/halbaddierer“.")
                            }
                        };
                        self.diags.push(diag);
                    }
                }
            }
            self.files[index].imports = linked;
        }
    }

    fn check_duplicates(&mut self) {
        for file in &self.files {
            for (i, chip) in file.ast.chips.iter().enumerate() {
                if file.ast.chips[..i].iter().any(|c| c.name.name == chip.name.name) {
                    let message = format!("Der Chip „{}“ steht zweimal in dieser Datei.", chip.name.name);
                    self.diags.push(Diagnostic::error(chip.name.span, message));
                }
            }
        }
    }

    /// Sucht eine Datei erst neben der eigenen, dann ab dem Projektordner.
    pub fn resolve(&self, from: u32, path: &str, ending: &str) -> Option<u32> {
        let folder = self.files[from as usize].path.rsplit_once('/').map_or("", |(folder, _)| folder);
        let has_ending = path.rsplit('/').next().is_some_and(|name| name.contains('.') && !name.starts_with('.'));
        let name = if has_ending { path.to_string() } else { format!("{path}{ending}") };
        [normalize(&format!("{folder}/{name}")), normalize(&name)]
            .into_iter()
            .flatten()
            .find_map(|wanted| self.files.iter().position(|f| f.path == wanted))
            .map(|index| index as u32)
    }

    pub fn chip(&self, chip: ChipRef) -> &Chip {
        &self.files[chip.file as usize].ast.chips[chip.index as usize]
    }

    pub fn chips(&self) -> impl Iterator<Item = (ChipRef, &Chip)> {
        self.files.iter().enumerate().flat_map(|(file, f)| {
            f.ast
                .chips
                .iter()
                .enumerate()
                .map(move |(index, chip)| (ChipRef { file: file as u32, index: index as u32 }, chip))
        })
    }

    pub fn find_in_file(&self, file: u32, name: &str) -> Option<ChipRef> {
        let index = self.files[file as usize].ast.chips.iter().position(|c| c.name.name == name)?;
        Some(ChipRef { file, index: index as u32 })
    }

    /// Sucht einen Chip in der eigenen Datei und in den direkt importierten.
    pub fn find_chip(&self, from: u32, name: &str, span: Span) -> Result<ChipRef, Diagnostic> {
        if let Some(own) = self.find_in_file(from, name) {
            return Ok(own);
        }
        let found: Vec<ChipRef> =
            self.files[from as usize].imports.iter().filter_map(|&file| self.find_in_file(file, name)).collect();
        match found.as_slice() {
            [one] => Ok(*one),
            [] => Err(self.unknown_chip(from, name, span)),
            [first, second, ..] => {
                let paths = [first, second].map(|c| self.files[c.file as usize].path.clone());
                Err(Diagnostic::error(span, format!("„{name}“ gibt es in „{}“ und in „{}“.", paths[0], paths[1]))
                    .hint("Benenne einen der beiden Chips um oder importiere nur eine der Dateien."))
            }
        }
    }

    fn unknown_chip(&self, from: u32, name: &str, span: Span) -> Diagnostic {
        let elsewhere = self.chips().find(|(_, chip)| chip.name.name == name);
        if let Some((chip, _)) = elsewhere {
            let path = self.import_path(from, chip.file);
            return Diagnostic::error(span, format!("Der Chip „{name}“ ist hier noch nicht importiert."))
                .hint(format!("Er liegt in „{}“.", self.files[chip.file as usize].path))
                .fix(format!("„{path}“ importieren"), format!("import \"{path}\"\n"));
        }
        let diag = Diagnostic::error(span, format!("Den Chip „{name}“ gibt es nicht."));
        match closest(name, self.chips().map(|(_, c)| c.name.name.as_str())) {
            Some(other) => diag.hint(format!("Meintest du „{other}“?")),
            None => diag.hint("Lege ihn in einer eigenen Datei an oder prüfe die Schreibweise."),
        }
    }

    /// Kürzester Name für einen Import: im selben Ordner nur der Dateiname.
    pub fn import_path(&self, from: u32, target: u32) -> String {
        let path = &self.files[target as usize].path;
        let path = path.strip_suffix(CHIP_ENDING).unwrap_or(path);
        let folder = self.files[from as usize].path.rsplit_once('/').map(|(folder, _)| format!("{folder}/"));
        folder.and_then(|folder| path.strip_prefix(&folder)).unwrap_or(path).to_string()
    }
}

/// Löst `.` und `..` auf. `None`, wenn der Weg aus dem Projekt hinausführt.
fn normalize(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> Project {
        Project::new(files.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect())
    }

    #[test]
    fn importiert_neben_der_datei_und_ab_dem_projektordner() {
        let p = project(&[
            ("gatter/a.chip", "chip A { in x out y y = x }"),
            ("gatter/b.chip", "import \"a\"\nimport \"rechnen/c\""),
            ("rechnen/c.chip", "import \"../gatter/a.chip\"\nchip C { in x out y y = A(x) }"),
        ]);
        assert!(p.diags.is_empty(), "{:?}", p.diags);
        assert_eq!(p.files[1].imports, vec![0, 2]);
        assert_eq!(p.files[2].imports, vec![0]);
    }

    #[test]
    fn schlaegt_fehlenden_import_vor() {
        let p = project(&[("gatter/a.chip", "chip A { in x out y y = x }"), ("main.chip", "")]);
        let diag = p.find_chip(1, "A", Span::default()).expect_err("nicht importiert");
        assert_eq!(diag.fix.map(|f| f.insert_top), Some("import \"gatter/a\"\n".into()));
    }

    #[test]
    fn verlaesst_das_projekt_nicht() {
        assert_eq!(normalize("../geheim"), None);
        assert_eq!(normalize("a/./b/../c"), Some("a/c".into()));
    }
}
