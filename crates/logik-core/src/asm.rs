//! Assembler für selbst entworfene Befehlssätze.
//!
//! Eine `.isa`-Datei beschreibt die Befehle, eine `.asm`-Datei benutzt sie.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use crate::diag::{Diagnostic, Span, closest};
use crate::netlist::mask;
use crate::project::Project;

pub const ASM_ENDING: &str = ".asm";
pub const ISA_ENDING: &str = ".isa";

type Parsed<T> = Result<T, Diagnostic>;

// -------------------------------------------------------------------- Zerlegen

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Word(String),
    Num { value: i64, width: Option<u32> },
    Text(String),
    Sym(&'static str),
}

struct Line {
    number: u32,
    tokens: Vec<(Tok, Span)>,
    end: Span,
}

const SYMBOLS: [&str; 13] = ["=>", "++", ",", ":", "+", "-", "*", "(", ")", "=", "{", "}", "."];

/// Zerlegt in Zeilen. Kommentare beginnen mit `;` oder `//`.
fn lines(file: u32, text: &str, diags: &mut Vec<Diagnostic>) -> Vec<Line> {
    let mut result = Vec::new();
    let mut offset = 0;
    for (index, line) in text.split_inclusive('\n').enumerate() {
        let mut tokens = Vec::new();
        let mut pos = 0;
        let span = |from: usize, to: usize| Span { file, start: (offset + from) as u32, end: (offset + to) as u32 };
        while let Some(c) = line[pos..].chars().next() {
            let rest = &line[pos..];
            let start = pos;
            if c.is_whitespace() {
                pos += c.len_utf8();
                continue;
            }
            if c == ';' || rest.starts_with("//") {
                break;
            }
            let tok = if c.is_alphanumeric() || c == '_' || c == '.' && rest[1..].starts_with(char::is_alphabetic) {
                let len = rest
                    .char_indices()
                    .skip(1)
                    .find(|(_, c)| !c.is_alphanumeric() && *c != '_')
                    .map_or(rest.len(), |(i, _)| i);
                pos += len;
                if c.is_ascii_digit() { number(&rest[..len]) } else { Some(Tok::Word(rest[..len].to_string())) }
            } else if c == '"' {
                let end = rest[1..].find(['"', '\n']).unwrap_or(rest.len() - 1);
                pos += (end + 2).min(rest.len());
                rest[1 + end..].starts_with('"').then(|| Tok::Text(rest[1..1 + end].replace("\\n", "\n")))
            } else if c == '\'' {
                let letter = rest[1..].chars().next().unwrap_or('\n');
                let closed = rest[1..].strip_prefix(letter).is_some_and(|r| r.starts_with('\''));
                pos += if closed { 2 + letter.len_utf8() } else { 1 };
                closed.then_some(Tok::Num { value: letter as i64, width: None })
            } else if let Some(symbol) = SYMBOLS.iter().find(|s| rest.starts_with(**s)) {
                pos += symbol.len();
                Some(Tok::Sym(symbol))
            } else {
                pos += c.len_utf8();
                None
            };
            match tok {
                Some(tok) => tokens.push((tok, span(start, pos))),
                None => {
                    let message = format!("Mit „{}“ kann ich nichts anfangen.", line[start..pos].trim_end());
                    diags.push(Diagnostic::error(span(start, pos), message));
                }
            }
        }
        let trimmed = line.trim_end().len();
        result.push(Line { number: index as u32 + 1, tokens, end: span(trimmed.saturating_sub(1), trimmed) });
        offset += line.len();
    }
    result
}

fn number(word: &str) -> Option<Tok> {
    let clean = word.replace('_', "").to_lowercase();
    let (digits, radix, bits) = match clean.get(..2) {
        Some("0x") => (&clean[2..], 16, 4),
        Some("0b") => (&clean[2..], 2, 1),
        _ => (&clean[..], 10, 0),
    };
    let value = i64::from_str_radix(digits, radix).ok()?;
    Some(Tok::Num { value, width: (bits > 0).then_some(digits.len() as u32 * bits) })
}

