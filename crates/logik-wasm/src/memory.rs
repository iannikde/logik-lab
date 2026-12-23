//! Die Schnittstelle nach außen: einfache Funktionen, die jede Umgebung mit WebAssembly aufrufen kann.
//!
//! Ablauf eines Aufrufs: mit `reserve` Platz holen, Bytes hineinschreiben, `call` aufrufen, Antwort über
//! `text_*` und `bytes_*` lesen. Die Antwort gilt bis zum nächsten Aufruf.

use std::cell::RefCell;

use crate::session::{Reply, Session};

#[derive(Default)]
struct State {
    session: Session,
    input: Vec<u8>,
    reply: Reply,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// Platz für die nächste Eingabe. Der Zeiger gilt bis zum nächsten `call`.
#[unsafe(no_mangle)]
pub extern "C" fn reserve(size: usize) -> *mut u8 {
    STATE.with_borrow_mut(|state| {
        state.input.clear();
        state.input.resize(size, 0);
        state.input.as_mut_ptr()
    })
}

/// Führt einen Auftrag aus. Die ersten `text` Bytes der Eingabe sind JSON, der Rest sind rohe Daten.
#[unsafe(no_mangle)]
pub extern "C" fn call(text: usize) {
    STATE.with_borrow_mut(|state| {
        let input = std::mem::take(&mut state.input);
        let (text, bytes) = input.split_at(text.min(input.len()));
        state.reply = state.session.handle(text, bytes);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn text_start() -> *const u8 {
    STATE.with_borrow(|state| state.reply.text.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn text_size() -> usize {
    STATE.with_borrow(|state| state.reply.text.len())
}

#[unsafe(no_mangle)]
pub extern "C" fn bytes_start() -> *const u8 {
    STATE.with_borrow(|state| state.reply.bytes.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn bytes_size() -> usize {
    STATE.with_borrow(|state| state.reply.bytes.len())
}
