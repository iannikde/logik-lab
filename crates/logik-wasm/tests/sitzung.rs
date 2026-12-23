//! Prüft die Aufträge der Oberfläche so, wie die App sie stellt.

use logik_wasm::Session;
use serde_json::{Value, json};

fn ask(session: &mut Session, request: Value) -> Value {
    ask_bytes(session, request, &[]).0
}

#[track_caller]
fn ask_bytes(session: &mut Session, request: Value, bytes: &[u8]) -> (Value, Vec<u8>) {
    let reply = session.handle(request.to_string().as_bytes(), bytes);
    let answer: Value = serde_json::from_slice(&reply.text).expect("JSON");
    assert!(answer["error"].is_null(), "{answer}");
    (answer["ok"].clone(), reply.bytes)
}

fn opened(source: &str, chip: &str) -> Session {
    let mut session = Session::default();
    let found = ask(&mut session, json!({ "cmd": "check", "files": { "a.chip": source } }));
    assert_eq!(found["diagnostics"], json!([]), "{found}");
    let info = ask(&mut session, json!({ "cmd": "open", "file": "a.chip", "chip": chip }));
    assert!(info["problem"].is_null(), "{info}");
    session
}

const COUNTER: &str = "
chip Plus1 { in a[8]  out y[8]
  y = a + 1
}
main chip Zaehler { in an  out wert[8], gross
  reg z[8] = 250
  p = Plus1(z)
  z <- p.y when an
  wert = z
  gross = z > 252
  mem m[16][8]
  m[z[0..3]] <- z when an
}";

#[test]
fn schaltplan_zeigt_bauteile_und_werte() {
    let mut session = opened(COUNTER, "Zaehler");
    let drawn = ask(&mut session, json!({ "cmd": "view", "inst": 0 }));
    let labels: Vec<&str> =
        drawn["blocks"].as_array().expect("Bauteile").iter().filter_map(|b| b["label"].as_str()).collect();
    for wanted in ["an", "wert", "gross", "z", "p", "m"] {
        assert!(labels.contains(&wanted), "{wanted} fehlt in {labels:?}");
    }
    ask(&mut session, json!({ "cmd": "set", "values": [[0, 1]] }));
    let state = ask(&mut session, json!({ "cmd": "run", "kind": "tick", "count": 3 }));
    assert_eq!(state["outputs"], json!([253, 1]));
    assert_eq!(state["wires"].as_array().map(Vec::len), drawn["wires"].as_array().map(Vec::len));
    let inside =
        drawn["blocks"].as_array().expect("Bauteile").iter().find(|b| b["label"] == "p").expect("p")["inst"].clone();
    let inner = ask(&mut session, json!({ "cmd": "view", "inst": inside }));
    assert_eq!(inner["path"][1]["chip"], "Plus1");
    let state = ask(&mut session, json!({ "cmd": "state" }));
    assert!(state["wires"].as_array().expect("Werte").contains(&json!(254)), "{state}");
}

#[test]
fn umlaute_verschieben_die_stelle_im_editor_nicht() {
    let mut session = Session::default();
    let source = "// Größe 😀\nchip A { in a out y\n y = b }";
    let found = ask(&mut session, json!({ "cmd": "check", "files": { "a.chip": source } }));
    let wrong =
        found["diagnostics"].as_array().expect("Meldungen").iter().find(|d| d["severity"] == "error").expect("Fehler");
    let units: Vec<u16> = source.encode_utf16().collect();
    let (from, to) = (wrong["span"]["from"].as_u64().expect("Anfang"), wrong["span"]["to"].as_u64().expect("Ende"));
    assert_eq!(String::from_utf16_lossy(&units[from as usize..to as usize]), "b");
}

#[test]
fn volldampf_gibt_seinen_stand_an_die_zeitlupe_zurueck() {
    let mut session = opened(COUNTER, "Zaehler");
    let (info, module) = ask_bytes(&mut session, json!({ "cmd": "compile", "optimized": true }), &[]);
    assert!(module.starts_with(b"\0asm"));
    // Statt das Modul laufen zu lassen, wird ein Speicherinhalt nachgestellt.
    let mut memory = vec![0u8; 4096];
    let mut put = |offset: &Value, value: u64| {
        let at = offset.as_u64().expect("Platz") as usize;
        memory[at..at + 8].copy_from_slice(&value.to_le_bytes());
    };
    put(&info["layout"]["regs"][0]["offset"], 255);
    put(&info["layout"]["inputs"][0]["offset"], 1);
    let (state, _) = ask_bytes(&mut session, json!({ "cmd": "load", "ticks": 5 }), &memory);
    assert_eq!((&state["outputs"], &state["ticks"]), (&json!([255, 1]), &json!(5)));
    let (saved, image) = ask_bytes(&mut session, json!({ "cmd": "save" }), &[]);
    assert_eq!(saved["ticks"], json!(5));
    let end = image.len();
    assert_eq!(image[..end], memory[..end], "Speichern und Laden müssen zueinander passen");
    let state = ask(&mut session, json!({ "cmd": "run", "kind": "tick", "count": 1 }));
    assert_eq!(state["outputs"], json!([0, 0]));
}

#[test]
fn wahrheitstabelle_wird_erzeugt() {
    let mut session = opened("chip Und { in a, b out y\n y = a & b }", "Und");
    let rows = ask(&mut session, json!({ "cmd": "table" }));
    assert_eq!(rows[3], json!({ "inputs": [1, 1], "outputs": [1] }));
    assert_eq!(rows.as_array().map(Vec::len), Some(4));
}

#[test]
fn aufgaben_werden_getrennt_vom_projekt_geprueft() {
    let mut session = Session::default();
    let exam = "import \"und\"\ntest Und { a b | y\n 1 1 | 1\n 1 0 | 0 }";
    let judge = |session: &mut Session, body: &str| {
        let files = json!({ "und.chip": body, "pruefung.chip": exam });
        ask(session, json!({ "cmd": "judge", "files": files, "file": "pruefung.chip" }))
    };
    let right = judge(&mut session, "chip Und { in a, b out y\n n = nand(a, b)\n y = nand(n, n) }");
    assert_eq!((&right["passed"], &right["parts"]), (&json!(true), &json!(["nand"])));
    let wrong = judge(&mut session, "chip Und { in a, b out y\n y = a | b }");
    assert_eq!(wrong["passed"], json!(false));
    assert_eq!(wrong["tests"][0]["rows"][1]["got"], json!([1]));
}
