//! Der Optimierer: findet in Einzelgattern wieder, was gemeint ist.
//!
//! Aus vielen gleichartigen Gattern nebeneinander wird eine Rechnung auf dem ganzen Bus, aus einer
//! Übertragskette ein Addierer, aus einem UND-Baum ein Vergleich. Das Ergebnis bleibt immer gleich.

use std::collections::HashMap;

use crate::build::{Builder, compact, renumber};
use crate::netlist::{Graph, Id, Op, mask};

/// So viele Blätter eines UND- oder ODER-Baums werden höchstens gemeinsam betrachtet.
const MAX_LEAVES: usize = 128;

/// Vereinfacht eine Schaltung ohne Schleifen.
pub fn optimize(graph: &Graph) -> Graph {
    let clean = share(graph);
    let mut optimizer = Optimizer {
        old: &clean,
        new: Builder::default(),
        words: HashMap::new(),
        singles: HashMap::new(),
        groups: HashMap::new(),
        members: HashMap::new(),
        adders: HashMap::new(),
    };
    for (index, port) in clean.inputs.iter().enumerate() {
        let id = optimizer.new.raw(Op::Input(index as u32), &[], port.width);
        optimizer.words.insert(port.id, id);
    }
    for bus in buses(&clean) {
        optimizer.word(bus);
    }
    let roots: Vec<Id> = clean.inputs.iter().map(|p| p.id).chain(clean.roots()).collect();
    for root in roots {
        optimizer.word(root);
    }
    let Optimizer { new, words, .. } = optimizer;
    compact(&renumber(&clean, new.nodes, |id| words[&id]))
}

/// Fasst gleiche Bauteile zusammen, lässt aber den Aufbau stehen, damit Muster erkennbar bleiben.
fn share(graph: &Graph) -> Graph {
    let mut builder = Builder::default();
    let mut to = vec![0; graph.nodes.len()];
    let inputs = graph.inputs.iter().map(|p| p.id);
    for id in graph.order(inputs.chain(graph.roots())).unwrap_or_default() {
        let node = graph.node(id);
        let args: Vec<Id> = node.inputs().iter().map(|a| to[*a as usize]).collect();
        to[id as usize] = builder.raw(node.op, &args, node.width);
    }
    renumber(graph, builder.nodes, |id| to[id as usize])
}

/// Zusammengesetzte Werte, die als Ganzes benutzt werden, in Rechenreihenfolge.
fn buses(graph: &Graph) -> Vec<Id> {
    let mut whole = vec![false; graph.nodes.len()];
    for node in graph.nodes.iter().filter(|n| n.op != Op::Concat) {
        node.inputs().iter().for_each(|a| whole[*a as usize] = true);
    }
    graph.roots().for_each(|r| whole[r as usize] = true);
    let order = graph.order(graph.roots()).unwrap_or_default();
    order.into_iter().filter(|id| whole[*id as usize] && graph.node(*id).op == Op::Concat).collect()
}

/// Ein einzelnes Bit der alten Schaltung.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Bit {
    Const,
    Of(Id, u32),
}

/// Ein Bit oder sein Gegenteil. `Const` ohne `neg` ist 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Lit {
    bit: Bit,
    neg: bool,
}

const ZERO: Lit = Lit { bit: Bit::Const, neg: false };
const ONE: Lit = Lit { bit: Bit::Const, neg: true };

impl std::ops::Not for Lit {
    type Output = Lit;

    fn not(self) -> Lit {
        Lit { neg: !self.neg, ..self }
    }
}

/// Wie ein Bit entsteht, Verneinungen schon nach innen gezogen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    And(Lit, Lit),
    Or(Lit, Lit),
    Xor(Lit, Lit),
    Mux(Lit, Lit, Lit),
    Leaf,
}

/// Glied eines ODER: ein UND-Paar oder ein einzelnes Bit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Term {
    Pair(Lit, Lit),
    Single(Lit),
}

