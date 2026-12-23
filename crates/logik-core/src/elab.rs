//! Setzt Chips ineinander ein, prüft Breiten und Belegung und baut die Schaltung.

use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::design::{Design, Device, Inst, InstId, Mem, Piece, Port, Reg, Sig, SigId, SigKind, Write};
use crate::diag::{Diagnostic, Span, closest};
use crate::netlist::{Id, MAX_WIDTH, NONE, Node, Op, mask};
use crate::project::{ChipRef, Project};

const MAX_NODES: usize = 3_000_000;
const MAX_DEPTH: usize = 60;
const MAX_LOOP: i128 = 65_536;
/// Größter Speicher in Bits (64 MB).
const MAX_MEM_BITS: u64 = 1 << 29;

const DEVICES: [&str; 9] =
    ["Screen", "TextScreen", "Keyboard", "Mouse", "Clock", "Button", "Switch", "Lamp", "Display"];
const FUNCTIONS: [&str; 17] = [
    "and",
    "or",
    "xor",
    "nand",
    "nor",
    "xnor",
    "not",
    "all",
    "any",
    "parity",
    "extend",
    "signExtend",
    "repeat",
    "shiftSigned",
    "lessSigned",
    "log2",
    "concat",
];

/// Der Fehler ist schon gemeldet, diese Zeile wird nicht weiter ausgewertet.
#[derive(Clone, Copy, Debug)]
struct Abort;
type Done<T> = Result<T, Abort>;

type ScopeId = usize;

#[derive(Clone, Copy)]
enum Entry {
    Sig(SigId),
    Inst(InstId),
    Mem(u32),
    Lazy(usize),
}

#[derive(Default)]
struct Scope {
    parent: Option<ScopeId>,
    vars: HashMap<String, i128>,
    names: HashMap<String, Entry>,
    /// Zum Beispiel `[3]` für den vierten Durchlauf einer Wiederholung.
    suffix: String,
}

#[derive(Clone, Copy)]
enum LazyState {
    New,
    Busy,
    Done(SigId),
    Failed,
}

/// Leitung ohne Anmeldung: Die Breite ergibt sich erst aus ihrem Wert.
struct Lazy<'a> {
    name: String,
    value: &'a Expr,
    span: Span,
    scope: ScopeId,
    state: LazyState,
}

struct Work<'a> {
    item: &'a Item,
    scope: ScopeId,
}

pub struct Elaborated {
    pub design: Design,
    pub diags: Vec<Diagnostic>,
}

impl Elaborated {
    pub fn has_errors(&self) -> bool {
        self.diags.iter().any(Diagnostic::is_error)
    }
}

/// Baut einen Chip mit allem, was darin steckt.
pub fn elaborate(project: &Project, chip: ChipRef, params: &[i64]) -> Elaborated {
    let mut elab = Elab {
        project,
        design: Design::default(),
        diags: Vec::new(),
        seen: HashSet::new(),
        scopes: Vec::new(),
        lazies: Vec::new(),
        inst: 0,
        depth: 0,
    };
    let span = project.chip(chip).name.span;
    let params: Vec<i128> = params.iter().map(|p| i128::from(*p)).collect();
    if let Ok(top) = elab.instantiate(chip, &params, String::new(), span, None) {
        elab.connect_outside(top);
    }
    Elaborated { design: elab.design, diags: elab.diags }
}

/// Werte für die Einstellungen eines Chips, wenn er für sich allein geöffnet wird.
pub fn default_params(project: &Project, chip: ChipRef) -> Vec<i64> {
    let chip = project.chip(chip);
    let mut known: HashMap<String, i128> = HashMap::new();
    let mut values = Vec::new();
    for param in &chip.params {
        let value = param.default.as_ref().and_then(|e| constant(e, &|name| known.get(name).copied())).unwrap_or(4);
        known.insert(param.name.name.clone(), value);
        values.push(value as i64);
    }
    values
}

struct Elab<'a> {
    project: &'a Project,
    design: Design,
    diags: Vec<Diagnostic>,
    seen: HashSet<(Span, String)>,
    scopes: Vec<Scope>,
    lazies: Vec<Lazy<'a>>,
    inst: InstId,
    depth: usize,
}

impl<'a> Elab<'a> {
    // ---------------------------------------------------------------- Meldungen

    /// Derselbe Chip kann oft vorkommen, gemeldet wird jeder Fehler nur einmal.
    fn report(&mut self, diag: Diagnostic) {
        if self.seen.insert((diag.span, diag.message.clone())) {
            self.diags.push(diag);
        }
    }

    fn fail<T>(&mut self, diag: Diagnostic) -> Done<T> {
        self.report(diag);
        Err(Abort)
    }

    fn error<T>(&mut self, span: Span, message: impl Into<String>) -> Done<T> {
        self.fail(Diagnostic::error(span, message))
    }

    // ---------------------------------------------------------------- Bausteine

    fn node(&mut self, op: Op, args: &[Id], width: u32, span: Span) -> Done<Id> {
        if self.design.nodes.len() >= MAX_NODES {
            return self.fail(
                Diagnostic::error(span, "Die Schaltung ist zu groß.")
                    .hint("Mehr als 3 Millionen Bauteile kann Logik-Lab nicht bauen. Prüfe deine Wiederholungen."),
            );
        }
        let mut all = [NONE; 3];
        all[..args.len()].copy_from_slice(args);
        self.design.nodes.push(Node { op, args: all, width });
        self.design.origins.push((self.inst, span));
        Ok(self.design.nodes.len() as Id - 1)
    }

    fn width(&self, id: Id) -> u32 {
        self.design.nodes[id as usize].width
    }

    fn constant_node(&mut self, value: i128, width: u32, span: Span) -> Done<Id> {
        let fits = value >= -(1i128 << (width - 1)) && value < (1i128 << width);
        if !fits {
            let needed = 128 - value.unsigned_abs().leading_zeros();
            return self.fail(
                Diagnostic::error(span, format!("Die Zahl {value} passt nicht in {}.", bits(width)))
                    .hint(format!("Dafür braucht man mindestens {}.", bits(needed.max(1)))),
            );
        }
        self.node(Op::Const(value as u64 & mask(width)), &[], width, span)
    }

    fn new_sig(&mut self, name: String, width: u32, kind: SigKind, span: Span) -> SigId {
        let id = self.design.sigs.len() as SigId;
        self.design.sigs.push(Sig { name, width, inst: self.inst, span, kind, pieces: Vec::new(), used: false });
        self.design.insts[self.inst as usize].sigs.push(id);
        id
    }

    fn drive(&mut self, sig: SigId, low: u32, id: Id, span: Span) -> Done<()> {
        let width = self.width(id);
        if self.overlaps(sig, low, width) {
            let message = format!("„{}“ wird hier ein zweites Mal belegt.", self.design.sigs[sig as usize].name);
            return self
                .fail(Diagnostic::error(span, message).hint("Jede Leitung bekommt ihren Wert an genau einer Stelle."));
        }
        self.design.sigs[sig as usize].pieces.push(Piece { low, width, id });
        Ok(())
    }

    fn read_sig(&mut self, sig: SigId, span: Span) -> Done<Id> {
        self.design.sigs[sig as usize].used = true;
        match self.design.sigs[sig as usize].kind {
            SigKind::Reg(reg) => Ok(self.design.regs[reg as usize].q),
            _ => self.node(Op::Sig(sig), &[], self.design.sigs[sig as usize].width, span),
        }
    }

    // ---------------------------------------------------------------- Namen

    fn lookup(&self, scope: ScopeId, name: &str) -> Option<Entry> {
        let mut current = Some(scope);
        while let Some(id) = current {
            if let Some(entry) = self.scopes[id].names.get(name) {
                return Some(*entry);
            }
            current = self.scopes[id].parent;
        }
        None
    }

    fn var(&self, scope: ScopeId, name: &str) -> Option<i128> {
        let mut current = Some(scope);
        while let Some(id) = current {
            if let Some(value) = self.scopes[id].vars.get(name) {
                return Some(*value);
            }
            current = self.scopes[id].parent;
        }
        None
    }

    fn constant(&self, expr: &Expr, scope: ScopeId) -> Option<i128> {
        constant(expr, &|name| self.var(scope, name))
    }