/// Liest die Teile einer Zeile nacheinander.
struct Cursor<'l> {
    line: &'l Line,
    pos: usize,
}

impl Cursor<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.line.tokens.get(self.pos).map(|(t, _)| t)
    }

    fn span(&self) -> Span {
        self.line.tokens.get(self.pos).map_or(self.line.end, |(_, s)| *s)
    }

    fn eat(&mut self, symbol: &str) -> bool {
        let found = matches!(self.peek(), Some(Tok::Sym(s)) if *s == symbol);
        self.pos += usize::from(found);
        found
    }

    fn word(&mut self, what: &str) -> Parsed<(String, Span)> {
        let span = self.span();
        match self.peek() {
            Some(Tok::Word(word)) => {
                let word = word.clone();
                self.pos += 1;
                Ok((word, span))
            }
            _ => Err(Diagnostic::error(span, format!("Hier fehlt {what}."))),
        }
    }

    fn expect(&mut self, symbol: &str) -> Parsed<()> {
        let span = self.span();
        if self.eat(symbol) { Ok(()) } else { Err(Diagnostic::error(span, format!("Hier fehlt „{symbol}“."))) }
    }

    fn done(&self) -> Parsed<()> {
        if self.pos >= self.line.tokens.len() {
            return Ok(());
        }
        Err(Diagnostic::error(self.span(), "Hier steht zu viel in der Zeile."))
    }
}

// -------------------------------------------------------------------- Befehlssatz

#[derive(Clone, Debug, PartialEq)]
enum OperandKind {
    Register,
    Plain(u32),
    Signed(u32),
    /// Abstand zum nächsten Befehl.
    Relative(u32),
}

#[derive(Clone, Debug)]
enum Field {
    Bits { value: u64, width: u32 },
    Operand(usize),
}

#[derive(Clone, Debug)]
struct Instruction {
    operands: Vec<(String, OperandKind)>,
    fields: Vec<Field>,
    words: u32,
}

#[derive(Clone, Debug)]
pub struct Isa {
    word: u32,
    registers: Vec<String>,
    register_width: u32,
    instructions: BTreeMap<String, Instruction>,
}

pub fn parse_isa(file: u32, text: &str) -> (Option<Isa>, Vec<Diagnostic>) {
    let mut diags = Vec::new();
    let lines = lines(file, text, &mut diags);
    let mut isa = Isa { word: 16, registers: Vec::new(), register_width: 0, instructions: BTreeMap::new() };
    let mut opened = false;
    for line in lines.iter().filter(|l| !l.tokens.is_empty()) {
        if let Err(diag) = isa_line(&mut isa, line, &mut opened) {
            diags.push(diag);
        }
    }
    let failed = diags.iter().any(Diagnostic::is_error);
    ((!failed).then_some(isa), diags)
}

fn isa_line(isa: &mut Isa, line: &Line, opened: &mut bool) -> Parsed<()> {
    let mut c = Cursor { line, pos: 0 };
    if !*opened {
        let (word, span) = c.word("„isa“")?;
        if word != "isa" {
            return Err(Diagnostic::error(span, "Ein Befehlssatz beginnt mit „isa Name {“."));
        }
        c.word("der Name des Befehlssatzes")?;
        c.expect("{")?;
        *opened = true;
        return c.done();
    }
    if c.eat("}") {
        return c.done();
    }
    let (name, span) = c.word("der Name eines Befehls")?;
    match name.as_str() {
        "word" => {
            let span = c.span();
            match c.peek() {
                Some(Tok::Num { value, .. }) if (4..=64).contains(value) => isa.word = *value as u32,
                _ => return Err(Diagnostic::error(span, "Ein Wort hat 4 bis 64 Bit.")),
            }
            c.pos += 1;
            c.done()
        }
        "registers" => {
            loop {
                isa.registers.push(c.word("der Name eines Registers")?.0);
                if !c.eat(",") {
                    break;
                }
            }
            isa.register_width = crate::elab::address_width(isa.registers.len() as u32);
            c.done()
        }
        _ => {
            let instruction = instruction(isa, &mut c)?;
            if isa.instructions.insert(name.clone(), instruction).is_some() {
                return Err(Diagnostic::error(span, format!("Den Befehl „{name}“ gibt es schon.")));
            }
            c.done()
        }
    }
}