/// Oberste Stelle eines erkannten Addierers, um seinen Übertrag wiederzufinden.
#[derive(Clone, Copy)]
struct AdderTop {
    a: Lit,
    b: Lit,
    half: Lit,
    carry: Lit,
    words: (Id, Id),
    first_carry: Lit,
    width: u32,
}

struct Optimizer<'g> {
    old: &'g Graph,
    new: Builder,
    words: HashMap<Id, Id>,
    singles: HashMap<Id, Id>,
    groups: HashMap<Vec<Lit>, Id>,
    /// Bits, die schon Teil eines neuen Werts sind: Wert, Stelle, verneint.
    members: HashMap<Bit, (Id, u32, bool)>,
    adders: HashMap<(Lit, Lit), AdderTop>,
}

impl Optimizer<'_> {
    // ---------------------------------------------------------------- Bits verfolgen

    /// Verfolgt ein Bit durch Verdrahtung und Verneinungen bis zu seiner Quelle.
    fn lit(&self, id: Id, index: u32) -> Lit {
        let (mut id, mut index, mut neg) = (id, index, false);
        loop {
            let node = self.old.node(id);
            match node.op {
                Op::Slice(low) => index += low,
                Op::Concat => {
                    let split = self.old.width(node.args[1]);
                    if index >= split {
                        index -= split;
                    } else {
                        id = node.args[1];
                        continue;
                    }
                }
                Op::Sext => index = index.min(self.old.width(node.args[0]) - 1),
                Op::Not => neg = !neg,
                Op::Const(value) => return Lit { bit: Bit::Const, neg: neg != (value >> index & 1 == 1) },
                _ => return Lit { bit: Bit::Of(id, index), neg },
            }
            id = node.args[0];
        }
    }

    fn view(&self, lit: Lit) -> View {
        let Bit::Of(id, index) = lit.bit else { return View::Leaf };
        let node = self.old.node(id);
        let arg = |slot: usize| self.lit(node.args[slot], index);
        match (node.op, lit.neg) {
            (Op::And, false) | (Op::Nand, true) => View::And(arg(0), arg(1)),
            (Op::And, true) | (Op::Nand, false) => View::Or(!arg(0), !arg(1)),
            (Op::Or, false) | (Op::Nor, true) => View::Or(arg(0), arg(1)),
            (Op::Or, true) | (Op::Nor, false) => View::And(!arg(0), !arg(1)),
            (Op::Xor, false) | (Op::Xnor, true) => View::Xor(arg(0), arg(1)),
            (Op::Xor, true) | (Op::Xnor, false) => View::Xor(arg(0), !arg(1)),
            (Op::Mux, neg) => {
                let (yes, no) = (arg(1), arg(2));
                View::Mux(
                    self.lit(node.args[0], 0),
                    Lit { neg: yes.neg != neg, ..yes },
                    Lit { neg: no.neg != neg, ..no },
                )
            }
            _ => View::Leaf,
        }
    }

    // ---------------------------------------------------------------- Ganze Werte

    /// Übersetzt einen Wert der alten Schaltung in voller Breite.
    fn word(&mut self, id: Id) -> Id {
        if let Some(new) = self.words.get(&id) {
            return *new;
        }
        let node = *self.old.node(id);
        let new = if node.op.is_wiring() || node.op == Op::Not {
            let lits: Vec<Lit> = (0..node.width).map(|i| self.lit(id, i)).collect();
            self.group(&lits)
        } else if node.width == 1 {
            self.single(self.lit(id, 0))
        } else {
            let args: Vec<Id> = node.inputs().iter().map(|a| self.word(*a)).collect();
            self.new.add(node.op, &args, node.width)
        };
        self.words.insert(id, new);
        new
    }

    /// Baut aus einzelnen Bits, das niedrigste zuerst, einen Wert.
    fn group(&mut self, lits: &[Lit]) -> Id {
        if let [only] = lits {
            return self.single(*only);
        }
        if let Some(id) = self.groups.get(lits) {
            return *id;
        }
        let id = self
            .plain(lits)
            .or_else(|| self.adder(lits))
            .or_else(|| self.choice(lits))
            .or_else(|| self.uniform(lits))
            .unwrap_or_else(|| self.runs(lits));
        self.groups.insert(lits.to_vec(), id);
        for (index, lit) in lits.iter().enumerate() {
            if let Bit::Of(node, _) = lit.bit
                && self.old.width(node) == 1
            {
                self.members.entry(lit.bit).or_insert((id, index as u32, lit.neg));
            }
        }
        id
    }

    /// Feste Werte, zusammenhängende Stücke eines Werts und Wiederholungen.
    fn plain(&mut self, lits: &[Lit]) -> Option<Id> {
        let width = lits.len() as u32;
        let flips = lits.iter().enumerate().fold(0u64, |all, (i, l)| all | u64::from(l.neg) << i);
        if lits.iter().all(|l| l.bit == Bit::Const) {
            return Some(self.new.constant(flips, width));
        }
        if lits.iter().all(|l| *l == lits[0]) {
            let one = self.single(lits[0]);
            return Some(self.new.add(Op::Sext, &[one], width));
        }
        let source = |bit: Bit| match bit {
            Bit::Of(id, index) if self.old.width(id) > 1 => Some((id, index)),
            _ => None,
        };
        let steps = |first: (Id, u32), i: usize, at: Option<(Id, u32)>| at == Some((first.0, first.1 + i as u32));
        if let Some(first) = source(lits[0].bit)
            && lits.iter().enumerate().all(|(i, l)| steps(first, i, source(l.bit)))
        {
            let word = self.word(first.0);
            let part = self.new.slice(word, first.1, width);
            return Some(self.flip(part, flips));
        }
        let (word, start, _) = *self.members.get(&lits[0].bit)?;
        let mut flips = 0;
        for (i, lit) in lits.iter().enumerate() {
            let (id, index, neg) = *self.members.get(&lit.bit)?;
            if id != word || index != start + i as u32 {
                return None;
            }
            flips |= u64::from(neg != lit.neg) << i;
        }
        let part = self.new.slice(word, start, width);
        Some(self.flip(part, flips))
    }

    fn flip(&mut self, id: Id, flips: u64) -> Id {
        let width = self.new.width(id);
        let mask = self.new.constant(flips, width);
        self.new.add(Op::Xor, &[id, mask], width)
    }

    // ---------------------------------------------------------------- Muster auf Bussen

    /// Alle Bits werden von derselben Leitung zwischen zwei Werten umgeschaltet.
    fn choice(&mut self, lits: &[Lit]) -> Option<Id> {
        let first = self.choices(lits[0]);
        let views: Vec<Vec<(Lit, Lit, Lit)>> = lits.iter().map(|l| self.choices(*l)).collect();
        for (cond, ..) in first {
            let picked: Option<Vec<(Lit, Lit)>> =
                views.iter().map(|v| v.iter().find(|c| c.0 == cond).map(|c| (c.1, c.2))).collect();
            if let Some(picked) = picked {
                let (yes, no): (Vec<Lit>, Vec<Lit>) = picked.into_iter().unzip();
                // Der Fall „bleibt wie es ist“ zuerst: Verschiebungen erkennen darin ihre Quelle.
                let no = self.group(&no);
                let yes = self.group(&yes);
                let cond = self.single(cond);
                return Some(self.new.add(Op::Mux, &[cond, yes, no], lits.len() as u32));
            }
        }
        None
    }

    /// Mögliche Lesarten eines Bits als „wenn, dann, sonst“.
    fn choices(&self, lit: Lit) -> Vec<(Lit, Lit, Lit)> {
        match self.view(lit) {
            View::Mux(cond, yes, no) => vec![(cond, yes, no)],
            View::Or(left, right) => {
                let (View::And(a, b), View::And(c, d)) = (self.view(left), self.view(right)) else { return Vec::new() };
                let mut found = Vec::new();
                for (s, t) in [(a, b), (b, a)] {
                    for (r, f) in [(c, d), (d, c)] {
                        if s == !r {
                            found.push((s, t, f));
                            found.push((r, f, t));
                        }
                    }
                }
                found
            }
            _ => Vec::new(),
        }
    }

    /// Alle Bits entstehen durch dieselbe Verknüpfung.
    fn uniform(&mut self, lits: &[Lit]) -> Option<Id> {
        let mut left: Vec<Lit> = Vec::with_capacity(lits.len());
        let mut right: Vec<Lit> = Vec::with_capacity(lits.len());
        let mut common = None;
        for lit in lits {
            let (op, mut a, mut b) = match self.view(*lit) {
                View::And(a, b) => (Op::And, a, b),
                View::Or(a, b) => (Op::Or, a, b),
                View::Xor(a, b) => (Op::Xor, a, b),
                View::Mux(..) | View::Leaf => return None,
            };
            if *common.get_or_insert(op) != op {
                return None;
            }
            if let (Some(l), Some(r)) = (left.last(), right.last()) {
                let straight = follows(*l, a) + follows(*r, b);
                let crossed = follows(*l, b) + follows(*r, a);
                if crossed > straight {
                    std::mem::swap(&mut a, &mut b);
                }
            }
            left.push(a);
            right.push(b);
        }
        let (left, right) = (self.group(&left), self.group(&right));
        Some(self.new.add(common?, &[left, right], lits.len() as u32))
    }

    /// Übertragskette: Jede Stelle addiert den Übertrag der vorigen.
    fn adder(&mut self, lits: &[Lit]) -> Option<Id> {
        let View::Xor(x, y) = self.view(lits[0]) else { return None };
        // Unterste Stelle: Halbaddierer oder Volladdierer mit Übertrag von außen.
        let mut starts = vec![(x, y, lits[0], ZERO)];
        for (half, carry) in [(x, y), (y, x)] {
            if let View::Xor(a, b) = self.view(half) {
                starts.push((a, b, half, carry));
            }
        }
        starts.into_iter().find_map(|start| self.adder_from(lits, start))
    }

    fn adder_from(&mut self, lits: &[Lit], start: (Lit, Lit, Lit, Lit)) -> Option<Id> {
        let (mut a, mut b) = (vec![start.0], vec![start.1]);
        let (mut half, mut carry) = (start.2, start.3);
        for lit in &lits[1..] {
            let View::Xor(x, y) = self.view(*lit) else { return None };
            let last = (a[a.len() - 1], b[b.len() - 1]);
            let next = [(x, y), (y, x)].into_iter().find(|(_, c)| self.is_carry(*c, last.0, last.1, half, carry))?;
            let View::Xor(mut p, mut q) = self.view(next.0) else { return None };
            if follows(last.0, q) + follows(last.1, p) > follows(last.0, p) + follows(last.1, q) {
                std::mem::swap(&mut p, &mut q);
            }
            a.push(p);
            b.push(q);
            (half, carry) = next;
        }
        let width = lits.len() as u32;
        let words = (self.group(&a), self.group(&b));
        let top = AdderTop { a: a[a.len() - 1], b: b[b.len() - 1], half, carry, words, first_carry: start.3, width };
        self.adders.insert(pair(top.a, top.b), top);
        Some(self.sum(&top, width))
    }

    /// Rechnet einen erkannten Addierer in der gewünschten Breite aus.
    fn sum(&mut self, adder: &AdderTop, width: u32) -> Id {
        let a = self.new.widen(adder.words.0, width);
        if width == adder.width && adder.first_carry == ONE {
            // a + ~b + 1 ist a - b
            for (x, y) in [adder.words, (adder.words.1, adder.words.0)] {
                let flipped = self.new.not(y);
                if self.new.node(y).op == Op::Not {
                    return self.new.add(Op::Sub, &[x, flipped], width);
                }
            }
        }
        let b = self.new.widen(adder.words.1, width);
        let sum = self.new.add(Op::Add, &[a, b], width);
        let carry = self.single(adder.first_carry);
        let carry = self.new.widen(carry, width);
        self.new.add(Op::Add, &[sum, carry], width)
    }

    /// Ist `lit` der Übertrag aus `a + b + carry`?
    fn is_carry(&self, lit: Lit, a: Lit, b: Lit, half: Lit, carry: Lit) -> bool {
        let mut terms = Vec::new();
        self.or_terms(lit, 3, &mut terms);
        let is = |term: &Term, x: Lit, y: Lit| match *term {
            Term::Pair(p, q) => pair(p, q) == pair(x, y),
            Term::Single(z) => x == ONE && y == z || y == ONE && x == z,
        };
        // Verlangt genau diese Paare: keines fehlt, keines ist zu viel.
        let exactly = |pairs: &[(Lit, Lit)]| {
            let mut real = pairs.iter().filter(|(x, y)| *x != ZERO && *y != ZERO);
            real.clone().all(|(x, y)| terms.iter().any(|t| is(t, *x, *y)))
                && terms.iter().all(|t| real.clone().any(|(x, y)| is(t, *x, *y)))
                && (real.next().is_some() || lit == ZERO)
        };
        let either = terms.iter().find_map(|t| match *t {
            Term::Pair(x, y) => [(x, y), (y, x)]
                .into_iter()
                .find(|(or, c)| *c == carry && matches!(self.view(*or), View::Or(p, q) if pair(p, q) == pair(a, b))),
            Term::Single(_) => None,
        });
        exactly(&[(a, b), (half, carry)])
            || exactly(&[(a, b), (a, carry), (b, carry)])
            || either.is_some_and(|(or, _)| exactly(&[(a, b), (or, carry)]))
    }

    fn or_terms(&self, lit: Lit, limit: usize, terms: &mut Vec<Term>) {
        match self.view(lit) {
            View::Or(a, b) if terms.len() < limit => {
                self.or_terms(a, limit, terms);
                self.or_terms(b, limit, terms);
            }
            View::And(ZERO, _) | View::And(_, ZERO) => {}
            View::And(ONE, other) | View::And(other, ONE) => terms.push(Term::Single(other)),
            View::And(a, b) => terms.push(Term::Pair(a, b)),
            _ if lit == ZERO => {}
            _ => terms.push(Term::Single(lit)),
        }
    }

    /// Zerlegt in Stücke, die jedes für sich ein Muster haben.
    fn runs(&mut self, lits: &[Lit]) -> Id {
        let kind = |view: View| match view {
            View::And(..) => 1,
            View::Or(..) => 2,
            View::Xor(..) => 3,
            View::Mux(..) => 4,
            View::Leaf => 0,
        };
        // Abstand zum vorigen Bit: 1 für das nächste Bit desselben Werts, 0 für dasselbe Bit noch einmal.
        let step = |o: &Self, a: Lit, b: Lit| {
            let member = |l: Lit| o.members.get(&l.bit).map(|m| (m.0, m.1));
            match (a.bit, b.bit) {
                (Bit::Const, Bit::Const) => Some(1),
                _ if a == b => Some(0),
                _ if follows(a, b) > 0 => Some(1),
                _ => match (member(a), member(b)) {
                    (Some(x), Some(y)) if x.0 == y.0 && x.1 + 1 == y.1 => Some(1),
                    _ => None,
                },
            }
        };
        // Erst nach zusammenhängenden Quellen trennen, sonst nach gleicher Verknüpfung.
        let mut parts: Vec<Vec<Lit>> = Vec::new();
        let mut pace = None;
        for lit in lits {
            let next = parts.last().and_then(|part| step(self, part[part.len() - 1], *lit));
            match parts.last_mut() {
                Some(part) if next.is_some() && (part.len() == 1 || next == pace) => {
                    part.push(*lit);
                    pace = next;
                }
                _ => {
                    parts.push(vec![*lit]);
                    pace = None;
                }
            }
        }
        let mut merged: Vec<(u8, Vec<Lit>)> = Vec::new();
        for part in parts {
            let own = if part.len() == 1 { kind(self.view(part[0])) } else { 0 };
            match merged.last_mut() {
                Some((last, all)) if own != 0 && *last == own => all.extend(part),
                _ => merged.push((own, part)),
            }
        }
        if merged.len() == 1 {
            // Kein Muster gefunden: Bit für Bit zusammensetzen.
            merged = lits.iter().map(|l| (0, vec![*l])).collect();
        }
        let mut result = None;
        for (_, part) in merged {
            let id = self.group(&part);
            result = Some(match result {
                None => id,
                Some(below) => {
                    let width = self.new.width(id) + self.new.width(below);
                    self.new.add(Op::Concat, &[id, below], width)
                }
            });
        }
        // `lits` ist nie leer, darum gibt es immer ein Ergebnis.
        result.unwrap_or(0)
    }

    // ---------------------------------------------------------------- Einzelne Bits

    fn single(&mut self, lit: Lit) -> Id {
        let Bit::Of(id, index) = lit.bit else { return self.new.constant(u64::from(lit.neg), 1) };
        let (value, neg) = if self.old.width(id) > 1 {
            let word = self.word(id);
            (self.new.slice(word, index, 1), lit.neg)
        } else if let Some(&(word, index, neg)) = self.members.get(&lit.bit) {
            (self.new.slice(word, index, 1), neg != lit.neg)
        } else {
            (self.single_node(id), lit.neg)
        };
        if neg { self.new.not(value) } else { value }
    }

    fn single_node(&mut self, id: Id) -> Id {
        if let Some(new) = self.singles.get(&id) {
            return *new;
        }
        let lit = Lit { bit: Bit::Of(id, 0), neg: false };
        let new = match self.view(lit) {
            View::Leaf if self.gathers_bits(id) => {
                let node = *self.old.node(id);
                let is_any = node.op == Op::Any;
                let lits = (0..self.old.width(node.args[0])).map(|i| self.lit(node.args[0], i));
                let all = lits.map(|l| if is_any { !l } else { l }).collect();
                let all = self.conjunction(all);
                if is_any { self.new.not(all) } else { all }
            }
            View::Leaf => {
                let node = *self.old.node(id);
                let args: Vec<Id> = node.inputs().iter().map(|a| self.word(*a)).collect();
                self.new.add(node.op, &args, 1)
            }
            View::Mux(cond, yes, no) => {
                let args = [self.single(cond), self.single(yes), self.single(no)];
                self.new.add(Op::Mux, &args, 1)
            }
            View::Xor(a, b) => {
                let args = [self.single(a), self.single(b)];
                self.new.add(Op::Xor, &args, 1)
            }
            View::And(..) => self.tree(lit),
            View::Or(..) => {
                if let Some(carry) = self.carry_out(lit) {
                    carry
                } else if let Some((cond, yes, no)) = self.choices(lit).first().copied() {
                    let args = [self.single(cond), self.single(yes), self.single(no)];
                    self.new.add(Op::Mux, &args, 1)
                } else {
                    // a | b ist ~(~a & ~b), so gibt es nur eine Baumart.
                    let inverse = self.tree(!lit);
                    self.new.not(inverse)
                }
            }
        };
        self.singles.insert(id, new);
        new
    }

    /// Übertrag eines schon erkannten Addierers.
    fn carry_out(&mut self, lit: Lit) -> Option<Id> {
        let mut terms = Vec::new();
        self.or_terms(lit, 3, &mut terms);
        let top = terms.iter().find_map(|t| match t {
            Term::Pair(x, y) => self.adders.get(&pair(*x, *y)).copied(),
            Term::Single(_) => None,
        })?;
        if top.width >= 64 || !self.is_carry(lit, top.a, top.b, top.half, top.carry) {
            return None;
        }
        let sum = self.sum(&top, top.width + 1);
        Some(self.new.slice(sum, top.width, 1))
    }

    fn tree(&mut self, lit: Lit) -> Id {
        let mut leaves = Vec::new();
        self.and_leaves(lit, &mut leaves);
        self.conjunction(leaves)
    }

    /// UND über viele Bits. Bits aus demselben Wert werden zu einem Vergleich.
    fn conjunction(&mut self, mut leaves: Vec<Lit>) -> Id {
        if leaves.contains(&ZERO) || leaves.iter().any(|l| leaves.contains(&!*l)) {
            return self.new.constant(0, 1);
        }
        leaves.retain(|l| *l != ONE);
        leaves.sort();
        leaves.dedup();
        // Wert, Maske, verlangte Bits
        let mut compares: Vec<(Id, u64, u64)> = Vec::new();
        let mut rest = Vec::new();
        for leaf in leaves {
            let place = match leaf.bit {
                Bit::Of(id, index) if self.old.width(id) > 1 => Some((self.word(id), index, false)),
                bit => self.members.get(&bit).copied(),
            };
            let Some((word, index, neg)) = place else {
                rest.push(leaf);
                continue;
            };
            let wanted = u64::from(neg == leaf.neg) << index;
            match compares.iter_mut().find(|c| c.0 == word) {
                Some(found) => {
                    found.1 |= 1 << index;
                    found.2 |= wanted;
                }
                None => compares.push((word, 1 << index, wanted)),
            }
        }
        let mut result = self.new.constant(1, 1);
        for (word, bits, wanted) in compares {
            let hit = self.compare(word, bits, wanted);
            result = self.new.add(Op::And, &[result, hit], 1);
        }
        let same_kind = rest.len() >= 4
            && rest
                .iter()
                .all(|l| std::mem::discriminant(&self.view(*l)) == std::mem::discriminant(&self.view(rest[0])))
            && self.view(rest[0]) != View::Leaf;
        if same_kind && rest.len() <= 64 {
            let word = self.group(&rest);
            let all = self.new.add(Op::All, &[word], 1);
            return self.new.add(Op::And, &[result, all], 1);
        }
        for leaf in rest {
            let one = self.single(leaf);
            result = self.new.add(Op::And, &[result, one], 1);
        }
        result
    }

    fn compare(&mut self, word: Id, bits: u64, wanted: u64) -> Id {
        let width = self.new.width(word);
        let low = bits.trailing_zeros();
        let count = bits.count_ones();
        if bits >> low == mask(count) {
            let part = self.new.slice(word, low, count);
            let value = self.new.constant(wanted >> low, count);
            return self.new.add(Op::Eq, &[part, value], 1);
        }
        let keep = self.new.constant(bits, width);
        let part = self.new.add(Op::And, &[word, keep], width);
        let value = self.new.constant(wanted, width);
        self.new.add(Op::Eq, &[part, value], 1)
    }

    fn and_leaves(&self, lit: Lit, leaves: &mut Vec<Lit>) {
        match self.view(lit) {
            View::And(a, b) if leaves.len() < MAX_LEAVES && self.is_single(lit) => {
                self.and_leaves(a, leaves);
                self.and_leaves(b, leaves);
            }
            _ => leaves.push(lit),
        }
    }

    /// Fragt `any` oder `all` nach Bits, die erst dafür zusammengestellt wurden?
    fn gathers_bits(&self, id: Id) -> bool {
        let node = self.old.node(id);
        matches!(node.op, Op::Any | Op::All) && self.old.node(node.args[0]).op == Op::Concat
    }

    fn is_single(&self, lit: Lit) -> bool {
        matches!(lit.bit, Bit::Of(id, _) if self.old.width(id) == 1)
    }
}

/// Ist `next` die Fortsetzung von `last`, also das nächste Bit desselben Werts oder dasselbe Bit?
fn follows(last: Lit, next: Lit) -> u8 {
    let continues = match (last.bit, next.bit) {
        (Bit::Of(a, i), Bit::Of(b, j)) => a == b && (j == i + 1 || j == i),
        (Bit::Const, Bit::Const) => true,
        _ => false,
    };
    u8::from(continues && last.neg == next.neg)
}

fn pair(a: Lit, b: Lit) -> (Lit, Lit) {
    if a <= b { (a, b) } else { (b, a) }
}
