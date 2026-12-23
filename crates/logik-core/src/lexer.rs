//! Zerlegt den Quelltext in Wörter, Zahlen und Zeichen.

use crate::diag::{Diagnostic, Span};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tok {
    Ident(String),
    /// `width` ist nur bei `0b…` und `0x…` bekannt.
    Num {
        value: u64,
        width: Option<u32>,
    },
    Str(String),
    Sym(&'static str),
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
    pub line: u32,
}

/// Längere Zeichen stehen vor ihren Anfängen.
const SYMBOLS: [&str; 32] = [
    "=>", "<-", "<<", "<=", ">>", ">=", "==", "!=", "++", "..", "{", "}", "(", ")", "[", "]", "<", ">", ",", ":", "?",
    "=", ".", "|", "^", "&", "~", "+", "-", "*", ";", "@",
];

/// Zeichen aus anderen Sprachen, für die es hier eine eigene Schreibweise gibt.
const FOREIGN: [(&str, &str); 6] = [
    ("&&", "Für UND schreibst du ein einzelnes &."),
    ("||", "Für ODER schreibst du ein einzelnes |."),
    ("!", "Für NICHT schreibst du ~, für „ungleich“ !=."),
    ("/", "Teilen gibt es als Gatter nicht. Für Kommentare schreibst du //."),
    ("%", "Einen Rest-Operator gibt es nicht."),
    ("'", "Text steht in doppelten Anführungszeichen."),
];

pub fn lex(file: u32, text: &str) -> (Vec<Token>, Vec<Diagnostic>) {
    let mut lexer = Lexer { file, text, pos: 0, line: 1, tokens: Vec::new(), diags: Vec::new() };
    lexer.run();
    (lexer.tokens, lexer.diags)
}

struct Lexer<'a> {
    file: u32,
    text: &'a str,
    pos: usize,
    line: u32,
    tokens: Vec<Token>,
    diags: Vec<Diagnostic>,
}

impl Lexer<'_> {
    fn run(&mut self) {
        while let Some(c) = self.rest().chars().next() {
            let start = self.pos;
            if c == '\n' {
                self.line += 1;
                self.pos += 1;
            } else if c.is_whitespace() {
                self.pos += c.len_utf8();
            } else if self.rest().starts_with("//") {
                self.pos += self.rest().find('\n').unwrap_or(self.rest().len());
            } else if c == '"' {
                self.string(start);
            } else if c.is_ascii_digit() {
                self.number(start);
            } else if c.is_alphabetic() || c == '_' {
                let word = self.take_while(|c| c.is_alphanumeric() || c == '_');
                self.push(start, Tok::Ident(word));
            } else {
                self.symbol(start, c);
            }
        }
        self.push(self.pos, Tok::Eof);
    }

    fn rest(&self) -> &str {
        &self.text[self.pos..]
    }

    fn take_while(&mut self, keep: impl Fn(char) -> bool) -> String {
        let len = self.rest().find(|c| !keep(c)).unwrap_or(self.rest().len());
        let word = self.rest()[..len].to_string();
        self.pos += len;
        word
    }

    fn span(&self, start: usize) -> Span {
        Span { file: self.file, start: start as u32, end: self.pos as u32 }
    }

    fn push(&mut self, start: usize, tok: Tok) {
        self.tokens.push(Token { tok, span: self.span(start), line: self.line });
    }

    fn string(&mut self, start: usize) {
        self.pos += 1;
        let content = self.take_while(|c| c != '"' && c != '\n');
        if self.rest().starts_with('"') {
            self.pos += 1;
        } else {
            self.diags.push(Diagnostic::error(self.span(start), "Hier fehlt das schließende Anführungszeichen."));
        }
        self.push(start, Tok::Str(content));
    }

    fn number(&mut self, start: usize) {
        let word = self.take_while(|c| c.is_alphanumeric() || c == '_').replace('_', "");
        let (digits, radix, bits) = match word.get(..2) {
            Some("0b" | "0B") => (&word[2..], 2, 1),
            Some("0x" | "0X") => (&word[2..], 16, 4),
            _ => (&word[..], 10, 0),
        };
        let value = u64::from_str_radix(digits, radix).unwrap_or_else(|_| {
            let hint = match radix {
                2 => "Nach 0b dürfen nur 0 und 1 stehen, höchstens 64 Stellen.",
                16 => "Nach 0x dürfen nur 0 bis 9 und a bis f stehen, höchstens 16 Stellen.",
                _ => "Namen dürfen nicht mit einer Ziffer beginnen.",
            };
            self.diags
                .push(Diagnostic::error(self.span(start), format!("„{word}“ ist keine gültige Zahl.")).hint(hint));
            0
        });
        let width = (bits > 0).then_some(digits.len() as u32 * bits);
        self.push(start, Tok::Num { value, width });
    }

    fn symbol(&mut self, start: usize, c: char) {
        let foreign = FOREIGN.iter().find(|(s, _)| self.rest().starts_with(s) && !self.rest().starts_with("!="));
        if let Some((symbol, hint)) = foreign {
            self.pos += symbol.len();
            self.diags.push(Diagnostic::error(self.span(start), format!("„{symbol}“ gibt es hier nicht.")).hint(*hint));
        } else if let Some(symbol) = SYMBOLS.iter().find(|s| self.rest().starts_with(**s)) {
            self.pos += symbol.len();
            self.push(start, Tok::Sym(symbol));
        } else {
            self.pos += c.len_utf8();
            self.diags.push(Diagnostic::error(self.span(start), format!("Das Zeichen „{c}“ kenne ich nicht.")));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(text: &str) -> Vec<Tok> {
        lex(0, text).0.into_iter().map(|t| t.tok).collect()
    }

    #[test]
    fn zerlegt_zuweisungen_und_zahlen() {
        assert_eq!(
            toks("a <- 0x0F // Rest"),
            vec![Tok::Ident("a".into()), Tok::Sym("<-"), Tok::Num { value: 15, width: Some(8) }, Tok::Eof]
        );
    }

    #[test]
    fn erklaert_fremde_zeichen() {
        let (_, diags) = lex(0, "a && b");
        assert!(diags[0].hint.as_deref().is_some_and(|h| h.contains("UND")));
        assert!(lex(0, "a != b").1.is_empty());
    }
}