    fn need_constant(&mut self, expr: &Expr, scope: ScopeId, what: &str) -> Done<i128> {
        match self.constant(expr, scope) {
            Some(value) => Ok(value),
            None => self.fail(Diagnostic::error(expr.span, format!("{what} muss eine feste Zahl sein.")).hint(
                "Hier geht nur, was schon beim Bauen feststeht: Zahlen, Einstellungen wie N und Zähler von for.",
            )),
        }
    }

    fn need_range(&mut self, expr: &Expr, scope: ScopeId, what: &str, min: i128, max: i128) -> Done<u32> {
        let value = self.need_constant(expr, scope, what)?;
        if value < min || value > max {
            return self.error(expr.span, format!("{what} ist {value}, erlaubt ist {min} bis {max}."));
        }
        Ok(value as u32)
    }

    fn label(&self, scope: ScopeId, name: &str) -> String {
        let mut suffix = String::new();
        let mut current = Some(scope);
        while let Some(id) = current {
            suffix.insert_str(0, &self.scopes[id].suffix);
            current = self.scopes[id].parent;
        }
        format!("{name}{suffix}")
    }

    fn declare(&mut self, scope: ScopeId, name: &Ident, entry: Entry) {
        if self.lookup(scope, &name.name).is_some() || self.var(scope, &name.name).is_some() {
            self.report(Diagnostic::error(
                name.span,
                format!("Den Namen „{}“ gibt es in diesem Chip schon.", name.name),
            ));
            return;
        }
        if FUNCTIONS.contains(&name.name.as_str()) {
            self.report(Diagnostic::error(
                name.span,
                format!("„{}“ ist schon der Name eines eingebauten Gatters.", name.name),
            ));
        }
        self.scopes[scope].names.insert(name.name.clone(), entry);
    }

    fn unknown_name<T>(&mut self, scope: ScopeId, name: &str, span: Span) -> Done<T> {
        let mut names: Vec<String> = Vec::new();
        let mut current = Some(scope);
        while let Some(id) = current {
            names.extend(self.scopes[id].names.keys().chain(self.scopes[id].vars.keys()).cloned());
            current = self.scopes[id].parent;
        }
        names.sort();
        let diag = Diagnostic::error(span, format!("„{name}“ gibt es in diesem Chip nicht."));
        let diag = match closest(name, names.iter().map(String::as_str)) {
            Some(other) => diag.hint(format!("Meintest du „{other}“?")),
            None => diag.hint("Melde den Namen oben mit in, wire oder reg an oder belege ihn mit =."),
        };
        self.fail(diag)
    }

    // ---------------------------------------------------------------- Chips einsetzen

    fn instantiate(
        &mut self,
        chip_ref: ChipRef,
        params: &[i128],
        name: String,
        span: Span,
        parent: Option<InstId>,
    ) -> Done<InstId> {
        let chip = self.project.chip(chip_ref);
        if self.depth >= MAX_DEPTH {
            return self.fail(
                Diagnostic::error(span, format!("Der Chip „{}“ enthält sich selbst.", chip.name.name))
                    .hint("Ein Chip kann nicht aus sich selbst gebaut werden, sonst wäre er unendlich groß."),
            );
        }
        let vars = self.chip_params(chip, params, span)?;
        let id = self.design.insts.len() as InstId;
        self.design.insts.push(Inst {
            parent,
            name,
            chip: chip.name.name.clone(),
            params: vars.iter().map(|(n, v)| (n.clone(), *v as i64)).collect(),
            file: chip_ref.file,
            span,
            definition: chip.name.span,
            inputs: Vec::new(),
            outputs: Vec::new(),
            children: Vec::new(),
            sigs: Vec::new(),
            regs: Vec::new(),
        });
        if let Some(parent) = parent {
            self.design.insts[parent as usize].children.push(id);
        }
        let before = (self.inst, self.diags.len());
        self.inst = id;
        self.depth += 1;
        self.scopes.push(Scope { vars: vars.into_iter().collect(), ..Scope::default() });
        let scope = self.scopes.len() - 1;
        self.body(chip, scope);
        self.depth -= 1;
        self.inst = before.0;
        if !self.diags[before.1..].iter().any(Diagnostic::is_error) {
            self.check_driven(id, chip);
        }
        Ok(id)
    }

    fn chip_params(&mut self, chip: &'a Chip, given: &[i128], span: Span) -> Done<Vec<(String, i128)>> {
        let name = &chip.name.name;
        if given.len() > chip.params.len() {
            let message = format!("„{name}“ hat nur {} Einstellungen, hier stehen {}.", chip.params.len(), given.len());
            return self.error(span, message);
        }
        let mut vars: Vec<(String, i128)> = Vec::new();
        for (index, param) in chip.params.iter().enumerate() {
            let find = |wanted: &str| vars.iter().find(|(n, _)| n == wanted).map(|(_, v)| *v);
            let value = given.get(index).copied().or_else(|| param.default.as_ref().and_then(|e| constant(e, &find)));
            let Some(value) = value else {
                return self.fail(
                    Diagnostic::error(span, format!("Bei „{name}“ fehlt die Einstellung „{}“.", param.name.name))
                        .hint(format!("Schreibe zum Beispiel {name}<8>(…).")),
                );
            };
            vars.push((param.name.name.clone(), value));
        }
        Ok(vars)
    }

    fn body(&mut self, chip: &'a Chip, scope: ScopeId) {
        let mut works = Vec::new();
        self.expand(&chip.items, scope, &mut works);
        for work in &works {
            self.declare_implicit(work);
        }
        for work in &works {
            // Ein Fehler in einer Zeile ist gemeldet, die übrigen Zeilen werden trotzdem geprüft.
            let _ = self.item(work, chip.is_main);
        }
    }

    /// Rollt Wiederholungen aus und meldet alles an, was mit Breite dasteht.
    fn expand(&mut self, items: &'a [Item], scope: ScopeId, works: &mut Vec<Work<'a>>) {
        for item in items {
            match item {
                Item::In(decls) => self.declare_ports(decls, scope, SigKind::In),
                Item::Out(decls) => self.declare_ports(decls, scope, SigKind::Out),
                Item::Wire(decls) => self.declare_ports(decls, scope, SigKind::Wire),
                Item::Reg(decls) => {
                    for decl in decls {
                        let _ = self.declare_reg(decl, scope);
                    }
                }
                Item::Mem { name, depth, width, from } => {
                    let _ = self.declare_mem(name, depth, width, from.clone(), scope);
                }
                Item::For { var, from, to, body } => {
                    let _ = self.expand_loop(var, (from, to), body, scope, works);
                }
                Item::If { cond, then, otherwise } => {
                    if let Ok(value) = self.need_constant(cond, scope, "Die Bedingung von if") {
                        self.expand(if value != 0 { then } else { otherwise }, scope, works);
                    }
                }
                Item::Assign { .. } | Item::Next { .. } | Item::Device(_) => works.push(Work { item, scope }),
            }
        }
    }

    fn expand_loop(
        &mut self,
        var: &'a Ident,
        range: (&'a Expr, &'a Expr),
        body: &'a [Item],
        scope: ScopeId,
        works: &mut Vec<Work<'a>>,
    ) -> Done<()> {
        let from = self.need_constant(range.0, scope, "Der Anfang der Wiederholung")?;
        let to = self.need_constant(range.1, scope, "Das Ende der Wiederholung")?;
        if to - from >= MAX_LOOP {
            return self
                .error(range.1.span, format!("Diese Wiederholung läuft {} Mal, das ist zu oft.", to - from + 1));
        }
        for value in from..=to {
            self.scopes.push(Scope {
                parent: Some(scope),
                vars: HashMap::from([(var.name.clone(), value)]),
                suffix: format!("[{value}]"),
                ..Scope::default()
            });
            let inner = self.scopes.len() - 1;
            self.expand(body, inner, works);
        }
        Ok(())
    }

    fn decl_width(&mut self, decl: &Decl, scope: ScopeId) -> Done<u32> {
        match &decl.width {
            Some(width) => self.need_range(width, scope, "Die Breite", 1, i128::from(MAX_WIDTH)),
            None => Ok(1),
        }
    }