fn instruction(isa: &Isa, c: &mut Cursor) -> Parsed<Instruction> {
    let mut operands: Vec<(String, OperandKind)> = Vec::new();
    while !matches!(c.peek(), Some(Tok::Sym("=>")) | None) {
        let (name, _) = c.word("der Name eines Teils")?;
        c.expect(":")?;
        let span = c.span();
        let kind = match c.peek() {
            Some(Tok::Num { value, .. }) => OperandKind::Plain(*value as u32),
            Some(Tok::Word(w)) if w == "reg" => OperandKind::Register,
            Some(Tok::Word(w)) if w == "signed" || w == "relative" => {
                let relative = w == "relative";
                c.pos += 1;
                match c.peek() {
                    Some(Tok::Num { value, .. }) if relative => OperandKind::Relative(*value as u32),
                    Some(Tok::Num { value, .. }) => OperandKind::Signed(*value as u32),
                    _ => return Err(Diagnostic::error(c.span(), "Hier fehlt die Zahl der Bits.")),
                }
            }
            _ => {
                return Err(Diagnostic::error(
                    span,
                    "Hier steht „reg“, eine Zahl von Bits, „signed 6“ oder „relative 9“.",
                ));
            }
        };
        c.pos += 1;
        operands.push((name, kind));
        if !c.eat(",") {
            break;
        }
    }
    let arrow = c.span();
    c.expect("=>")?;
    let mut fields = Vec::new();
    let mut width = 0;
    loop {
        let span = c.span();
        match c.peek() {
            Some(Tok::Num { value, width: Some(w) }) => {
                fields.push(Field::Bits { value: *value as u64, width: *w });
                width += w;
            }
            Some(Tok::Word(name)) => {
                let Some(index) = operands.iter().position(|(n, _)| n == name) else {
                    return Err(Diagnostic::error(span, format!("„{name}“ steht nicht links vom Pfeil.")));
                };
                fields.push(Field::Operand(index));
                width += operand_width(isa, &operands[index].1);
            }
            _ => return Err(Diagnostic::error(span, "Hier steht 0b…, 0x… oder ein Name von links.")),
        }
        c.pos += 1;
        if !c.eat("++") {
            break;
        }
    }
    if width == 0 || width % isa.word != 0 {
        let message = format!("Der Befehl hat {width} Bit, er muss genau in Wörter zu {} Bit passen.", isa.word);
        return Err(Diagnostic::error(arrow, message));
    }
    Ok(Instruction { operands, fields, words: width / isa.word })
}

fn operand_width(isa: &Isa, kind: &OperandKind) -> u32 {
    match kind {
        OperandKind::Register => isa.register_width,
        OperandKind::Plain(w) | OperandKind::Signed(w) | OperandKind::Relative(w) => *w,
    }
}

// -------------------------------------------------------------------- Programm

#[derive(Clone, Debug, Default, Serialize)]
pub struct Assembled {
    pub words: Vec<u64>,
    /// Zeile im Programm und Adresse ihres ersten Wortes.
    pub listing: Vec<(u32, u32, u32)>,
    pub labels: BTreeMap<String, i64>,
}

pub fn assemble(project: &Project, file: u32) -> Parsed<Assembled> {
    let (result, diags) = assemble_all(project, file);
    match diags.into_iter().find(Diagnostic::is_error) {
        Some(diag) => Err(diag),
        None => Ok(result),
    }
}

