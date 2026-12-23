//! Liest eine `.chip`-Datei. Nach einem Fehler geht es in der nächsten Zeile weiter.

use crate::ast::*;
use crate::diag::{Diagnostic, Span};
use crate::lexer::{Tok, Token, lex};

const KEYWORDS: [&str; 16] = [
    "import", "main", "chip", "test", "in", "out", "wire", "reg", "mem", "from", "for", "if", "else", "when", "match",
    "x",
];

struct Abort;
type Parsed<T> = Result<T, Abort>;

pub fn parse(file: u32, text: &str) -> (SourceFile, Vec<Diagnostic>) {
    let (tokens, diags) = lex(file, text);
    let mut parser = Parser { tokens, pos: 0, diags };
    let result = parser.file();
    (result, parser.diags)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    diags: Vec<Diagnostic>,
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.tokens[self.pos].tok
    }

    fn peek_at(&self, offset: usize) -> &Tok {
        &self.tokens[(self.pos + offset).min(self.tokens.len() - 1)].tok
    }

    fn span(&self) -> Span {
        self.tokens[self.pos].span
    }

    fn previous(&self) -> &Token {
        &self.tokens[self.pos.saturating_sub(1)]
    }

    fn line(&self) -> u32 {
        self.tokens[self.pos].line
    }

    fn advance(&mut self) {
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
    }

    fn is_sym(&self, symbol: &str) -> bool {
        matches!(self.peek(), Tok::Sym(s) if *s == symbol)
    }

    fn is_word(&self, word: &str) -> bool {
        matches!(self.peek(), Tok::Ident(w) if w == word)
    }

    fn eat(&mut self, symbol: &str) -> bool {
        let found = self.is_sym(symbol);
        if found {
            self.advance();
        }
        found
    }

    fn eat_word(&mut self, word: &str) -> bool {
        let found = self.is_word(word);
        if found {
            self.advance();
        }
        found
    }

    fn fail<T>(&mut self, diag: Diagnostic) -> Parsed<T> {
        self.diags.push(diag);
        Err(Abort)
    }

    fn shown(&self) -> String {
        match self.peek() {
            Tok::Ident(w) => format!("„{w}“"),
            Tok::Num { value, .. } => format!("„{value}“"),
            Tok::Str(s) => format!("„\"{s}\"“"),
            Tok::Sym(s) => format!("„{s}“"),
            Tok::Eof => "das Ende der Datei".into(),
        }
    }

    fn expect(&mut self, symbol: &str, context: &str) -> Parsed<Span> {
        let span = self.span();
        if self.eat(symbol) {
            return Ok(span);
        }
        let message = format!("{context} erwarte ich „{symbol}“, hier steht aber {}.", self.shown());
        self.fail(Diagnostic::error(span, message))
    }

    fn ident(&mut self, what: &str) -> Parsed<Ident> {
        let span = self.span();
        match self.peek().clone() {
            Tok::Ident(name) if !KEYWORDS.contains(&name.as_str()) || name == "x" => {
                self.advance();
                Ok(Ident { name, span })
            }
            Tok::Ident(name) => self.fail(
                Diagnostic::error(span, format!("„{name}“ ist ein festes Wort der Sprache und kann kein Name sein."))
                    .hint("Nimm einen anderen Namen."),
            ),
            _ => {
                let message = format!("Hier fehlt {what}, es steht aber {} da.", self.shown());
                self.fail(Diagnostic::error(span, message))
            }
        }
    }

    // ---------------------------------------------------------------- Datei

    fn file(&mut self) -> SourceFile {
        let mut file = SourceFile::default();
        while *self.peek() != Tok::Eof {
            let start = self.pos;
            if self.top_level(&mut file).is_err() {
                self.skip_to_top_level(start);
            }
        }
        file
    }

    fn top_level(&mut self, file: &mut SourceFile) -> Parsed<()> {
        let start = self.span();
        if self.eat_word("import") {
            return self.import(start, file);
        }
        if self.eat_word("test") {
            let test = self.test(start)?;
            file.tests.push(test);
            return Ok(());
        }
        let is_main = self.eat_word("main");
        if self.eat_word("chip") {
            let chip = self.chip(start, is_main)?;
            file.chips.push(chip);
            return Ok(());
        }
        let message = format!("Mit {} kann ich hier nichts anfangen.", self.shown());
        self.fail(
            Diagnostic::error(self.span(), message).hint(
                "Eine Datei besteht aus import, chip und test. Alles andere gehört zwischen die { } eines Chips.",
            ),
        )
    }

    fn skip_to_top_level(&mut self, start: usize) {
        if self.pos == start {
            self.advance();
        }
        while !matches!(self.peek(), Tok::Eof) && !["import", "chip", "main", "test"].iter().any(|w| self.is_word(w)) {
            self.advance();
        }
    }

    fn import(&mut self, start: Span, file: &mut SourceFile) -> Parsed<()> {
        let span = self.span();
        let Tok::Str(path) = self.peek().clone() else {
            return self.fail(
                Diagnostic::error(span, "Nach import fehlt der Name der Datei.")
                    .hint("Schreibe zum Beispiel: import \"halbaddierer\""),
            );
        };
        self.advance();
        file.imports.push(Import { path, span: start.to(span) });
        Ok(())
    }

    fn chip(&mut self, start: Span, is_main: bool) -> Parsed<Chip> {
        let name = self.ident("der Name des Chips")?;
        if !name.name.starts_with(char::is_uppercase) {
            let mut letters = name.name.chars();
            let upper: String = letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default();
            self.diags.push(
                Diagnostic::error(name.span, "Namen von Chips beginnen mit einem Großbuchstaben.")
                    .hint(format!("Schreibe zum Beispiel „{upper}“. So erkennt man Chips sofort.")),
            );
        }
        let mut params = Vec::new();
        if self.eat("<") {
            while !self.is_sym(">") {
                let name = self.ident("der Name einer Einstellung")?;
                let default = if self.eat("=") { Some(self.sum()?) } else { None };
                params.push(Param { name, default });
                if !self.eat(",") {
                    break;
                }
            }
            self.expect(">", "Am Ende der Einstellungen")?;
        }
        self.expect("{", "Nach dem Namen des Chips")?;
        let items = self.items(&name)?;
        let span = start.to(self.previous().span);
        Ok(Chip { name, is_main, params, items, span })
    }

    /// Liest bis zur schließenden Klammer. `owner` ist für die Meldung, falls sie fehlt.
    fn items(&mut self, owner: &Ident) -> Parsed<Vec<Item>> {
        let mut items = Vec::new();
        loop {
            while self.eat(";") {}
            if self.eat("}") {
                return Ok(items);
            }
            if matches!(self.peek(), Tok::Eof) || self.is_word("chip") || self.is_word("test") {
                return self.fail(
                    Diagnostic::error(owner.span, format!("Bei „{}“ fehlt die schließende Klammer }}.", owner.name))
                        .hint("Zu jeder { gehört eine }."),
                );
            }
            let (line, start) = (self.line(), self.pos);
            match self.item(owner) {
                Ok(item) => items.push(item),
                Err(Abort) => self.skip_line(line, start),
            }
        }
    }

    fn skip_line(&mut self, line: u32, start: usize) {
        if self.pos == start {
            self.advance();
        }
        while self.line() == line && !matches!(self.peek(), Tok::Eof | Tok::Sym("}")) {
            self.advance();
        }
    }

    // ---------------------------------------------------------------- Zeilen im Chip

    fn item(&mut self, owner: &Ident) -> Parsed<Item> {
        let Tok::Ident(word) = self.peek().clone() else {
            let message =
                format!("Eine Zeile beginnt mit einem Namen oder einem festen Wort, nicht mit {}.", self.shown());
            return self.fail(Diagnostic::error(self.span(), message));
        };
        match word.as_str() {
            "in" => self.after_word(|p| Ok(Item::In(p.decls(false)?))),
            "out" => self.after_word(|p| Ok(Item::Out(p.decls(false)?))),
            "wire" => self.after_word(|p| Ok(Item::Wire(p.decls(false)?))),
            "reg" => self.after_word(|p| Ok(Item::Reg(p.decls(true)?))),
            "mem" => self.after_word(Self::mem),
            "for" => self.after_word(|p| p.for_loop(owner)),
            "if" => self.after_word(|p| p.if_block(owner)),
            _ => self.assignment(),
        }
    }

    fn after_word(&mut self, parse: impl FnOnce(&mut Self) -> Parsed<Item>) -> Parsed<Item> {
        self.advance();
        parse(self)
    }

    fn decls(&mut self, with_init: bool) -> Parsed<Vec<Decl>> {
        let mut decls = Vec::new();
        loop {
            let name = self.ident("ein Name")?;
            let width = if self.eat("[") {
                let width = self.expr()?;
                self.expect("]", "Nach der Breite")?;
                Some(width)
            } else {
                None
            };
            let init = if with_init && self.eat("=") { Some(self.sum()?) } else { None };
            decls.push(Decl { name, width, init });
            if !self.eat(",") {
                return Ok(decls);
            }
        }
    }

    fn mem(&mut self) -> Parsed<Item> {
        let name = self.ident("der Name des Speichers")?;
        let example = "Schreibe zum Beispiel: mem ram[256][8] für 256 Zellen mit je 8 Bit.";
        let size = |p: &mut Self, what: &str| -> Parsed<Expr> {
            if !p.is_sym("[") {
                return p.fail(Diagnostic::error(p.span(), format!("Beim Speicher fehlt {what}.")).hint(example));
            }
            p.advance();
            let value = p.expr()?;
            p.expect("]", "Danach")?;
            Ok(value)
        };
        let depth = size(self, "die Anzahl der Zellen")?;
        let width = size(self, "die Breite einer Zelle")?;
        let mut from = None;
        if self.eat_word("from") {
            let span = self.span();
            let Tok::Str(path) = self.peek().clone() else {
                return self.fail(Diagnostic::error(span, "Nach from fehlt der Name der Datei in Anführungszeichen."));
            };
            self.advance();
            from = Some((path, span));
        }
        Ok(Item::Mem { name, depth, width, from })
    }

    fn for_loop(&mut self, owner: &Ident) -> Parsed<Item> {
        let var = self.ident("der Name des Zählers")?;
        if !self.eat_word("in") {
            return self.fail(
                Diagnostic::error(self.span(), "Nach dem Zähler fehlt „in“.")
                    .hint("Schreibe zum Beispiel: for i in 0..7 { … }"),
            );
        }
        let from = self.sum()?;
        self.expect("..", "Zwischen Anfang und Ende")?;
        let to = self.sum()?;
        self.expect("{", "Nach dem Bereich")?;
        let body = self.items(owner)?;
        Ok(Item::For { var, from, to, body })
    }

    fn if_block(&mut self, owner: &Ident) -> Parsed<Item> {
        let cond = self.expr()?;
        self.expect("{", "Nach der Bedingung")?;
        let then = self.items(owner)?;
        let otherwise = if self.eat_word("else") {
            self.expect("{", "Nach else")?;
            self.items(owner)?
        } else {
            Vec::new()
        };
        Ok(Item::If { cond, then, otherwise })
    }

    fn assignment(&mut self) -> Parsed<Item> {
        if self.at_call() {
            return Ok(Item::Device(self.postfix()?));
        }
        let name = self.ident("ein Name")?;
        let mut span = name.span;
        let mut index = None;
        if self.eat("[") {
            let first = self.expr()?;
            index = Some(if self.eat("..") { Index::Range(first, self.expr()?) } else { Index::At(first) });
            span = span.to(self.expect("]", "Danach")?);
        }
        let target = Target { name, index, span };
        if self.eat("=") {
            let value = self.expr()?;
            return Ok(Item::Assign { target, value });
        }
        if self.eat("<-") {
            let value = self.expr()?;
            let when = if self.eat_word("when") { Some(self.expr()?) } else { None };
            return Ok(Item::Next { target, value, when });
        }
        let message = format!("Nach „{}“ fehlt = oder <-.", target.name.name);
        self.fail(
            Diagnostic::error(self.span(), message)
                .hint("= verbindet sofort, <- merkt sich den Wert für den nächsten Takt (nur für reg und mem)."),
        )
    }

    /// Steht hier `Name(` oder `Name<…>(`?
    fn at_call(&self) -> bool {
        let Tok::Ident(_) = self.peek() else { return false };
        match self.peek_at(1) {
            Tok::Sym("(") => true,
            Tok::Sym("<") => {
                let mut offset = 2;
                loop {
                    match self.peek_at(offset) {
                        Tok::Ident(_) | Tok::Num { .. } | Tok::Sym("+" | "-" | "*" | "," | "(" | ")") => offset += 1,
                        Tok::Sym(">") => return offset > 2 && matches!(self.peek_at(offset + 1), Tok::Sym("(")),
                        _ => return false,
                    }
                }
            }
            _ => false,
        }
    }

    // ---------------------------------------------------------------- Ausdrücke

    fn expr(&mut self) -> Parsed<Expr> {
        let cond = self.binary(0)?;
        if !self.eat("?") {
            return Ok(cond);
        }
        let yes = self.expr()?;
        self.expect(":", "Zwischen den beiden Möglichkeiten")?;
        let no = self.expr()?;
        let span = cond.span.to(no.span);
        Ok(Expr { kind: ExprKind::Choose(Box::new(cond), Box::new(yes), Box::new(no)), span })
    }

    /// Rechnung ohne Vergleiche, für Stellen, an denen < und > etwas anderes bedeuten.
    fn sum(&mut self) -> Parsed<Expr> {
        self.binary(6)
    }

    fn operator(&self, level: usize) -> Option<BinOp> {
        let Tok::Sym(symbol) = self.peek() else { return None };
        let op = match *symbol {
            "|" => (0, BinOp::Or),
            "^" => (1, BinOp::Xor),
            "&" => (2, BinOp::And),
            "==" => (3, BinOp::Eq),
            "!=" => (3, BinOp::Ne),
            "<" => (3, BinOp::Lt),
            "<=" => (3, BinOp::Le),
            ">" => (3, BinOp::Gt),
            ">=" => (3, BinOp::Ge),
            "++" => (4, BinOp::Concat),
            "<<" => (5, BinOp::Shl),
            ">>" => (5, BinOp::Shr),
            "+" => (6, BinOp::Add),
            "-" => (6, BinOp::Sub),
            "*" => (7, BinOp::Mul),
            _ => return None,
        };
        (op.0 == level).then_some(op.1)
    }

    fn binary(&mut self, level: usize) -> Parsed<Expr> {
        if level > 7 {
            return self.unary();
        }
        let mut left = self.binary(level + 1)?;
        while let Some(op) = self.operator(level) {
            let (op_line, op_span) = (self.line(), self.span());
            self.advance();
            let next_line_starts = self.line() > op_line
                && matches!(self.peek(), Tok::Ident(_))
                && matches!(self.peek_at(1), Tok::Sym("=" | "<-"));
            if next_line_starts || matches!(self.peek(), Tok::Sym("}") | Tok::Eof) {
                return self.fail(Diagnostic::error(op_span, format!("Nach „{}“ fehlt etwas.", op.symbol())));
            }
            let right = self.binary(level + 1)?;
            let span = left.span.to(right.span);
            left = Expr { kind: ExprKind::Binary(op, Box::new(left), Box::new(right)), span };
        }
        Ok(left)
    }

    fn unary(&mut self) -> Parsed<Expr> {
        let start = self.span();
        if self.eat("~") {
            let inner = self.unary()?;
            let span = start.to(inner.span);
            return Ok(Expr { kind: ExprKind::Not(Box::new(inner)), span });
        }
        if self.eat("-") {
            let inner = self.unary()?;
            let span = start.to(inner.span);
            return Ok(Expr { kind: ExprKind::Neg(Box::new(inner)), span });
        }
        self.postfix()
    }

    fn postfix(&mut self) -> Parsed<Expr> {
        let mut expr = self.primary()?;
        loop {
            if self.eat(".") {
                let field = self.ident("der Name eines Ausgangs")?;
                let span = expr.span.to(field.span);
                expr = Expr { kind: ExprKind::Field(Box::new(expr), field), span };
            } else if self.is_sym("[") && self.line() == self.previous().line {
                self.advance();
                let first = self.expr()?;
                let kind = if self.eat("..") {
                    ExprKind::Range(Box::new(expr.clone()), Box::new(first), Box::new(self.expr()?))
                } else {
                    ExprKind::At(Box::new(expr.clone()), Box::new(first))
                };
                let end = self.expect("]", "Danach")?;
                expr = Expr { span: expr.span.to(end), kind };
            } else {
                return Ok(expr);
            }
        }
    }

    fn primary(&mut self) -> Parsed<Expr> {
        let span = self.span();
        match self.peek().clone() {
            Tok::Num { value, width } => {
                self.advance();
                Ok(Expr { kind: ExprKind::Num { value, width }, span })
            }
            Tok::Str(text) => {
                self.advance();
                Ok(Expr { kind: ExprKind::Text(text), span })
            }
            Tok::Sym("(") => {
                self.advance();
                let inner = self.expr()?;
                let end = self.expect(")", "Am Ende der Klammer")?;
                Ok(Expr { kind: inner.kind, span: span.to(end) })
            }
            Tok::Ident(word) if word == "match" => {
                self.advance();
                self.match_expr(span)
            }
            Tok::Ident(_) if self.at_call() => self.call(),
            Tok::Ident(_) => {
                let name = self.ident("ein Name")?;
                Ok(Expr { kind: ExprKind::Name(name.name), span })
            }
            _ => {
                let message = format!("Hier fehlt ein Wert, es steht aber {} da.", self.shown());
                self.fail(Diagnostic::error(span, message))
            }
        }
    }

    fn call(&mut self) -> Parsed<Expr> {
        let name = self.ident("ein Name")?;
        let mut params = Vec::new();
        if self.eat("<") {
            loop {
                params.push(self.sum()?);
                if !self.eat(",") {
                    break;
                }
            }
            self.expect(">", "Am Ende der Einstellungen")?;
        }
        self.expect("(", "Nach dem Namen")?;
        let mut args = Vec::new();
        while !self.is_sym(")") {
            let named = matches!(self.peek(), Tok::Ident(_)) && matches!(self.peek_at(1), Tok::Sym(":"));
            let arg_name = if named {
                let ident = self.ident("der Name eines Eingangs")?;
                self.advance();
                Some(ident)
            } else {
                None
            };
            args.push(Arg { name: arg_name, value: self.expr()? });
            if !self.eat(",") {
                break;
            }
        }
        let end = self.expect(")", "Am Ende der Eingänge")?;
        let span = name.span.to(end);
        Ok(Expr { kind: ExprKind::Call { name, params, args }, span })
    }

    fn match_expr(&mut self, start: Span) -> Parsed<Expr> {
        let value = self.expr()?;
        self.expect("{", "Nach dem Wert von match")?;
        let mut arms = Vec::new();
        while !self.is_sym("}") {
            let mut patterns = Vec::new();
            if !self.eat_word("else") {
                patterns.push(self.binary(1)?);
                while self.eat("|") {
                    patterns.push(self.binary(1)?);
                }
            }
            self.expect("=>", "Nach dem Fall")?;
            arms.push(Arm { patterns, value: self.expr()? });
            self.eat(",");
        }
        let end = self.expect("}", "Am Ende von match")?;
        Ok(Expr { kind: ExprKind::Match(Box::new(value), arms), span: start.to(end) })
    }

    // ---------------------------------------------------------------- Wahrheitstabellen

    fn test(&mut self, start: Span) -> Parsed<Test> {
        let chip = self.ident("der Name des Chips, der geprüft wird")?;
        let mut params = Vec::new();
        if self.eat("<") {
            loop {
                params.push(self.sum()?);
                if !self.eat(",") {
                    break;
                }
            }
            self.expect(">", "Am Ende der Einstellungen")?;
        }
        self.expect("{", "Nach dem Namen des Chips")?;
        let mut inputs = Vec::new();
        while !self.is_sym("|") {
            inputs.push(self.ident("der Name eines Eingangs oder der Strich |")?);
        }
        self.advance();
        let header_line = self.previous().line;
        let mut outputs = Vec::new();
        while matches!(self.peek(), Tok::Ident(_)) && self.line() == header_line {
            outputs.push(self.ident("der Name eines Ausgangs")?);
        }
        let mut rows = Vec::new();
        while !self.is_sym("}") {
            rows.push(self.row(&inputs, &outputs)?);
        }
        let end = self.expect("}", "Am Ende der Tabelle")?;
        Ok(Test { chip, params, inputs, outputs, rows, span: start.to(end) })
    }

    fn row(&mut self, inputs: &[Ident], outputs: &[Ident]) -> Parsed<Row> {
        let (start, line) = (self.span(), self.line());
        let mut left = Vec::new();
        while !self.is_sym("|") && self.line() == line {
            left.push(self.cell()?.unwrap_or(0));
        }
        let bar = self.expect("|", "Zwischen Eingängen und Ausgängen")?;
        let mut right = Vec::new();
        while self.line() == line && !self.is_sym("}") {
            right.push(self.cell()?);
        }
        let span = start.to(self.previous().span).to(bar);
        for (found, wanted, what) in [(left.len(), inputs.len(), "Eingänge"), (right.len(), outputs.len(), "Ausgänge")]
        {
            if found != wanted {
                let message = format!("Diese Zeile hat {found} Werte für die {what}, oben stehen aber {wanted} Namen.");
                self.diags.push(Diagnostic::error(span, message));
                return Err(Abort);
            }
        }
        Ok(Row { inputs: left, outputs: right, span })
    }

    fn cell(&mut self) -> Parsed<Option<u64>> {
        let value = match self.peek() {
            Tok::Num { value, .. } => Some(*value),
            Tok::Ident(word) if word == "x" => None,
            Tok::Sym("-") => None,
            _ => {
                let message = format!("In der Tabelle stehen nur Zahlen oder x für „egal“, nicht {}.", self.shown());
                return self.fail(Diagnostic::error(self.span(), message));
            }
        };
        self.advance();
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liest_chip_mit_test() {
        let text = "chip HalfAdder {\n in a, b\n out sum, carry\n sum = a ^ b\n carry = a & b\n}\n\
                    test HalfAdder {\n a b | sum carry\n 1 1 | 0 1\n 0 1 | 1 x\n}";
        let (file, diags) = parse(0, text);
        assert!(diags.is_empty(), "{diags:?}");
        assert_eq!(file.chips[0].items.len(), 4);
        assert_eq!(file.tests[0].rows[1].outputs, vec![Some(1), None]);
    }

    #[test]
    fn unterscheidet_einstellung_und_vergleich() {
        let (file, diags) = parse(0, "chip A { in a[4], b[4] out y, z\n y = a < b\n z = Foo<4>(a, b) }");
        assert!(diags.is_empty(), "{diags:?}");
        let Item::Assign { value, .. } = &file.chips[0].items[3] else { panic!("Zuweisung erwartet") };
        assert!(matches!(value.kind, ExprKind::Call { .. }));
    }

    #[test]
    fn meldet_fehlendes_stueck_an_der_richtigen_stelle() {
        let (file, diags) = parse(0, "chip A {\n in a, b\n out y, z\n y = a ^\n z = a & b\n}");
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.contains("Nach „^“ fehlt etwas"));
        assert_eq!(file.chips[0].items.len(), 3, "die nächste Zeile wird trotzdem gelesen");
    }

    #[test]
    fn meldet_fehlende_klammer() {
        let (_, diags) = parse(0, "chip A {\n in a\n out y\n y = a\n");
        assert!(diags[0].message.contains("schließende Klammer"));
    }
}