    fn declare_ports(&mut self, decls: &[Decl], scope: ScopeId, kind: SigKind) {
        for decl in decls {
            if kind != SigKind::Wire && self.scopes[scope].parent.is_some() {
                self.report(Diagnostic::error(decl.name.span, "Ein- und Ausgänge stehen nicht in einer Wiederholung."));
                continue;
            }
            let Ok(width) = self.decl_width(decl, scope) else { continue };
            let name = self.label(scope, &decl.name.name);
            let sig = self.new_sig(name.clone(), width, kind, decl.name.span);
            let port = Port { name, width, sig };
            let inst = &mut self.design.insts[self.inst as usize];
            match kind {
                SigKind::In => inst.inputs.push(port),
                SigKind::Out => inst.outputs.push(port),
                _ => {}
            }
            self.declare(scope, &decl.name, Entry::Sig(sig));
        }
    }

    fn declare_reg(&mut self, decl: &'a Decl, scope: ScopeId) -> Done<()> {
        let width = self.decl_width(decl, scope)?;
        let init = match &decl.init {
            Some(init) => {
                let value = self.need_constant(init, scope, "Der Anfangswert")?;
                let id = self.constant_node(value, width, init.span)?;
                match self.design.nodes[id as usize].op {
                    Op::Const(value) => value,
                    _ => 0,
                }
            }
            None => 0,
        };
        let index = self.design.regs.len() as u32;
        let name = self.label(scope, &decl.name.name);
        let q = self.node(Op::Reg(index), &[], width, decl.name.span)?;
        let sig = self.new_sig(name.clone(), width, SigKind::Reg(index), decl.name.span);
        let next = self.new_sig(name.clone(), width, SigKind::Next, decl.name.span);
        self.design.insts[self.inst as usize].regs.push(index);
        self.design.regs.push(Reg { name, inst: self.inst, width, init, q, next, span: decl.name.span });
        self.declare(scope, &decl.name, Entry::Sig(sig));
        Ok(())
    }

    fn declare_mem(
        &mut self,
        name: &Ident,
        depth: &'a Expr,
        width: &'a Expr,
        from: Option<(String, Span)>,
        scope: ScopeId,
    ) -> Done<()> {
        let depth = self.need_range(depth, scope, "Die Anzahl der Zellen", 1, 1 << 26)?;
        let width = self.need_range(width, scope, "Die Breite einer Zelle", 1, i128::from(MAX_WIDTH))?;
        if u64::from(depth) * u64::from(width) > MAX_MEM_BITS {
            return self.error(name.span, "Dieser Speicher ist zu groß. Höchstens 64 MB sind möglich.");
        }
        let index = self.design.mems.len() as u32;
        let label = self.label(scope, &name.name);
        self.design.mems.push(Mem {
            name: label,
            inst: self.inst,
            depth,
            width,
            from,
            writes: Vec::new(),
            span: name.span,
        });
        self.declare(scope, name, Entry::Mem(index));
        Ok(())
    }

    /// Ein Name, der links von = steht und nirgends angemeldet ist, wird zur Leitung.
    fn declare_implicit(&mut self, work: &Work<'a>) {
        let Item::Assign { target, value } = work.item else { return };
        let scope = work.scope;
        if self.lookup(scope, &target.name.name).is_some() {
            return;
        }
        if target.index.is_some() {
            let name = &target.name.name;
            self.report(
                Diagnostic::error(target.name.span, format!("„{name}“ ist noch nicht angemeldet."))
                    .hint(format!("Wenn du einzelne Bits belegst, muss die Breite bekannt sein: wire {name}[8]")),
            );
            return;
        }
        if let ExprKind::Call { name, params, .. } = &value.kind
            && !FUNCTIONS.contains(&name.name.as_str())
        {
            let label = self.label(scope, &target.name.name);
            if let Ok(inst) = self.create_call(name, params, label, value.span, scope) {
                self.declare(scope, &target.name, Entry::Inst(inst));
            }
            return;
        }
        let label = self.label(scope, &target.name.name);
        self.lazies.push(Lazy { name: label, value, span: target.name.span, scope, state: LazyState::New });
        self.declare(scope, &target.name, Entry::Lazy(self.lazies.len() - 1));
    }

    fn create_call(
        &mut self,
        name: &Ident,
        params: &[Expr],
        label: String,
        span: Span,
        scope: ScopeId,
    ) -> Done<InstId> {
        let file = self.design.insts[self.inst as usize].file;
        let own = self.project.find_chip(file, &name.name, name.span);
        if own.is_err() && DEVICES.contains(&name.name.as_str()) {
            return self.create_device(name, label, span);
        }
        let chip = match own {
            Ok(chip) => chip,
            Err(diag) => return self.fail(diag),
        };
        let mut values = Vec::new();
        for param in params {
            values.push(self.need_constant(param, scope, "Eine Einstellung")?);
        }
        self.instantiate(chip, &values, label, span, Some(self.inst))
    }

    fn check_driven(&mut self, inst: InstId, chip: &Chip) {
        if !chip.is_main && self.design.insts[inst as usize].outputs.is_empty() {
            self.report(
                Diagnostic::error(chip.name.span, format!("Der Chip „{}“ hat keinen Ausgang.", chip.name.name))
                    .hint("Jeder Chip braucht mindestens eine Zeile mit out."),
            );
        }
        let mut found = Vec::new();
        for sig in self.design.insts[inst as usize].sigs.iter().map(|s| &self.design.sigs[*s as usize]) {
            match sig.kind {
                SigKind::Out | SigKind::Wire => found.extend(missing_bits(sig).map(|gap| undriven(sig, &gap))),
                SigKind::In if !sig.used => {
                    found
                        .push(Diagnostic::warning(sig.span, format!("Der Eingang „{}“ wird nicht benutzt.", sig.name)));
                }
                SigKind::In | SigKind::Next | SigKind::Reg(_) => {}
            }
        }
        for diag in found {
            self.report(diag);
        }
        self.finish_regs(inst);
    }

    /// Nicht belegte Bits eines Registers behalten ihren Wert.
    fn finish_regs(&mut self, inst: InstId) {
        for index in self.design.insts[inst as usize].regs.clone() {
            let reg = &self.design.regs[index as usize];
            let (q, next, width, span, name) = (reg.q, reg.next, reg.width, reg.span, reg.name.clone());
            let mut pieces = self.design.sigs[next as usize].pieces.clone();
            if pieces.is_empty() {
                self.report(
                    Diagnostic::warning(span, format!("Das Register „{name}“ ändert sich nie."))
                        .hint(format!("Mit {name} <- … bekommt es einen neuen Wert.")),
                );
            }
            pieces.sort_by_key(|p| p.low);
            pieces.push(Piece { low: width, width: 0, id: NONE });
            let mut from = 0;
            for piece in pieces {
                if piece.low > from {
                    let gap = piece.low - from;
                    let keep = if gap == width { Ok(q) } else { self.node(Op::Slice(from), &[q], gap, span) };
                    if let Ok(id) = keep {
                        self.design.sigs[next as usize].pieces.push(Piece { low: from, width: gap, id });
                    }
                }
                from = piece.low + piece.width;
            }
        }
    }

    /// Verbindet den obersten Chip mit der Außenwelt.
    fn connect_outside(&mut self, top: InstId) {
        self.inst = top;
        let ports = self.design.insts[top as usize].clone();
        for port in &ports.inputs {
            let span = self.design.sigs[port.sig as usize].span;
            if let Ok(id) = self.outside_input(port.name.clone(), port.width, span) {
                let _ = self.drive(port.sig, 0, id, span);
            }
        }
        let mut outputs = Vec::new();
        for port in &ports.outputs {
            let span = self.design.sigs[port.sig as usize].span;
            if let Ok(id) = self.read_sig(port.sig, span) {
                outputs.push((port.name.clone(), port.width, id));
            }
        }
        // Die Ausgänge des Chips stehen vor denen der Geräte.
        let shift = outputs.len() as u32;
        for device in &mut self.design.devices {
            if let Device::Lamp { output, .. } | Device::Display { output, .. } = device {
                *output += shift;
            }
        }
        outputs.append(&mut self.design.outputs);
        self.design.outputs = outputs;
    }

    fn outside_input(&mut self, name: String, width: u32, span: Span) -> Done<Id> {
        self.design.inputs.push((name, width));
        self.node(Op::Input(self.design.inputs.len() as u32 - 1), &[], width, span)
    }

