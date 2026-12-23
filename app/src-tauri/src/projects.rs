//! Projektordner auf dem Rechner. Kennt nur Ordner im Sammelordner und solche, die der Mensch selbst geöffnet hat.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::UNIX_EPOCH;

use serde::Serialize;

/// Dieselben Regeln wie in `app/src/requests/storage/files.ts`.
const ENDINGS: [&str; 6] = ["chip", "asm", "isa", "json", "md", "txt"];
const MAX_FILE_SIZE: u64 = 1_000_000;
const MAX_FILES: usize = 2_000;
/// So viele Einträge werden höchstens angesehen, damit ein versehentlich geöffneter Benutzerordner nicht ewig lädt.
const MAX_ENTRIES: usize = 20_000;

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("Dieses Projekt ist nicht geöffnet. Öffne den Ordner noch einmal.")]
    UnknownProject,
    #[error("„{0}“ ist kein erlaubter Name.")]
    BadPath(String),
    #[error("Logik-Lab speichert nur diese Dateien: .chip, .asm, .isa, .json, .md und .txt.")]
    BadEnding,
    #[error("„{0}“ gibt es schon.")]
    Exists(String),
    #[error("„{0}“ gibt es nicht mehr.")]
    Missing(String),
    #[error("„{0}“ ist zu groß. Eine Datei darf höchstens 1 MB haben.")]
    TooBig(String),
    #[error("Unter „{0}“ liegt schon eine Datei, die Logik-Lab nicht lesen kann. Nimm einen anderen Namen.")]
    Foreign(String),
    #[error("Dieser Ordner enthält zu viele Dateien. Wähle den Ordner eines einzelnen Projekts.")]
    TooMany,
    #[error("Das ist der Ordner für alle Projekte. Wähle einen Projektordner darin.")]
    WholeCollection,
    #[error("„{name}“: {what} Prüfe, ob der Ordner gesperrt oder die Festplatte voll ist.")]
    Disk {
        name: String,
        what: &'static str,
        #[source]
        source: io::Error,
    },
    #[error("„{0}“ konnte nicht in den Papierkorb gelegt werden.")]
    Trash(String, #[source] trash::Error),
}

type Result<T> = std::result::Result<T, ProjectError>;

const READING: &str = "Das Lesen hat nicht geklappt.";
const SAVING: &str = "Das Speichern hat nicht geklappt.";

