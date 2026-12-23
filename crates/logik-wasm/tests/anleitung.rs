//! Was in der Hilfe steht, muss auch funktionieren: Vollständige Beispiele daraus werden gebaut.

use logik_wasm::Session;
use serde_json::{Value, json};

const HELP: &str = include_str!("../../../docs/anleitungen/sprache.md");

#[test]
fn beispiele_der_hilfe_sind_fehlerfrei() {
    let blocks: Vec<&str> = HELP.split("```").skip(1).step_by(2).map(str::trim).collect();
    let whole: Vec<&str> =
        blocks.into_iter().filter(|b| b.starts_with("chip ") || b.starts_with("main chip ")).collect();
    assert!(whole.len() >= 2, "Die Hilfe enthält kaum noch ganze Beispiele");
    for text in whole {
        let request = json!({ "cmd": "check", "files": { "hilfe.chip": text } });
        let reply = Session::default().handle(request.to_string().as_bytes(), &[]);
        let answer: Value = serde_json::from_slice(&reply.text).expect("Antwort");
        assert_eq!(answer["ok"]["diagnostics"], json!([]), "{text}");
    }
}
