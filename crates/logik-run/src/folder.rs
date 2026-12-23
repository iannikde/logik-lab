//! Liest einen Projektordner ein.

use std::collections::BTreeMap;
use std::path::Path;

use logik_core::project::Project;

#[derive(Debug, thiserror::Error)]
pub enum FolderError {
    #[error("„{0}“ lässt sich nicht lesen: {1}")]
    Unreadable(String, #[source] std::io::Error),
    #[error("In „{0}“ gibt es keine .chip-Dateien.")]
    Empty(String),
    #[error("Mehr als {MAX_FILES} Dateien, das ist sicher der falsche Ordner.")]
    TooMany,
}

type Result<T> = std::result::Result<T, FolderError>;

const ENDINGS: [&str; 5] = ["chip", "asm", "isa", "hex", "txt"];
const MAX_FILES: usize = 5_000;

/// Alle Quelltexte unterhalb von `folder`, mit Pfaden ab dem Projektordner.
pub fn read_project(folder: &Path) -> Result<Project> {
    let mut files = BTreeMap::new();
    collect(folder, folder, &mut files)?;
    if files.is_empty() {
        return Err(FolderError::Empty(folder.display().to_string()));
    }
    Ok(Project::new(files))
}

fn collect(root: &Path, folder: &Path, files: &mut BTreeMap<String, String>) -> Result<()> {
    let unreadable = |path: &Path| {
        let name = path.display().to_string();
        |error| FolderError::Unreadable(name, error)
    };
    for entry in std::fs::read_dir(folder).map_err(unreadable(folder))? {
        let entry = entry.map_err(unreadable(folder))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "node_modules" || name == "target" {
            continue;
        }
        let path = entry.path();
        // `file_type` folgt keinen Verweisen, so gibt es keine Endlosschleifen.
        if entry.file_type().map_err(unreadable(&path))?.is_dir() {
            collect(root, &path, files)?;
        } else if path.extension().is_some_and(|e| ENDINGS.iter().any(|known| e == *known)) {
            if files.len() >= MAX_FILES {
                return Err(FolderError::TooMany);
            }
            let text = std::fs::read_to_string(&path).map_err(unreadable(&path))?;
            let relative = path.strip_prefix(root).unwrap_or(&path);
            let parts: Vec<_> = relative.components().map(|c| c.as_os_str().to_string_lossy()).collect();
            files.insert(parts.join("/"), text);
        }
    }
    Ok(())
}
