//! Umwandlung der Ergebnisse in eine Form, die JavaScript versteht.

use logik_core::diag::{Diagnostic, Span};
use logik_core::project::Project;
use serde_json::{Value, json};

/// Größere ganze Zahlen kann JavaScript nicht genau darstellen.
const MAX_SAFE: u64 = (1 << 53) - 1;

/// Zahlen über 53 Bit gehen als Text hinüber.
pub fn number(value: u64) -> Value {
    if value <= MAX_SAFE { json!(value) } else { json!(value.to_string()) }
}

pub fn numbers(values: impl IntoIterator<Item = u64>) -> Value {
    values.into_iter().map(number).collect()
}

/// Liest eine Zahl, die als Zahl oder als Text kommt.
pub fn parse_number(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str()?.parse().ok())
}

/// Stelle im Text. Der Editor zählt in UTF-16, der Kern in Bytes.
pub fn span(project: &Project, span: Span) -> Value {
    let Some(file) = project.files.get(span.file as usize) else { return Value::Null };
    let place = |offset: u32| {
        let offset = (offset as usize).min(file.text.len());
        if file.text.is_ascii() {
            return offset;
        }
        file.text.char_indices().take_while(|(i, _)| *i < offset).map(|(_, c)| c.len_utf16()).sum()
    };
    json!({ "file": file.path, "from": place(span.start), "to": place(span.end) })
}

pub fn diagnostic(project: &Project, diag: &Diagnostic) -> Value {
    json!({
        "severity": diag.severity,
        "message": diag.message,
        "hint": diag.hint,
        "fix": diag.fix,
        "span": span(project, diag.span),
    })
}