fn failed(path: &Path, what: &'static str) -> impl FnOnce(io::Error) -> ProjectError {
    let name = name_of(path);
    move |source| match source.kind() {
        io::ErrorKind::NotFound => ProjectError::Missing(name),
        _ => ProjectError::Disk { name, what, source },
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRef {
    pub id: String,
    pub name: String,
    pub place: String,
    pub changed_at: u64,
    /// Der Ordner liegt außerhalb des Sammelordners und wurde nur geöffnet.
    pub linked: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedProject {
    pub root: String,
    pub name: String,
    pub changed_at: u64,
    pub linked: bool,
    pub files: BTreeMap<String, String>,
    pub folders: Vec<String>,
}

pub struct Projects {
    home: PathBuf,
    /// Merkt sich geöffnete Ordner bis zum nächsten Start.
    memory: PathBuf,
    opened: Mutex<BTreeSet<PathBuf>>,
}

impl Projects {
    pub fn new(home: PathBuf, memory: PathBuf) -> Self {
        // Eine fehlende oder kaputte Merkliste ist kein Grund, nicht zu starten.
        let opened = fs::read(&memory).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
        Self { home, memory, opened: Mutex::new(opened) }
    }

    /// Alle bekannten Projekte, das zuletzt geänderte zuerst.
    pub fn list(&self) -> Result<Vec<ProjectRef>> {
        let mut roots: Vec<PathBuf> = match fs::read_dir(&self.home) {
            Ok(entries) => entries.flatten().filter(is_visible_folder).map(|e| e.path()).collect(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(failed(&self.home, READING)(error)),
        };
        roots.extend(self.opened().iter().filter(|root| root.is_dir()).cloned());
        let mut found: Vec<_> = roots.iter().map(|root| self.describe(root)).collect();
        found.sort_by(|a, b| b.changed_at.cmp(&a.changed_at).then_with(|| a.name.cmp(&b.name)));
        Ok(found)
    }

    pub fn create(&self, name: &str, files: &BTreeMap<String, String>) -> Result<LoadedProject> {
        let root = self.home.join(single_name(name)?);
        fs::create_dir_all(&self.home).map_err(failed(&self.home, SAVING))?;
        create_folder(&root)?;
        for (path, text) in files {
            let written = parent_folders(&root, path).and_then(|()| write(&root, path, text));
            if let Err(error) = written {
                // Der Ordner ist eben erst entstanden und enthält nur, was hier geschrieben wurde.
                let _ = fs::remove_dir_all(&root);
                return Err(error);
            }
        }
        self.read(&root)
    }

    pub fn load(&self, root: &str) -> Result<LoadedProject> {
        self.read(&self.known(root)?)
    }

    /// Nimmt einen Ordner auf, den der Mensch gerade ausgewählt hat.
    pub fn open(&self, folder: &Path) -> Result<LoadedProject> {
        if folder == self.home {
            return Err(ProjectError::WholeCollection);
        }
        let loaded = self.read(folder)?;
        if !self.is_own(folder) {
            self.opened().insert(folder.to_path_buf());
            self.remember();
        }
        Ok(loaded)
    }

    pub fn write_file(&self, root: &str, path: &str, text: &str) -> Result<()> {
        write(&self.known(root)?, path, text)
    }

    pub fn make_folder(&self, root: &str, path: &str) -> Result<()> {
        create_folder(&inside(&self.known(root)?, path)?)
    }

    pub fn move_entry(&self, root: &str, from: &str, to: &str) -> Result<()> {
        let root = self.known(root)?;
        let (source, target) = (inside(&root, from)?, inside(&root, to)?);
        let found = fs::symlink_metadata(&source).map_err(failed(&source, READING))?;
        if found.is_file() && !has_known_ending(&target) {
            return Err(ProjectError::BadEnding);
        }
        // Nur Groß- und Kleinschreibung geändert: Auf Mac und Windows ist das dieselbe Datei.
        let is_same = from.to_lowercase() == to.to_lowercase();
        if !is_same && fs::symlink_metadata(&target).is_ok() {
            return Err(ProjectError::Exists(name_of(&target)));
        }
        fs::rename(&source, &target).map_err(failed(&source, "Das Verschieben hat nicht geklappt."))
    }

    pub fn remove_entry(&self, root: &str, path: &str) -> Result<()> {
        to_trash(&inside(&self.known(root)?, path)?)
    }

    /// Eigene Projekte kommen in den Papierkorb, fremde Ordner verschwinden nur aus der Liste.
    pub fn remove_project(&self, root: &str) -> Result<()> {
        let folder = self.known(root)?;
        if self.is_own(&folder) {
            return to_trash(&folder);
        }
        self.opened().remove(&folder);
        self.remember();
        Ok(())
    }

    fn opened(&self) -> MutexGuard<'_, BTreeSet<PathBuf>> {
        self.opened.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn remember(&self) {
        // Geht das schief, fehlt der Ordner nach dem nächsten Start in der Liste. Mehr nicht.
        let text = serde_json::to_vec(&*self.opened()).unwrap_or_default();
        if let Some(folder) = self.memory.parent() {
            let _ = fs::create_dir_all(folder);
        }
        let _ = fs::write(&self.memory, text);
    }

    fn is_own(&self, folder: &Path) -> bool {
        folder.parent() == Some(self.home.as_path())
    }

    /// Die Oberfläche darf nur in bekannte Projekte, nicht in beliebige Ordner.
    fn known(&self, root: &str) -> Result<PathBuf> {
        let folder = PathBuf::from(root);
        let own = self.is_own(&folder) && single_name(&name_of(&folder)).is_ok();
        if own || self.opened().contains(&folder) { Ok(folder) } else { Err(ProjectError::UnknownProject) }
    }

    fn describe(&self, root: &Path) -> ProjectRef {
        let place = root.display().to_string();
        let linked = !self.is_own(root);
        ProjectRef { id: place.clone(), name: name_of(root), place, changed_at: changed_at(root), linked }
    }

    fn read(&self, root: &Path) -> Result<LoadedProject> {
        let mut scan = Scan::default();
        scan.folder(root, "")?;
        let ProjectRef { id, name, changed_at, linked, .. } = self.describe(root);
        Ok(LoadedProject { root: id, name, changed_at, linked, files: scan.files, folders: scan.folders })
    }
}

#[derive(Default)]
struct Scan {
    files: BTreeMap<String, String>,
    folders: Vec<String>,
    seen: usize,
}

impl Scan {
    fn folder(&mut self, folder: &Path, prefix: &str) -> Result<()> {
        for entry in fs::read_dir(folder).map_err(failed(folder, READING))? {
            let entry = entry.map_err(failed(folder, READING))?;
            self.seen += 1;
            if self.seen > MAX_ENTRIES {
                return Err(ProjectError::TooMany);
            }
            let Ok(name) = entry.file_name().into_string() else { continue };
            let path = format!("{prefix}{name}");
            // `file_type` folgt keinen Verweisen, so bleibt alles im Projekt und nichts dreht sich im Kreis.
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() && is_visible_folder(&entry) {
                self.folder(&entry.path(), &format!("{path}/"))?;
                self.folders.push(path);
            } else if kind.is_file() && !name.starts_with('.') && has_known_ending(&entry.path()) {
                if self.files.len() >= MAX_FILES {
                    return Err(ProjectError::TooMany);
                }
                if let Some(text) = readable_text(&entry.path()) {
                    self.files.insert(path, text);
                }
            }
        }
        Ok(())
    }
}

/// `None`, wenn die Datei zu groß oder kein Text ist.
fn readable_text(path: &Path) -> Option<String> {
    let size = fs::metadata(path).ok()?.len();
    if size > MAX_FILE_SIZE { None } else { fs::read_to_string(path).ok() }
}

fn write(root: &Path, path: &str, text: &str) -> Result<()> {
    let target = inside(root, path)?;
    if !has_known_ending(&target) {
        return Err(ProjectError::BadEnding);
    }
    let name = name_of(&target);
    if text.len() as u64 > MAX_FILE_SIZE {
        return Err(ProjectError::TooBig(name));
    }
    if fs::symlink_metadata(&target).is_ok() && readable_text(&target).is_none() {
        return Err(ProjectError::Foreign(name));
    }
    // Erst daneben schreiben, dann tauschen: Ein Absturz hinterlässt nie eine halbe Datei.
    let draft = target.with_file_name(format!(".{name}.neu"));
    fs::write(&draft, text).and_then(|()| fs::rename(&draft, &target)).map_err(|error| {
        let _ = fs::remove_file(&draft);
        failed(&target, SAVING)(error)
    })
}

fn create_folder(folder: &Path) -> Result<()> {
    fs::create_dir(folder).map_err(|error| match error.kind() {
        io::ErrorKind::AlreadyExists => ProjectError::Exists(name_of(folder)),
        _ => failed(folder, "Der Ordner konnte nicht angelegt werden.")(error),
    })
}

fn parent_folders(root: &Path, path: &str) -> Result<()> {
    let target = inside(root, path)?;
    let folder = target.parent().unwrap_or(root);
    fs::create_dir_all(folder).map_err(failed(folder, SAVING))
}

fn to_trash(path: &Path) -> Result<()> {
    fs::symlink_metadata(path).map_err(failed(path, READING))?;
    #[allow(unused_mut)]
    let mut context = trash::TrashContext::default();
    #[cfg(target_os = "macos")]
    {
        // Der übliche Weg steuert den Finder fern und fragt dafür nach einer Erlaubnis.
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        context.set_delete_method(DeleteMethod::NsFileManager);
    }
    context.delete(path).map_err(|error| ProjectError::Trash(name_of(path), error))
}

/// Macht aus einem Pfad der Oberfläche einen echten, der sicher im Projekt bleibt.
fn inside(root: &Path, path: &str) -> Result<PathBuf> {
    let mut full = root.to_path_buf();
    for part in path.split('/') {
        full.push(single_name(part).map_err(|_| ProjectError::BadPath(path.to_string()))?);
        if fs::symlink_metadata(&full).is_ok_and(|found| found.is_symlink()) {
            return Err(ProjectError::BadPath(path.to_string()));
        }
    }
    Ok(full)
}

/// Ein einzelner Datei- oder Ordnername ohne Sonderbedeutung auf Mac, Windows und Linux.
fn single_name(name: &str) -> Result<&str> {
    let is_bad = name.is_empty()
        || name.starts_with('.')
        || name.ends_with(['.', ' '])
        || name.contains(|c: char| c.is_control() || r#"\/:*?"<>|"#.contains(c));
    if is_bad { Err(ProjectError::BadPath(name.to_string())) } else { Ok(name) }
}

fn has_known_ending(path: &Path) -> bool {
    path.extension().is_some_and(|ending| ENDINGS.iter().any(|known| ending.eq_ignore_ascii_case(known)))
}

fn is_visible_folder(entry: &fs::DirEntry) -> bool {
    let name = entry.file_name();
    let hidden = name.to_string_lossy().starts_with('.') || name == "node_modules" || name == "target";
    !hidden && entry.file_type().is_ok_and(|kind| kind.is_dir())
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

/// Letzte Änderung in Millisekunden. Speichern tauscht Dateien aus und ändert damit auch den Ordner.
fn changed_at(folder: &Path) -> u64 {
    let modified = |path: &Path| {
        let time = fs::metadata(path).and_then(|found| found.modified()).ok()?;
        Some(time.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64)
    };
    let entries = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    entries.chain([folder.to_path_buf()]).filter_map(|path| modified(&path)).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Desk {
        folder: tempfile::TempDir,
        projects: Projects,
    }

    fn desk() -> Desk {
        let folder = tempfile::tempdir().expect("Ordner");
        let projects = Projects::new(folder.path().join("Logik-Lab"), folder.path().join("merkliste.json"));
        Desk { folder, projects }
    }

    fn files(all: &[(&str, &str)]) -> BTreeMap<String, String> {
        all.iter().map(|(path, text)| (path.to_string(), text.to_string())).collect()
    }

    #[test]
    fn anlegen_schreiben_umbenennen_und_wieder_laden() {
        let Desk { folder: _folder, projects } = desk();
        assert_eq!(projects.list().expect("leer"), []);
        let made = projects.create("Mein Rechner", &files(&[("a.chip", "alt"), ("teile/b.chip", "b")])).expect("neu");
        let root = made.root.as_str();
        projects.write_file(root, "a.chip", "neu").expect("speichern");
        projects.make_folder(root, "leer").expect("Ordner");
        projects.move_entry(root, "teile", "bauteile").expect("Ordner umbenennen");
        projects.move_entry(root, "a.chip", "A.chip").expect("nur Schreibweise");

        let loaded = projects.load(root).expect("laden");
        assert_eq!(loaded.files, files(&[("A.chip", "neu"), ("bauteile/b.chip", "b")]));
        let mut folders = loaded.folders.clone();
        folders.sort();
        assert_eq!(folders, ["bauteile", "leer"]);
        let listed = projects.list().expect("Liste");
        assert_eq!((listed.len(), listed[0].name.as_str(), listed[0].linked), (1, "Mein Rechner", false));
        assert!(listed[0].changed_at > 0);
    }

    #[test]
    fn nichts_wird_still_ueberschrieben() {
        let Desk { folder: _folder, projects } = desk();
        let made = projects.create("P", &files(&[("a.chip", "a"), ("b.chip", "b")])).expect("neu");
        let root = made.root.as_str();
        assert!(matches!(projects.create("P", &BTreeMap::new()), Err(ProjectError::Exists(_))));
        assert!(matches!(projects.move_entry(root, "a.chip", "b.chip"), Err(ProjectError::Exists(_))));
        assert!(matches!(projects.make_folder(root, "a.chip"), Err(ProjectError::Exists(_))));
        fs::write(Path::new(root).join("bild.txt"), [0xff, 0xfe, 0x00]).expect("Datei");
        assert!(matches!(projects.write_file(root, "bild.txt", "x"), Err(ProjectError::Foreign(_))));
        assert_eq!(projects.load(root).expect("laden").files, files(&[("a.chip", "a"), ("b.chip", "b")]));
    }

    #[test]
    fn pfade_bleiben_im_projekt() {
        let Desk { folder, projects } = desk();
        let made = projects.create("P", &BTreeMap::new()).expect("neu");
        let root = made.root.as_str();
        for path in ["../x.chip", "/x.chip", "a//b.chip", "", ".git/x.txt", "a\\b.chip", "c:x.chip", "ordner./x.chip"] {
            assert!(matches!(projects.write_file(root, path, ""), Err(ProjectError::BadPath(_))), "{path}");
        }
        assert!(matches!(projects.write_file(root, "start.sh", ""), Err(ProjectError::BadEnding)));
        assert!(matches!(projects.move_entry(root, "a", "../b"), Err(ProjectError::BadPath(_))));
        for name in ["..", "a/b", ""] {
            assert!(matches!(projects.create(name, &BTreeMap::new()), Err(ProjectError::BadPath(_))), "{name}");
        }
        let elsewhere = folder.path().display().to_string();
        assert!(matches!(projects.load(&elsewhere), Err(ProjectError::UnknownProject)));
        assert!(matches!(projects.load(&format!("{root}/..")), Err(ProjectError::UnknownProject)));
    }

    #[cfg(unix)]
    #[test]
    fn verweise_fuehren_nicht_hinaus() {
        let Desk { folder, projects } = desk();
        fs::write(folder.path().join("geheim.txt"), "geheim").expect("Datei");
        let made = projects.create("P", &BTreeMap::new()).expect("neu");
        let link = Path::new(&made.root).join("raus");
        std::os::unix::fs::symlink(folder.path(), &link).expect("Verweis");
        assert_eq!(projects.load(&made.root).expect("laden").files, BTreeMap::new());
        assert!(matches!(projects.write_file(&made.root, "raus/geheim.txt", "x"), Err(ProjectError::BadPath(_))));
    }

    #[test]
    fn geoeffnete_ordner_bleiben_gemerkt_und_werden_nie_geloescht() {
        let Desk { folder, projects } = desk();
        let other = folder.path().join("USB-Stick");
        fs::create_dir(&other).expect("Ordner");
        fs::write(other.join("x.chip"), "x").expect("Datei");
        let opened = projects.open(&other).expect("öffnen");
        assert!(opened.linked);

        let restarted = Projects::new(folder.path().join("Logik-Lab"), folder.path().join("merkliste.json"));
        assert_eq!(restarted.list().expect("Liste").len(), 1);
        restarted.remove_project(&opened.root).expect("aus der Liste");
        assert_eq!(restarted.list().expect("Liste"), []);
        assert!(other.join("x.chip").exists());
        assert!(matches!(restarted.load(&opened.root), Err(ProjectError::UnknownProject)));
    }

    #[test]
    fn der_sammelordner_ist_kein_projekt() {
        let Desk { folder, projects } = desk();
        projects.create("P", &BTreeMap::new()).expect("neu");
        assert!(matches!(projects.open(&folder.path().join("Logik-Lab")), Err(ProjectError::WholeCollection)));
    }
}