    // ---------------------------------------------------------------- Zeilen

    fn item(&mut self, work: &Work<'a>, is_main: bool) -> Done<()> {
        let scope = work.scope;
        match work.item {
            Item::Assign { target, value } => self.assign(target, value, scope),
            Item::Next { target, value, when } => self.next(target, value, when.as_ref(), scope),
            Item::Device(call) => {
                let ExprKind::Call { name, params, args } = &call.kind else {
                    return self.error(call.span, "Diese Zeile tut nichts. Weise das Ergebnis mit = einer Leitung zu.");
                };
                let is_device = DEVICES.contains(&name.name.as_str());
                if is_device && !is_main {
                    return self.fail(
                        Diagnostic::error(
                            name.span,
                            format!("„{}“ ist ein Gerät und gehört in den Hauptchip.", name.name),
                        )
                        .hint("Schreibe „main chip“ vor den Chip, der den ganzen Rechner enthält."),
                    );
                }
                let label = self.label(scope, &name.name);
                let inst = self.create_call(name, params, label, call.span, scope)?;
                self.connect(inst, args, call.span, scope)
            }
            _ => Ok(()),
        }
    }

    fn assign(&mut self, target: &'a Target, value: &'a Expr, scope: ScopeId) -> Done<()> {
        match self.lookup(scope, &target.name.name) {
            Some(Entry::Inst(inst)) if target.index.is_none() => {
                let ExprKind::Call { args, .. } = &value.kind else {
                    return self.error(target.span, format!("„{}“ ist schon der Name eines Chips.", target.name.name));
                };
                self.connect(inst, args, value.span, scope)
            }
            Some(Entry::Lazy(lazy)) => {
                if !std::ptr::eq(self.lazies[lazy].value, value) {
                    let message = format!("„{}“ wird hier ein zweites Mal belegt.", target.name.name);
                    return self.fail(
                        Diagnostic::error(target.span, message)
                            .hint("Jede Leitung bekommt ihren Wert an genau einer Stelle."),
                    );
                }
                self.force(lazy, target.span).map(|_| ())
            }
            Some(Entry::Sig(sig)) => {
                let (kind, name) = (self.design.sigs[sig as usize].kind, target.name.name.clone());
                if kind == SigKind::In {
                    let message = format!("„{name}“ ist ein Eingang. Sein Wert kommt von außen.");
                    return self.error(target.span, message);
                }
                if matches!(kind, SigKind::Reg(_)) {
                    return self.fail(
                        Diagnostic::error(target.span, format!("„{name}“ ist ein Register und wird mit <- belegt."))
                            .hint(format!("Schreibe: {name} <- … Der neue Wert gilt ab dem nächsten Takt.")),
                    );
                }
                let (low, width) = self.target_bits(target, self.design.sigs[sig as usize].width, scope)?;
                let id = self.sized(value, scope, width, &format!("„{name}“"))?;
                self.drive(sig, low, id, target.span)
            }
            Some(Entry::Mem(_)) => self.fail(
                Diagnostic::error(
                    target.span,
                    format!("„{}“ ist ein Speicher und wird mit <- beschrieben.", target.name.name),
                )
                .hint("Schreibe: ram[adresse] <- wert when schreiben"),
            ),
            // Schon beim Anmelden gemeldet.
            Some(Entry::Inst(_)) | None => Err(Abort),
        }
    }

    fn next(&mut self, target: &'a Target, value: &'a Expr, when: Option<&'a Expr>, scope: ScopeId) -> Done<()> {
        let name = &target.name.name;
        match self.lookup(scope, name) {
            Some(Entry::Mem(mem)) => self.write_mem(mem, target, value, when, scope),
            Some(Entry::Sig(sig)) => {
                let SigKind::Reg(reg) = self.design.sigs[sig as usize].kind else {
                    return self.fail(
                        Diagnostic::error(target.span, format!("„{name}“ ist kein Register."))
                            .hint(format!("Mit <- kann man nur reg und mem belegen. Entweder = benutzen oder oben „reg {name}“ anmelden.")),
                    );
                };
                let (q, next, full) = {
                    let r = &self.design.regs[reg as usize];
                    (r.q, r.next, r.width)
                };
                let (low, width) = self.target_bits(target, full, scope)?;
                let mut id = self.sized(value, scope, width, &format!("„{name}“"))?;
                let is_repeated = self.overlaps(next, low, width);
                if let Some(when) = when {
                    let cond = self.condition(when, scope)?;
                    let old = self.planned(next, q, (low, width), target.span)?;
                    id = self.node(Op::Mux, &[cond, id, old], width, target.span)?;
                } else if is_repeated {
                    return self.fail(
                        Diagnostic::error(
                            target.span,
                            format!("„{name}“ bekommt hier immer einen neuen Wert. Die Zeile darüber zählt dann nie."),
                        )
                        .hint("Ergänze am Ende ein „when“ mit einer Bedingung, oder setze diese Zeile nach oben."),
                    );
                }
                self.drive(next, low, id, target.span)
            }
            Some(_) => self.error(target.span, format!("„{name}“ ist kein Register.")),
            None => self.fail(
                Diagnostic::error(target.span, format!("„{name}“ ist noch nicht angemeldet."))
                    .hint(format!("Ein Register braucht oben eine Zeile wie „reg {name}[8] = 0“.")),
            ),
        }
    }

    /// Was diese Bits eines Registers nach den bisherigen Zeilen bekommen würden. Nimmt es dort weg,
    /// damit die nächste Zeile darauf aufbauen kann. Ohne frühere Zeile ist es der alte Wert.
    fn planned(&mut self, next: SigId, q: Id, (low, width): (u32, u32), span: Span) -> Done<Id> {
        let full = self.design.sigs[next as usize].width;
        let end = low + width;
        let mut kept = Vec::new();
        let mut inside = Vec::new();
        for piece in std::mem::take(&mut self.design.sigs[next as usize].pieces) {
            let (from, to) = (piece.low.max(low), (piece.low + piece.width).min(end));
            if from >= to {
                kept.push(piece);
                continue;
            }
            if piece.low < from {
                let id = self.node(Op::Slice(0), &[piece.id], from - piece.low, span)?;
                kept.push(Piece { low: piece.low, width: from - piece.low, id });
            }
            if to < piece.low + piece.width {
                let rest = piece.low + piece.width - to;
                let id = self.node(Op::Slice(to - piece.low), &[piece.id], rest, span)?;
                kept.push(Piece { low: to, width: rest, id });
            }
            inside.push((from, to, piece.id, piece.low));
        }
        self.design.sigs[next as usize].pieces = kept;
        inside.sort_unstable();
        inside.push((end, end, NONE, 0));

        let mut result: Option<Id> = None;
        let mut at = low;
        for (from, to, id, base) in inside {
            for (from, to, id, base) in [(at, from, q, 0), (from, to, id, base)] {
                if from == to {
                    continue;
                }
                let whole = id == q && to - from == full || id != q && self.width(id) == to - from;
                let part = if whole { id } else { self.node(Op::Slice(from - base), &[id], to - from, span)? };
                result = Some(match result {
                    None => part,
                    Some(low_part) => self.node(Op::Concat, &[part, low_part], to - low, span)?,
                });
            }
            at = to;
        }
        result.ok_or(Abort)
    }

    fn overlaps(&self, sig: SigId, low: u32, width: u32) -> bool {
        self.design.sigs[sig as usize].pieces.iter().any(|p| low < p.low + p.width && p.low < low + width)
    }

    fn write_mem(
        &mut self,
        mem: u32,
        target: &'a Target,
        value: &'a Expr,
        when: Option<&'a Expr>,
        scope: ScopeId,
    ) -> Done<()> {
        let Some(Index::At(address)) = &target.index else {
            return self
                .error(target.span, "Beim Speicher muss dabeistehen, welche Zelle gemeint ist: ram[adresse] <- wert");
        };
        let addr = self.address(mem, address, scope)?;
        let name = target.name.name.clone();
        let width = self.design.mems[mem as usize].width;
        let data = self.sized(value, scope, width, &format!("eine Zelle von „{name}“"))?;
        let enable = match when {
            Some(when) => self.condition(when, scope)?,
            None => self.node(Op::Const(1), &[], 1, target.span)?,
        };
        self.design.mems[mem as usize].writes.push(Write { addr, data, enable, span: target.span });
        Ok(())
    }