/// Übersetzt ein Programm und meldet alle Fehler auf einmal.
pub fn assemble_all(project: &Project, file: u32) -> (Assembled, Vec<Diagnostic>) {
    let mut diags = Vec::new();
    let lines = lines(file, &project.files[file as usize].text, &mut diags);
    let isa = match find_isa(project, file, &lines) {
        Ok(isa) => isa,
        Err(diag) => {
            diags.push(diag);
            return (Assembled::default(), diags);
        }
    };
    let mut asm =
        Assembler { isa: &isa, symbols: HashMap::new(), result: Assembled::default(), address: 0, emit: false };
    for emit in [false, true] {
        asm.emit = emit;
        asm.address = 0;
        for line in lines.iter().filter(|l| !l.tokens.is_empty()) {
            if let Err(diag) = asm.line(line)
                && !diags.contains(&diag)
            {
                diags.push(diag);
            }
        }
    }
    asm.result.labels = asm.symbols.into_iter().collect();
    (asm.result, diags)
}

fn find_isa(project: &Project, file: u32, lines: &[Line]) -> Parsed<Isa> {
    let first = lines.iter().find(|l| !l.tokens.is_empty());
    let named = first.and_then(|l| match l.tokens.as_slice() {
        [(Tok::Word(w), _), (Tok::Text(path), span)] if w == "use" => Some((path.clone(), *span)),
        _ => None,
    });
    let target = match &named {
        Some((path, span)) => project
            .resolve(file, path, ISA_ENDING)
            .ok_or_else(|| Diagnostic::error(*span, format!("Den Befehlssatz „{path}“ gibt es nicht.")))?,
        None => {
            let all: Vec<usize> =
                (0..project.files.len()).filter(|i| project.files[*i].path.ends_with(ISA_ENDING)).collect();
            let [only] = all.as_slice() else {
                let span = first.map_or(Span { file, ..Span::default() }, |l| l.tokens[0].1);
                return Err(Diagnostic::error(span, "Welcher Befehlssatz gilt hier?")
                    .hint("Schreibe in die erste Zeile zum Beispiel: use \"mini16.isa\""));
            };
            *only as u32
        }
    };
    let (isa, diags) = parse_isa(target, &project.files[target as usize].text);
    isa.ok_or_else(|| {
        diags.into_iter().next().unwrap_or_else(|| Diagnostic::error(Span::default(), "Der Befehlssatz ist leer."))
    })
}

struct Assembler<'i> {
    isa: &'i Isa,
    symbols: HashMap<String, i64>,
    result: Assembled,
    address: u32,
    /// Erster Durchgang sammelt Marken, der zweite erzeugt die Wörter.
    emit: bool,
}

