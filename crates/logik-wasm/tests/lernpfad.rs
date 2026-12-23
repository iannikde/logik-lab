//! Jede Aufgabe muss lösbar sein: Die Musterlösung besteht, der Anfang noch nicht.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use logik_wasm::Session;
use serde_json::{Value, json};

struct Lesson {
    folder: String,
    file: String,
    needs: Vec<String>,
    allowed: Vec<String>,
    start: String,
    exam: String,
    solution: String,
}

fn strings(value: &Value) -> Vec<String> {
    value.as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect()
}

fn lessons() -> Vec<Lesson> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lernpfad");
    let mut folders: Vec<_> = fs::read_dir(root).expect("Lernpfad").map(|e| e.expect("Ordner").path()).collect();
    folders.sort();
    let load = |folder: &std::path::PathBuf| {
        let read =
            |name: &str| fs::read_to_string(folder.join(name)).unwrap_or_else(|e| panic!("{folder:?}/{name}: {e}"));
        let info: Value = serde_json::from_str(&read("lektion.json")).expect("lektion.json");
        for field in ["titel", "kapitel", "stufe", "datei"] {
            assert!(info[field].is_string(), "{folder:?}: Angabe {field} fehlt");
        }
        assert!(read("aufgabe.md").starts_with("# "), "{folder:?}: Der Text braucht eine Überschrift");
        Lesson {
            folder: folder.file_name().expect("Name").to_string_lossy().into_owned(),
            file: info["datei"].as_str().expect("Datei").to_string(),
            needs: strings(&info["braucht"]),
            allowed: strings(&info["erlaubt"]),
            start: read("start.chip"),
            exam: read("pruefung.chip"),
            solution: read("loesung.chip"),
        }
    };
    folders.iter().filter(|f| f.is_dir()).map(load).collect()
}

/// Sammelt die Lösungen früherer Aufgaben, die hier eingebunden werden.
fn provide(lessons: &[Lesson], needs: &[String], files: &mut BTreeMap<String, String>) {
    for name in needs {
        let lesson = lessons.iter().find(|l| l.file == *name).unwrap_or_else(|| panic!("Aufgabe {name} gibt es nicht"));
        files.insert(format!("{name}.chip"), lesson.solution.clone());
        provide(lessons, &lesson.needs, files);
    }
}

fn judge(lessons: &[Lesson], lesson: &Lesson, text: &str) -> (bool, Value) {
    let mut files = BTreeMap::new();
    provide(lessons, &lesson.needs, &mut files);
    files.insert(format!("{}.chip", lesson.file), text.to_string());
    files.insert("pruefung.chip".to_string(), lesson.exam.clone());
    let request = json!({ "cmd": "judge", "files": files, "file": "pruefung.chip" });
    let reply = Session::default().handle(request.to_string().as_bytes(), &[]);
    let answer: Value = serde_json::from_slice(&reply.text).expect("Antwort");
    let forbidden = strings(&answer["ok"]["parts"]).iter().any(|p| !lesson.allowed.contains(p));
    let allowed = lesson.allowed.is_empty() || !forbidden;
    (answer["ok"]["passed"] == json!(true) && allowed, answer)
}

#[test]
fn alle_aufgaben_sind_loesbar_und_noch_nicht_geloest() {
    let lessons = lessons();
    assert!(lessons.len() >= 20);
    let mut problems = Vec::new();
    for lesson in &lessons {
        let (passed, answer) = judge(&lessons, lesson, &lesson.solution);
        if !passed {
            problems.push(format!("{}: Lösung fällt durch: {:.900}", lesson.folder, answer.to_string()));
        }
        let (passed, answer) = judge(&lessons, lesson, &lesson.start);
        if passed {
            problems.push(format!("{}: Der Anfang besteht schon", lesson.folder));
        }
        if answer["ok"]["diagnostics"] != json!([]) {
            problems.push(format!("{}: Der Anfang hat Fehler: {}", lesson.folder, answer["ok"]["diagnostics"]));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n\n"));
}