    fn target_bits(&mut self, target: &'a Target, full: u32, scope: ScopeId) -> Done<(u32, u32)> {
        match &target.index {
            None => Ok((0, full)),
            Some(Index::At(index)) => {
                let bit = self.bit_index(index, full, scope)?;
                Ok((bit, 1))
            }
            Some(Index::Range(from, to)) => self.bit_range(from, to, full, scope),
        }
    }

    fn bit_index(&mut self, index: &Expr, full: u32, scope: ScopeId) -> Done<u32> {
        let bit = self.need_constant(index, scope, "Die Nummer des Bits")?;
        if bit < 0 || bit >= i128::from(full) {
            return self.fail(Diagnostic::error(index.span, format!("Bit {bit} gibt es nicht.")).hint(format!(
                "Bei {} sind es die Nummern 0 bis {}.",
                bits(full),
                full - 1
            )));
        }
        Ok(bit as u32)
    }

    fn bit_range(&mut self, from: &Expr, to: &Expr, full: u32, scope: ScopeId) -> Done<(u32, u32)> {
        let low = self.bit_index(from, full, scope)?;
        let high = self.bit_index(to, full, scope)?;
        if low > high {
            return self.fail(
                Diagnostic::error(from.span.to(to.span), "Der Bereich steht verkehrt herum.")
                    .hint(format!("Das kleinere Bit steht vorn: [{high}..{low}]")),
            );
        }
        Ok((low, high - low + 1))
    }

    // ---------------------------------------------------------------- Anschließen

    fn connect(&mut self, inst: InstId, args: &'a [Arg], span: Span, scope: ScopeId) -> Done<()> {
        let chip = self.design.insts[inst as usize].chip.clone();
        if self.design.insts[inst as usize].definition == Span::default() && DEVICES.contains(&chip.as_str()) {
            return self.connect_device(inst, &chip, args, span, scope);
        }
        let ports = self.design.insts[inst as usize].inputs.clone();
        let mut given: Vec<Option<&'a Expr>> = vec![None; ports.len()];
        for (index, arg) in args.iter().enumerate() {
            let slot = match &arg.name {
                Some(name) => ports.iter().position(|p| p.name == name.name),
                None => (index < ports.len()).then_some(index),
            };
            let Some(slot) = slot else {
                let names = list(ports.iter().map(|p| p.name.as_str()));
                let message = match &arg.name {
                    Some(name) => format!("„{chip}“ hat keinen Eingang „{}“.", name.name),
                    None => format!("„{chip}“ hat nur {} Eingänge, hier stehen {}.", ports.len(), args.len()),
                };
                return self.fail(Diagnostic::error(arg.value.span, message).hint(format!("Eingänge: {names}")));
            };
            if given[slot].replace(&arg.value).is_some() {
                return self.error(arg.value.span, format!("Der Eingang „{}“ steht zweimal da.", ports[slot].name));
            }
        }
        let missing: Vec<&str> =
            ports.iter().zip(&given).filter(|(_, g)| g.is_none()).map(|(p, _)| p.name.as_str()).collect();
        if !missing.is_empty() {
            let message = format!("Bei „{chip}“ fehlt noch: {}.", list(missing));
            return self.fail(
                Diagnostic::error(span, message)
                    .hint(format!("Eingänge: {}", list(ports.iter().map(|p| p.name.as_str())))),
            );
        }
        for (port, value) in ports.iter().zip(given.into_iter().flatten()) {
            let id = self.sized(value, scope, port.width, &format!("Der Eingang „{}“ von „{chip}“", port.name))?;
            self.drive(port.sig, 0, id, value.span)?;
        }
        Ok(())
    }