impl Assembler<'_> {
    fn line(&mut self, line: &Line) -> Parsed<()> {
        let mut c = Cursor { line, pos: 0 };
        while let [(Tok::Word(name), span), (Tok::Sym(":"), _), ..] = &line.tokens[c.pos..] {
            self.define(name, i64::from(self.address), *span)?;
            c.pos += 2;
        }
        if c.peek().is_none() {
            return Ok(());
        }
        if let [(Tok::Word(name), span), (Tok::Sym("="), _), ..] = &line.tokens[c.pos..] {
            c.pos += 2;
            let value = self.value(&mut c)?;
            self.define(name, value, *span)?;
            return c.done();
        }
        let (name, span) = c.word("ein Befehl")?;
        let start = self.address;
        match name.as_str() {
            "use" => return Ok(()),
            ".org" => {
                let target = self.value(&mut c)?;
                if target < i64::from(self.address) || target > 1 << 26 {
                    return Err(Diagnostic::error(
                        span,
                        format!("Rückwärts geht es nicht, hier ist schon Adresse {}.", self.address),
                    ));
                }
                self.pad(target as u32);
            }
            ".space" => {
                let count = self.value(&mut c)?.clamp(0, 1 << 26) as u32;
                self.pad(self.address + count);
            }
            ".word" => loop {
                let at = c.span();
                let value = self.value(&mut c)?;
                let bits = self.fit(value, &OperandKind::Plain(self.isa.word), at)?;
                self.push(bits);
                if !c.eat(",") {
                    break;
                }
            },
            ".text" => {
                let Some(Tok::Text(text)) = c.peek().cloned() else {
                    return Err(Diagnostic::error(c.span(), "Nach .text steht ein Text in Anführungszeichen."));
                };
                c.pos += 1;
                for letter in text.chars() {
                    self.push(letter as u64);
                }
                self.push(0);
            }
            _ => self.instruction(&name, span, &mut c)?,
        }
        if self.emit && self.address > start {
            self.result.listing.push((line.number, start, self.address - start));
        }
        c.done()
    }

    fn define(&mut self, name: &str, value: i64, span: Span) -> Parsed<()> {
        if !self.emit && self.symbols.insert(name.to_string(), value).is_some() {
            return Err(Diagnostic::error(span, format!("„{name}“ gibt es schon.")));
        }
        Ok(())
    }

    fn push(&mut self, word: u64) {
        if self.emit {
            self.result.words.push(word);
        }
        self.address += 1;
    }

    fn pad(&mut self, target: u32) {
        while self.address < target {
            self.push(0);
        }
    }

    fn instruction(&mut self, name: &str, span: Span, c: &mut Cursor) -> Parsed<()> {
        let Some(found) = self.isa.instructions.get(name) else {
            let diag = Diagnostic::error(span, format!("Den Befehl „{name}“ kennt dieser Prozessor nicht."));
            let names = self.isa.instructions.keys().map(String::as_str);
            return Err(match closest(name, names.clone()) {
                Some(other) => diag.hint(format!("Meintest du „{other}“?")),
                None => diag.hint(format!("Befehle: {}", names.collect::<Vec<_>>().join(", "))),
            });
        };
        let mut values = Vec::new();
        for (index, (operand, kind)) in found.operands.iter().enumerate() {
            if index > 0 {
                c.eat(",");
            }
            let at = c.span();
            if c.peek().is_none() {
                let all: Vec<&str> = found.operands.iter().map(|(n, _)| n.as_str()).collect();
                return Err(Diagnostic::error(span, format!("Bei „{name}“ fehlt „{operand}“."))
                    .hint(format!("Schreibe: {name} {}", all.join(", "))));
            }
            let value = match kind {
                OperandKind::Register => self.register(c)?,
                OperandKind::Relative(_) => self.value(c)? - i64::from(self.address + found.words),
                OperandKind::Plain(_) | OperandKind::Signed(_) => self.value(c)?,
            };
            values.push(self.fit(value, kind, at)?);
        }
        let mut bits: u128 = 0;
        for field in &found.fields {
            let (value, width) = match field {
                Field::Bits { value, width } => (*value, *width),
                Field::Operand(index) => (values[*index], operand_width(self.isa, &found.operands[*index].1)),
            };
            bits = bits << width | u128::from(value);
        }
        for index in (0..found.words).rev() {
            self.push((bits >> (index * self.isa.word)) as u64 & mask(self.isa.word));
        }
        Ok(())
    }

    fn register(&self, c: &mut Cursor) -> Parsed<i64> {
        let (name, span) = c.word("ein Register")?;
        let found = self.isa.registers.iter().position(|r| *r == name);
        found.map(|index| index as i64).ok_or_else(|| {
            Diagnostic::error(span, format!("„{name}“ ist kein Register."))
                .hint(format!("Register: {}", self.isa.registers.join(", ")))
        })
    }

    fn fit(&self, value: i64, kind: &OperandKind, span: Span) -> Parsed<u64> {
        let width = operand_width(self.isa, kind);
        let half = 1i128 << (width - 1);
        let max = match kind {
            OperandKind::Signed(_) | OperandKind::Relative(_) => half,
            OperandKind::Plain(_) | OperandKind::Register => half * 2,
        };
        let wide = i128::from(value);
        // Im ersten Durchgang sind spätere Marken noch unbekannt.
        if self.emit && (wide < -half || wide >= max) {
            let what = if matches!(kind, OperandKind::Relative(_)) {
                "Das Sprungziel ist zu weit weg"
            } else {
                "Die Zahl passt nicht"
            };
            return Err(Diagnostic::error(span, format!("{what}: {value}, erlaubt ist {} bis {}.", -half, max - 1)));
        }
        Ok(value as u64 & mask(width))
    }

    fn value(&self, c: &mut Cursor) -> Parsed<i64> {
        let mut total = self.product(c)?;
        loop {
            if c.eat("+") {
                total = total.wrapping_add(self.product(c)?);
            } else if c.eat("-") {
                total = total.wrapping_sub(self.product(c)?);
            } else {
                return Ok(total);
            }
        }
    }

    fn product(&self, c: &mut Cursor) -> Parsed<i64> {
        let mut total = self.atom(c)?;
        while c.eat("*") {
            total = total.wrapping_mul(self.atom(c)?);
        }
        Ok(total)
    }

    fn atom(&self, c: &mut Cursor) -> Parsed<i64> {
        let span = c.span();
        if c.eat("-") {
            return Ok(-self.atom(c)?);
        }
        if c.eat("(") {
            let value = self.value(c)?;
            c.expect(")")?;
            return Ok(value);
        }
        let result = match c.peek() {
            Some(Tok::Num { value, .. }) => *value,
            Some(Tok::Word(name)) => match self.symbols.get(name) {
                Some(value) => *value,
                None if !self.emit => 0,
                None => {
                    let diag = Diagnostic::error(span, format!("Die Marke „{name}“ gibt es nicht."));
                    let other = closest(name, self.symbols.keys().map(String::as_str));
                    return Err(match other {
                        Some(other) => diag.hint(format!("Meintest du „{other}“?")),
                        None => diag.hint(format!("Eine Marke steht am Zeilenanfang: {name}:")),
                    });
                }
            },
            _ => return Err(Diagnostic::error(span, "Hier fehlt eine Zahl oder eine Marke.")),
        };
        c.pos += 1;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ISA: &str = "isa T {\n word 16\n registers r0, r1, r2, r3, r4, r5, r6, r7\n\
        add rd: reg, ra: reg, rb: reg => 0x0 ++ rd ++ ra ++ rb ++ 0b000\n\
        li rd: reg, value: 16 => 0x2 ++ rd ++ 0b000000000 ++ value\n\
        bnz rd: reg, target: relative 9 => 0x5 ++ rd ++ target\n}";

    fn run(program: &str) -> (Assembled, Vec<Diagnostic>) {
        let files = [("p.asm", program), ("t.isa", ISA)].map(|(p, t)| (p.to_string(), t.to_string()));
        assemble_all(&Project::new(files.into()), 0)
    }

    #[test]
    fn uebersetzt_befehle_marken_und_daten() {
        let (asm, diags) = run(
            "N = 2 + 1\n li r1, text ; laden\nloop: add r2, r1, r1\n bnz r2, loop\ntext: .text \"Hi\"\n .word N, 'A'",
        );
        assert!(diags.is_empty(), "{diags:?}");
        assert_eq!(asm.words, vec![0x2200, 4, 0x0448, 0x5000 | 2 << 9 | 0x1FE, 72, 105, 0, 3, 65]);
    }

    #[test]
    fn meldet_fehler_mit_vorschlag() {
        let (_, diags) = run("ad r1, r2, r3\nadd r1, r9, r3\nbnz r1, wo\n");
        assert_eq!(diags.len(), 3, "{diags:?}");
        assert_eq!(diags[0].hint.as_deref(), Some("Meintest du „add“?"));
    }
}