    fn create_device(&mut self, name: &Ident, label: String, span: Span) -> Done<InstId> {
        let id = self.design.insts.len() as InstId;
        let outputs: &[(&str, u32)] = match name.name.as_str() {
            "Keyboard" => &[("code", 8), ("count", 8), ("down", 1)],
            "Mouse" => &[("x", 16), ("y", 16), ("down", 1)],
            "Clock" => &[("ms", 16), ("seconds", 16)],
            "Button" | "Switch" => &[("on", 1)],
            _ => &[],
        };
        self.design.insts.push(Inst {
            parent: Some(self.inst),
            name: label.clone(),
            chip: name.name.clone(),
            params: Vec::new(),
            file: self.design.insts[self.inst as usize].file,
            span,
            definition: Span::default(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            children: Vec::new(),
            sigs: Vec::new(),
            regs: Vec::new(),
        });
        self.design.insts[self.inst as usize].children.push(id);
        let before = std::mem::replace(&mut self.inst, id);
        for (port, width) in outputs {
            let node = self.outside_input(format!("{label}.{port}"), *width, span)?;
            let sig = self.new_sig((*port).into(), *width, SigKind::Out, span);
            self.drive(sig, 0, node, span)?;
            self.design.insts[id as usize].outputs.push(Port { name: (*port).into(), width: *width, sig });
        }
        self.inst = before;
        Ok(id)
    }

    fn connect_device(&mut self, inst: InstId, chip: &str, args: &'a [Arg], span: Span, scope: ScopeId) -> Done<()> {
        let allowed: &[&str] = match chip {
            "Screen" => &["width", "height", "source", "start"],
            "TextScreen" => &["columns", "rows", "source", "start"],
            "Button" | "Switch" => &["label"],
            "Lamp" => &["on", "label"],
            "Display" => &["value", "label"],
            _ => &[],
        };
        let mut given: HashMap<&str, &'a Expr> = HashMap::new();
        for (index, arg) in args.iter().enumerate() {
            let name = match &arg.name {
                Some(name) => allowed.iter().find(|a| **a == name.name),
                None => allowed.get(index),
            };
            let Some(name) = name else {
                let hint = if allowed.is_empty() {
                    "Dieses Gerät hat keine Angaben.".into()
                } else {
                    list(allowed.iter().copied())
                };
                return self.fail(Diagnostic::error(arg.value.span, format!("Das kennt „{chip}“ nicht.")).hint(hint));
            };
            given.insert(name, &arg.value);
        }
        let label = match given.get("label").map(|e| (&e.kind, e.span)) {
            Some((ExprKind::Text(text), _)) => text.clone(),
            Some((_, span)) => return self.error(span, "Die Beschriftung steht in Anführungszeichen."),
            None => self.design.insts[inst as usize].name.clone(),
        };
        let input = |elab: &Self, port: usize| {
            let sig = elab.design.insts[inst as usize].outputs[port].sig;
            match elab.design.nodes[elab.design.sigs[sig as usize].pieces[0].id as usize].op {
                Op::Input(index) => index,
                _ => 0,
            }
        };
        let device = match chip {
            "Screen" | "TextScreen" => self.screen(chip, &given, span, scope)?,
            "Keyboard" => Device::Keyboard { code: input(self, 0), count: input(self, 1), down: input(self, 2) },
            "Mouse" => Device::Mouse { x: input(self, 0), y: input(self, 1), down: input(self, 2) },
            "Clock" => Device::Clock { ms: input(self, 0), seconds: input(self, 1) },
            "Button" => Device::Button { label, input: input(self, 0) },
            "Switch" => Device::Switch { label, input: input(self, 0) },
            _ => {
                let Some(value) = given.get(allowed[0]) else {
                    return self.error(span, format!("Bei „{chip}“ fehlt der Wert, der angezeigt wird."));
                };
                let id = if chip == "Lamp" { self.condition(value, scope)? } else { self.expr(value, scope, None)? };
                let width = self.width(id);
                let sig = self.new_sig(allowed[0].into(), width, SigKind::In, span);
                self.design.sigs[sig as usize].inst = inst;
                self.design.sigs[sig as usize].used = true;
                self.drive(sig, 0, id, span)?;
                self.design.insts[inst as usize].inputs.push(Port { name: allowed[0].into(), width, sig });
                let output = self.design.outputs.len() as u32;
                self.design.outputs.push((label.clone(), width, id));
                if chip == "Lamp" { Device::Lamp { label, output } } else { Device::Display { label, output, width } }
            }
        };
        self.design.devices.push(device);
        Ok(())
    }

    fn screen(&mut self, chip: &str, given: &HashMap<&str, &'a Expr>, span: Span, scope: ScopeId) -> Done<Device> {
        let is_text = chip == "TextScreen";
        let (across, down, max) = if is_text { ("columns", "rows", 200) } else { ("width", "height", 1024) };
        let mut size = |name: &str, default: Option<u32>, max: i128| match (given.get(name), default) {
            (Some(expr), _) => self.need_range(expr, scope, &format!("„{name}“"), 0, max),
            (None, Some(default)) => Ok(default),
            (None, None) => self.error(span, format!("Bei „{chip}“ fehlt „{name}“.")),
        };
        let x = size(across, is_text.then_some(40), max)?.max(1);
        let y = size(down, is_text.then_some(25), max)?.max(1);
        let start = size("start", Some(0), 1 << 26)?;
        let source = given.get("source").map(|e| (&e.kind, e.span));
        let mem = match source {
            Some((ExprKind::Name(name), _)) => self.lookup(scope, name),
            _ => None,
        };
        let Some(Entry::Mem(mem)) = mem else {
            return self.fail(
                Diagnostic::error(source.map_or(span, |s| s.1), format!("„{chip}“ braucht einen Speicher als Quelle."))
                    .hint("Lege mit mem einen Bildspeicher an und schreibe zum Beispiel source: bild"),
            );
        };
        let cells = self.design.mems[mem as usize].depth;
        if u64::from(start) + u64::from(x) * u64::from(y) > u64::from(cells) {
            let message = format!("Das Bild braucht {} Zellen ab {start}, der Speicher hat nur {cells}.", x * y);
            return self.error(span, message);
        }
        Ok(if is_text {
            Device::TextScreen { mem, columns: x, rows: y, start }
        } else {
            Device::Screen { mem, width: x, height: y, start }
        })
    }

    // ---------------------------------------------------------------- Ausdrücke

    /// Wert mit genau dieser Breite.
    fn sized(&mut self, expr: &'a Expr, scope: ScopeId, width: u32, target: &str) -> Done<Id> {
        let id = self.expr(expr, scope, Some(width))?;
        let found = self.width(id);
        if found != width {
            let hint = if found < width {
                format!("Mit extend(…, {width}) füllst du vorne mit Nullen auf.")
            } else {
                format!("Mit [0..{}] nimmst du nur die unteren Bits.", width - 1)
            };
            let message =
                format!("Die Breiten passen nicht: {target} hat {}, hier kommen {} an.", bits(width), bits(found));
            return self.fail(Diagnostic::error(expr.span, message).hint(hint));
        }
        Ok(id)
    }

    fn condition(&mut self, expr: &'a Expr, scope: ScopeId) -> Done<Id> {
        let id = self.expr(expr, scope, Some(1))?;
        let found = self.width(id);
        if found != 1 {
            return self.fail(
                Diagnostic::error(expr.span, format!("Eine Bedingung hat genau 1 Bit, hier sind es {found}."))
                    .hint("Vergleiche mit einer Zahl (a != 0) oder nimm any(a)."),
            );
        }
        Ok(id)
    }

    fn force(&mut self, lazy: usize, span: Span) -> Done<SigId> {
        match self.lazies[lazy].state {
            LazyState::Done(sig) => Ok(sig),
            LazyState::Failed => Err(Abort),
            LazyState::Busy => {
                let name = self.lazies[lazy].name.clone();
                self.fail(
                    Diagnostic::error(
                        span,
                        format!("„{name}“ hängt von sich selbst ab, deshalb ist die Breite unklar."),
                    )
                    .hint(format!("Melde die Leitung vorher an: wire {name}")),
                )
            }
            LazyState::New => {
                self.lazies[lazy].state = LazyState::Busy;
                let (value, scope, at) = (self.lazies[lazy].value, self.lazies[lazy].scope, self.lazies[lazy].span);
                let result = self.expr(value, scope, None).and_then(|id| {
                    let sig = self.new_sig(self.lazies[lazy].name.clone(), self.width(id), SigKind::Wire, at);
                    self.drive(sig, 0, id, at)?;
                    Ok(sig)
                });
                self.lazies[lazy].state = result.map_or(LazyState::Failed, LazyState::Done);
                result
            }
        }
    }

    /// `want` ist die Breite, die gebraucht wird. Sie hilft nur Zahlen, ihre Breite zu finden.
    fn expr(&mut self, expr: &'a Expr, scope: ScopeId, want: Option<u32>) -> Done<Id> {
        if let Some(value) = self.constant(expr, scope) {
            let own = if let ExprKind::Num { width, .. } = expr.kind { width } else { None };
            let Some(width) = want.or(own).filter(|w| (1..=MAX_WIDTH).contains(w)) else {
                return self.fail(
                    Diagnostic::error(
                        expr.span,
                        format!("Hier ist unklar, wie viele Bits die Zahl {value} haben soll."),
                    )
                    .hint("Schreibe sie binär (0b0101) oder hexadezimal (0x5), dann zählt jede Stelle mit."),
                );
            };
            return self.constant_node(value, width, expr.span);
        }
        let span = expr.span;
        match &expr.kind {
            // Einfache Zahlen sind oben schon erledigt.
            ExprKind::Num { .. } => Err(Abort),
            ExprKind::Text(_) => self.error(span, "Text kann hier nicht stehen."),
            ExprKind::Name(name) => self.name(name, span, scope),
            ExprKind::Not(inner) => {
                let id = self.expr(inner, scope, want)?;
                self.node(Op::Not, &[id], self.width(id), span)
            }
            ExprKind::Neg(inner) => {
                let id = self.expr(inner, scope, want)?;
                let zero = self.node(Op::Const(0), &[], self.width(id), span)?;
                self.node(Op::Sub, &[zero, id], self.width(id), span)
            }
            ExprKind::Binary(op, left, right) => self.binary(*op, left, right, scope, want, span),
            ExprKind::Choose(cond, yes, no) => {
                let cond = self.condition(cond, scope)?;
                let sides = self.same_width(&[yes, no], scope, want, "Beide Möglichkeiten", span)?;
                self.node(Op::Mux, &[cond, sides[0], sides[1]], self.width(sides[0]), span)
            }
            ExprKind::Match(value, arms) => self.match_expr(value, arms, scope, want, span),
            ExprKind::Call { name, params, args } => {
                if FUNCTIONS.contains(&name.name.as_str()) {
                    return self.function(name, args, scope, want, span);
                }
                let inst = self.anonymous(name, params, args, span, scope)?;
                self.only_output(inst, &name.name, span)
            }
            ExprKind::Field(inner, field) => self.field(inner, field, scope),
            ExprKind::At(base, index) => self.at(base, index, scope, span),
            ExprKind::Range(base, from, to) => {
                let base = self.expr(base, scope, None)?;
                let (low, width) = self.bit_range(from, to, self.width(base), scope)?;
                self.node(Op::Slice(low), &[base], width, span)
            }
        }
    }

    fn name(&mut self, name: &str, span: Span, scope: ScopeId) -> Done<Id> {
        match self.lookup(scope, name) {
            Some(Entry::Sig(sig)) => self.read_sig(sig, span),
            Some(Entry::Lazy(lazy)) => {
                let sig = self.force(lazy, span)?;
                self.read_sig(sig, span)
            }
            Some(Entry::Inst(inst)) => self.only_output(inst, name, span),
            Some(Entry::Mem(_)) => self.fail(
                Diagnostic::error(span, format!("„{name}“ ist ein Speicher. Welche Zelle meinst du?"))
                    .hint(format!("Schreibe {name}[adresse].")),
            ),
            None => self.unknown_name(scope, name, span),
        }
    }

    fn anonymous(
        &mut self,
        name: &Ident,
        params: &[Expr],
        args: &'a [Arg],
        span: Span,
        scope: ScopeId,
    ) -> Done<InstId> {
        let siblings = &self.design.insts[self.inst as usize].children;
        let same = siblings.iter().filter(|c| self.design.insts[**c as usize].chip == name.name).count();
        let label = self.label(scope, &format!("{} {}", name.name, same + 1));
        let inst = self.create_call(name, params, label, span, scope)?;
        self.connect(inst, args, span, scope)?;
        Ok(inst)
    }

    fn only_output(&mut self, inst: InstId, name: &str, span: Span) -> Done<Id> {
        let outputs = &self.design.insts[inst as usize].outputs;
        if let [only] = outputs.as_slice() {
            let sig = only.sig;
            return self.read_sig(sig, span);
        }
        let names = list(outputs.iter().map(|p| p.name.as_str()));
        let example = outputs.first().map(|p| format!("{name}.{}", p.name)).unwrap_or_default();
        self.fail(
            Diagnostic::error(span, format!("„{name}“ hat mehrere Ausgänge. Welchen meinst du?"))
                .hint(format!("Schreibe zum Beispiel {example}. Ausgänge: {names}")),
        )
    }

    fn field(&mut self, inner: &'a Expr, field: &Ident, scope: ScopeId) -> Done<Id> {
        let inst = match &inner.kind {
            ExprKind::Name(name) => match self.lookup(scope, name) {
                Some(Entry::Inst(inst)) => inst,
                Some(_) => {
                    return self.error(inner.span, format!("„{name}“ ist kein Chip und hat keine Ausgänge."));
                }
                None => return self.unknown_name(scope, name, inner.span),
            },
            ExprKind::Call { name, params, args } => self.anonymous(name, params, args, inner.span, scope)?,
            _ => return self.error(inner.span, "Nur ein Chip hat Ausgänge, die man mit einem Punkt nennt."),
        };
        let found = &self.design.insts[inst as usize];
        let port = found.outputs.iter().chain(&found.inputs).find(|p| p.name == field.name).map(|p| p.sig);
        if let Some(sig) = port {
            return self.read_sig(sig, field.span);
        }
        let names: Vec<String> = found.outputs.iter().map(|p| p.name.clone()).collect();
        let message = format!("„{}“ hat keinen Ausgang „{}“.", found.chip, field.name);
        let diag = Diagnostic::error(field.span, message);
        self.fail(diag.hint(format!("Ausgänge: {}", list(names.iter().map(String::as_str)))))
    }

    fn at(&mut self, base: &'a Expr, index: &'a Expr, scope: ScopeId, span: Span) -> Done<Id> {
        if let ExprKind::Name(name) = &base.kind
            && let Some(Entry::Mem(mem)) = self.lookup(scope, name)
        {
            let addr = self.address(mem, index, scope)?;
            let width = self.design.mems[mem as usize].width;
            return self.node(Op::Read(mem), &[addr], width, span);
        }
        let base = self.expr(base, scope, None)?;
        let width = self.width(base);
        if self.constant(index, scope).is_some() {
            let bit = self.bit_index(index, width, scope)?;
            return self.node(Op::Slice(bit), &[base], 1, span);
        }
        let index = self.expr(index, scope, None)?;
        let shifted = self.node(Op::Shr, &[base, index], width, span)?;
        self.node(Op::Slice(0), &[shifted], 1, span)
    }

    fn address(&mut self, mem: u32, index: &'a Expr, scope: ScopeId) -> Done<Id> {
        let depth = self.design.mems[mem as usize].depth;
        let needed = address_width(depth);
        let id = self.expr(index, scope, Some(needed))?;
        let found = self.width(id);
        if found > needed {
            return self.fail(
                Diagnostic::error(
                    index.span,
                    format!("Die Adresse hat {}, für {depth} Zellen reichen {}.", bits(found), bits(needed)),
                )
                .hint(format!("Nimm nur die unteren Bits: [0..{}]", needed - 1)),
            );
        }
        Ok(id)
    }

    /// Wertet mehrere Teile aus, die gleich breit sein müssen. Zahlen richten sich nach den anderen.
    fn same_width(
        &mut self,
        parts: &[&'a Expr],
        scope: ScopeId,
        want: Option<u32>,
        what: &str,
        span: Span,
    ) -> Done<Vec<Id>> {
        let mut ids = vec![NONE; parts.len()];
        let mut width = None;
        for (index, part) in parts.iter().enumerate() {
            if self.constant(part, scope).is_some() {
                continue;
            }
            let id = self.expr(part, scope, width.or(want))?;
            let found = self.width(id);
            if let Some(expected) = width.filter(|w| *w != found) {
                let message =
                    format!("{what} müssen gleich breit sein, hier treffen {} auf {}.", bits(expected), bits(found));
                return self.fail(
                    Diagnostic::error(span, message)
                        .hint(format!("Mit extend(…, {}) machst du den schmalen Teil breiter.", expected.max(found))),
                );
            }
            width = Some(found);
            ids[index] = id;
        }
        for (index, part) in parts.iter().enumerate() {
            if ids[index] == NONE {
                ids[index] = self.expr(part, scope, width.or(want))?;
                width = width.or(Some(self.width(ids[index])));
            }
        }
        Ok(ids)
    }

    fn binary(
        &mut self,
        op: BinOp,
        left: &'a Expr,
        right: &'a Expr,
        scope: ScopeId,
        want: Option<u32>,
        span: Span,
    ) -> Done<Id> {
        match op {
            BinOp::Concat => {
                let high = self.expr(left, scope, None)?;
                let low = self.expr(right, scope, None)?;
                let width = self.width(high) + self.width(low);
                if width > MAX_WIDTH {
                    return self
                        .error(span, format!("Zusammen sind das {width} Bit. Ein Bus hat höchstens {MAX_WIDTH}."));
                }
                self.node(Op::Concat, &[high, low], width, span)
            }
            BinOp::Shl | BinOp::Shr => {
                let value = self.expr(left, scope, want)?;
                let by = match self.constant(right, scope) {
                    Some(by) if (0..=64).contains(&by) => self.constant_node(by, 7, right.span)?,
                    _ => self.expr(right, scope, None)?,
                };
                let op = if op == BinOp::Shl { Op::Shl } else { Op::Shr };
                self.node(op, &[value, by], self.width(value), span)
            }
            _ => {
                let compare = matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge);
                let what = format!("Beide Seiten von {}", op.symbol());
                let ids = self.same_width(&[left, right], scope, if compare { None } else { want }, &what, span)?;
                let (a, b) = (ids[0], ids[1]);
                let (op, args) = match op {
                    BinOp::And => (Op::And, [a, b]),
                    BinOp::Or => (Op::Or, [a, b]),
                    BinOp::Xor => (Op::Xor, [a, b]),
                    BinOp::Add => (Op::Add, [a, b]),
                    BinOp::Sub => (Op::Sub, [a, b]),
                    BinOp::Mul => (Op::Mul, [a, b]),
                    BinOp::Eq => (Op::Eq, [a, b]),
                    BinOp::Ne => (Op::Ne, [a, b]),
                    BinOp::Lt => (Op::Lt, [a, b]),
                    BinOp::Le => (Op::Le, [a, b]),
                    BinOp::Gt => (Op::Lt, [b, a]),
                    BinOp::Ge => (Op::Le, [b, a]),
                    BinOp::Shl | BinOp::Shr | BinOp::Concat => return Err(Abort),
                };
                self.node(op, &args, if compare { 1 } else { self.width(a) }, span)
            }
        }
    }

    fn match_expr(
        &mut self,
        value: &'a Expr,
        arms: &'a [Arm],
        scope: ScopeId,
        want: Option<u32>,
        span: Span,
    ) -> Done<Id> {
        let value = self.expr(value, scope, None)?;
        let width = self.width(value);
        let results: Vec<&Expr> = arms.iter().map(|a| &a.value).collect();
        if results.is_empty() {
            return self.error(span, "In match fehlen die Fälle.");
        }
        let results = self.same_width(&results, scope, want, "Alle Fälle", span)?;
        let result_width = self.width(results[0]);
        let mut seen = HashSet::new();
        let mut cases = Vec::new();
        let mut otherwise = None;
        for (arm, result) in arms.iter().zip(&results) {
            if arm.patterns.is_empty() && otherwise.replace(*result).is_some() {
                return self.error(arm.value.span, "else darf nur einmal vorkommen.");
            }
            for pattern in &arm.patterns {
                let number = self.need_constant(pattern, scope, "Ein Fall")?;
                let id = self.constant_node(number, width, pattern.span)?;
                if !seen.insert(number) {
                    return self.error(pattern.span, format!("Den Fall {number} gibt es schon."));
                }
                cases.push((id, *result, pattern.span));
            }
        }
        let complete = width < 20 && seen.len() as u64 > mask(width);
        let mut chain = match otherwise {
            Some(id) => id,
            None if complete => {
                let last = cases.pop().map(|c| c.1);
                last.ok_or(Abort)?
            }
            None => {
                return self.fail(
                    Diagnostic::error(span, "match deckt nicht alle Fälle ab.")
                        .hint("Ergänze eine Zeile „else => …“ für alles Übrige."),
                );
            }
        };
        for (pattern, result, at) in cases.into_iter().rev() {
            let hit = self.node(Op::Eq, &[value, pattern], 1, at)?;
            chain = self.node(Op::Mux, &[hit, result, chain], result_width, at)?;
        }
        Ok(chain)
    }

    fn function(&mut self, name: &Ident, args: &'a [Arg], scope: ScopeId, want: Option<u32>, span: Span) -> Done<Id> {
        let values: Vec<&'a Expr> = args.iter().map(|a| &a.value).collect();
        let (min, max) = match name.name.as_str() {
            "and" | "or" | "xor" | "nand" | "nor" | "xnor" => (2, 8),
            "not" | "all" | "any" | "parity" | "log2" => (1, 1),
            "concat" => (2, 64),
            _ => (2, 2),
        };
        if values.len() < min || values.len() > max {
            let message = format!("„{}“ braucht {min} Werte, hier stehen {}.", name.name, values.len());
            return self.error(span, message);
        }
        match name.name.as_str() {
            "and" | "or" | "xor" | "nand" | "nor" | "xnor" => {
                let ids = self.same_width(&values, scope, want, "Alle Eingänge", span)?;
                let width = self.width(ids[0]);
                let (step, last) = match name.name.as_str() {
                    "and" => (Op::And, Op::And),
                    "or" => (Op::Or, Op::Or),
                    "xor" => (Op::Xor, Op::Xor),
                    "nand" => (Op::And, Op::Nand),
                    "nor" => (Op::Or, Op::Nor),
                    _ => (Op::Xor, Op::Xnor),
                };
                let mut result = ids[0];
                for (index, id) in ids.iter().enumerate().skip(1) {
                    let op = if index + 1 == ids.len() { last } else { step };
                    result = self.node(op, &[result, *id], width, span)?;
                }
                Ok(result)
            }
            "not" => {
                let id = self.expr(values[0], scope, want)?;
                self.node(Op::Not, &[id], self.width(id), span)
            }
            "all" | "any" | "parity" => {
                let id = self.expr(values[0], scope, None)?;
                let op = match name.name.as_str() {
                    "all" => Op::All,
                    "any" => Op::Any,
                    _ => Op::Parity,
                };
                self.node(op, &[id], 1, span)
            }
            "extend" | "signExtend" => {
                let width = self.need_range(values[1], scope, "Die neue Breite", 1, i128::from(MAX_WIDTH))?;
                let id = self.expr(values[0], scope, None)?;
                let old = self.width(id);
                if width < old {
                    return self
                        .error(values[1].span, format!("Der Wert hat schon {}, breiter wird er so nicht.", bits(old)));
                }
                if width == old {
                    return Ok(id);
                }
                if name.name == "signExtend" {
                    return self.node(Op::Sext, &[id], width, span);
                }
                let zero = self.node(Op::Const(0), &[], width - old, span)?;
                self.node(Op::Concat, &[zero, id], width, span)
            }
            "repeat" => {
                let count = self.need_range(values[1], scope, "Die Anzahl", 1, i128::from(MAX_WIDTH))?;
                let id = self.condition(values[0], scope)?;
                self.node(Op::Sext, &[id], count, span)
            }
            "shiftSigned" => {
                let value = self.expr(values[0], scope, want)?;
                let by = self.expr(values[1], scope, Some(7))?;
                self.node(Op::Sar, &[value, by], self.width(value), span)
            }
            "lessSigned" => {
                let ids = self.same_width(&values, scope, None, "Beide Seiten", span)?;
                self.node(Op::LtS, &ids, 1, span)
            }
            "concat" => {
                let mut result = self.expr(values[0], scope, None)?;
                for value in &values[1..] {
                    let low = self.expr(value, scope, None)?;
                    let width = self.width(result) + self.width(low);
                    if width > MAX_WIDTH {
                        return self.error(span, format!("Ein Bus hat höchstens {MAX_WIDTH} Bit."));
                    }
                    result = self.node(Op::Concat, &[result, low], width, span)?;
                }
                Ok(result)
            }
            _ => self.error(span, format!("„{}“ geht nur mit festen Zahlen.", name.name)),
        }
    }
}

// -------------------------------------------------------------------- Helfer

pub fn address_width(depth: u32) -> u32 {
    (32 - (depth - 1).leading_zeros()).max(1)
}

/// Rechnet aus, was schon beim Bauen feststeht.
fn constant(expr: &Expr, var: &dyn Fn(&str) -> Option<i128>) -> Option<i128> {
    let known = |e: &Expr| constant(e, var);
    Some(match &expr.kind {
        ExprKind::Num { value, .. } => i128::from(*value),
        ExprKind::Name(name) => var(name)?,
        ExprKind::Neg(inner) => -known(inner)?,
        ExprKind::Choose(cond, yes, no) => {
            if known(cond)? != 0 {
                known(yes)?
            } else {
                known(no)?
            }
        }
        ExprKind::Call { name, args, .. } if name.name == "log2" && args.len() == 1 => {
            let value = known(&args[0].value)?;
            i128::from(address_width(u32::try_from(value).ok().filter(|v| *v > 0)?))
        }
        ExprKind::Binary(op, left, right) => {
            let (a, b) = (known(left)?, known(right)?);
            match op {
                BinOp::Add => a.checked_add(b)?,
                BinOp::Sub => a.checked_sub(b)?,
                BinOp::Mul => a.checked_mul(b)?,
                BinOp::Shl => a.checked_shl(u32::try_from(b).ok()?)?,
                BinOp::Shr => a.checked_shr(u32::try_from(b).ok()?)?,
                BinOp::And => a & b,
                BinOp::Or => a | b,
                BinOp::Xor => a ^ b,
                BinOp::Eq => i128::from(a == b),
                BinOp::Ne => i128::from(a != b),
                BinOp::Lt => i128::from(a < b),
                BinOp::Le => i128::from(a <= b),
                BinOp::Gt => i128::from(a > b),
                BinOp::Ge => i128::from(a >= b),
                BinOp::Concat => return None,
            }
        }
        _ => return None,
    })
}

fn bits(width: u32) -> String {
    format!("{width} Bit")
}

fn list<'n>(names: impl IntoIterator<Item = &'n str>) -> String {
    names.into_iter().collect::<Vec<_>>().join(", ")
}

fn undriven(sig: &Sig, gap: &str) -> Diagnostic {
    let what = if sig.kind == SigKind::Out { "Der Ausgang" } else { "Die Leitung" };
    let rest = if sig.width == 1 || gap == "alle Bits" {
        "hat noch keinen Wert".into()
    } else {
        format!("ist nicht ganz belegt, es fehlt: {gap}")
    };
    Diagnostic::error(sig.span, format!("{what} „{}“ {rest}.", sig.name))
        .hint(format!("Ergänze eine Zeile „{} = …“.", sig.name))
}

/// Beschreibt die Bits, die niemand treibt.
fn missing_bits(sig: &Sig) -> Option<String> {
    let driven = sig.pieces.iter().fold(0u64, |all, p| all | mask(p.width) << p.low);
    let missing = mask(sig.width) & !driven;
    if missing == 0 {
        return None;
    }
    if missing == mask(sig.width) {
        return Some("alle Bits".into());
    }
    let mut parts = Vec::new();
    let mut bit = 0;
    while bit < sig.width {
        if missing >> bit & 1 == 1 {
            let start = bit;
            while bit + 1 < sig.width && missing >> (bit + 1) & 1 == 1 {
                bit += 1;
            }
            parts.push(if start == bit { format!("Bit {bit}") } else { format!("Bit {start} bis {bit}") });
        }
        bit += 1;
    }
    Some(parts.join(", "))
}
