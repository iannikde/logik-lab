//! Beweist, dass ein selbst gebauter Chip dasselbe tut wie ein Maschinenbefehl, und ersetzt ihn.
//!
//! Verglichen werden Entscheidungsdiagramme. Das ist kein Ausprobieren: Gleiches Diagramm heißt gleiche
//! Funktion für alle Eingaben, auch bei 64 Bit.

use std::collections::{HashMap, HashSet};

use crate::bdd::{Bdd, FALSE, Manager, TRUE, TooBig};
use crate::design::{Design, Inst, InstId, Piece, SigKind};
use crate::netlist::{Id, NONE, Node, Op};

/// Größere Chips werden nicht als Ganzes geprüft, ihre Teile schon.
const MAX_INPUT_BITS: u32 = 140;
const MAX_CHIP_NODES: u32 = 4_000;

/// Bits eines Werts, das niedrigste zuerst.
type Word = Vec<Bdd>;

enum Stop {
    TooBig,
    /// Register, Speicher oder eine Schleife: Der Chip rechnet nicht nur.
    NotPure,
}

impl From<TooBig> for Stop {
    fn from(_: TooBig) -> Self {
        Stop::TooBig
    }
}

type Res<T> = Result<T, Stop>;

/// Formel aus Eingängen, die einen Ausgang ersetzt.
#[derive(Clone, Debug)]
enum Formula {
    Input(usize),
    Const(u64, u32),
    Op(Op, u32, Vec<Formula>),
}

impl Formula {
    fn op(op: Op, width: u32, args: &[&Formula]) -> Self {
        Formula::Op(op, width, args.iter().map(|f| (*f).clone()).collect())
    }

    fn width(&self, widths: &[u32]) -> u32 {
        match self {
            Formula::Input(index) => widths[*index],
            Formula::Const(_, width) | Formula::Op(_, width, _) => *width,
        }
    }
}

/// Name, Datei und Parameter: Damit ist ein Chip eindeutig.
type ChipKey = (String, u32, Vec<(String, i64)>);

/// Ersetzt bewiesene Chips in der Schaltung. Liefert, wie oft welcher Chip ersetzt wurde.
pub fn replace_known_chips(design: &mut Design) -> Vec<(String, u32)> {
    let sizes = sizes(design);
    let mut known: HashMap<ChipKey, Vec<Option<Formula>>> = HashMap::new();
    let mut replaced: Vec<(String, u32)> = Vec::new();
    let mut covered = vec![false; design.insts.len()];
    // Eltern stehen immer vor ihren Kindern.
    for id in 0..design.insts.len() {
        let inst = design.insts[id].clone();
        if inst.parent.is_some_and(|p| covered[p as usize]) {
            covered[id] = true;
            continue;
        }
        if inst.parent.is_none() || !(2..=MAX_CHIP_NODES).contains(&sizes[id]) {
            continue;
        }
        let key = (inst.chip.clone(), inst.file, inst.params.clone());
        let formulas = known.entry(key).or_insert_with(|| find_formulas(design, id as InstId, &inst)).clone();
        let mut all = !formulas.is_empty();
        for (port, formula) in inst.outputs.iter().zip(&formulas) {
            let Some(formula) = formula else {
                all = false;
                continue;
            };
            let node = build(design, id as InstId, &inst, formula);
            design.sigs[port.sig as usize].pieces = vec![Piece { low: 0, width: port.width, id: node }];
        }
        covered[id] = all;
        if formulas.iter().any(Option::is_some) {
            match replaced.iter_mut().find(|(name, _)| *name == inst.chip) {
                Some((_, count)) => *count += 1,
                None => replaced.push((inst.chip.clone(), 1)),
            }
        }
    }
    replaced
}

/// Zahl der Bauteile je Chip, mit allem, was darin steckt.
fn sizes(design: &Design) -> Vec<u32> {
    let mut sizes = vec![0u32; design.insts.len()];
    for (node, (inst, _)) in design.nodes.iter().zip(&design.origins) {
        let is_part = node.op.arity() > 0 && !node.op.is_wiring();
        sizes[*inst as usize] += u32::from(is_part);
    }
    for id in (1..design.insts.len()).rev() {
        if let Some(parent) = design.insts[id].parent {
            sizes[parent as usize] += sizes[id];
        }
    }
    sizes
}

fn build(design: &mut Design, inst: InstId, chip: &Inst, formula: &Formula) -> Id {
    let widths: Vec<u32> = chip.inputs.iter().map(|p| p.width).collect();
    let (op, args, width) = match formula {
        Formula::Input(index) => (Op::Sig(chip.inputs[*index].sig), Vec::new(), widths[*index]),
        Formula::Const(value, width) => (Op::Const(*value), Vec::new(), *width),
        Formula::Op(op, width, args) => {
            (*op, args.iter().map(|a| build(design, inst, chip, a)).collect::<Vec<_>>(), *width)
        }
    };
    let mut all = [NONE; 3];
    all[..args.len()].copy_from_slice(&args);
    design.nodes.push(Node { op, args: all, width });
    design.origins.push((inst, chip.span));
    design.nodes.len() as Id - 1
}

fn find_formulas(design: &Design, id: InstId, inst: &Inst) -> Vec<Option<Formula>> {
    let total: u32 = inst.inputs.iter().map(|p| p.width).sum();
    if total == 0 || total > MAX_INPUT_BITS || inst.outputs.is_empty() {
        return Vec::new();
    }
    let mut prover = Prover::new(design, id, inst);
    let mut formulas = Vec::new();
    for port in &inst.outputs {
        let found = prover.port(port.sig).and_then(|word| prover.search(&word));
        match found {
            Ok(formula) => formulas.push(formula),
            Err(Stop::TooBig) => formulas.push(None),
            Err(Stop::NotPure) => return Vec::new(),
        }
    }
    formulas
}

struct Prover<'d> {
    design: &'d Design,
    inst: InstId,
    m: Manager,
    widths: Vec<u32>,
    inputs: Vec<Word>,
    input_sigs: HashMap<u32, usize>,
    memo: HashMap<Id, Word>,
    busy: HashSet<Id>,
}

impl<'d> Prover<'d> {
    fn new(design: &'d Design, inst: InstId, chip: &Inst) -> Self {
        let mut m = Manager::default();
        let widths: Vec<u32> = chip.inputs.iter().map(|p| p.width).collect();
        let widest = widths.iter().copied().max().unwrap_or(0);
        // Steuerleitungen zuerst, breite Eingänge Bit für Bit abwechselnd. So bleiben Addierer klein.
        let narrow: u32 = widths.iter().filter(|w| **w < widest).sum();
        let wide = widths.iter().filter(|w| **w == widest).count() as u32;
        let (mut next_narrow, mut next_wide) = (0, 0);
        let inputs = widths
            .iter()
            .map(|&width| {
                let (start, step) = if width < widest {
                    next_narrow += width;
                    (next_narrow - width, 1)
                } else {
                    next_wide += 1;
                    (narrow + next_wide - 1, wide)
                };
                // 140 Variablen passen immer in das Diagramm.
                (0..width).map(|bit| m.var(start + bit * step).unwrap_or(FALSE)).collect()
            })
            .collect();
        let input_sigs = chip.inputs.iter().enumerate().map(|(index, port)| (port.sig, index)).collect();
        Self { design, inst, m, widths, inputs, input_sigs, memo: HashMap::new(), busy: HashSet::new() }
    }

    fn port(&mut self, sig: u32) -> Res<Word> {
        let width = self.design.sigs[sig as usize].width;
        self.signal(sig, 0, width)
    }

    /// Ein Ausschnitt einer Leitung. Nur so sind Übertragsketten auf einem Bus keine Schleife.
    fn signal(&mut self, sig: u32, low: u32, width: u32) -> Res<Word> {
        if let Some(index) = self.input_sigs.get(&sig) {
            return Ok(self.inputs[*index][low as usize..][..width as usize].to_vec());
        }
        let design = self.design;
        let sig = &design.sigs[sig as usize];
        let inside =
            std::iter::successors(Some(sig.inst), |i| design.insts[*i as usize].parent).any(|i| i == self.inst);
        if !inside || matches!(sig.kind, SigKind::Reg(_) | SigKind::Next) {
            return Err(Stop::NotPure);
        }
        let mut word = vec![FALSE; width as usize];
        for piece in sig.pieces.iter().filter(|p| p.low < low + width && low < p.low + p.width) {
            let from = low.max(piece.low);
            let to = (low + width).min(piece.low + piece.width);
            let part = self.part(piece.id, from - piece.low, to - from)?;
            word[(from - low) as usize..][..part.len()].copy_from_slice(&part);
        }
        Ok(word)
    }

    fn part(&mut self, id: Id, low: u32, width: u32) -> Res<Word> {
        let node = &self.design.nodes[id as usize];
        match node.op {
            Op::Sig(sig) => self.signal(sig, low, width),
            Op::Slice(from) => self.part(node.args[0], from + low, width),
            Op::Concat => {
                let split = self.design.nodes[node.args[1] as usize].width;
                let deep = (low + width).min(split).saturating_sub(low);
                let mut word = if deep > 0 { self.part(node.args[1], low, deep)? } else { Vec::new() };
                if deep < width {
                    word.extend(self.part(node.args[0], (low + deep) - split, width - deep)?);
                }
                Ok(word)
            }
            _ => Ok(self.node(id)?[low as usize..][..width as usize].to_vec()),
        }
    }

    fn node(&mut self, id: Id) -> Res<Word> {
        if let Some(word) = self.memo.get(&id) {
            return Ok(word.clone());
        }
        if !self.busy.insert(id) {
            return Err(Stop::NotPure);
        }
        let design = self.design;
        let node = &design.nodes[id as usize];
        if matches!(node.op, Op::Input(_) | Op::Reg(_) | Op::Read(_)) {
            return Err(Stop::NotPure);
        }
        let mut args = Vec::with_capacity(3);
        for arg in node.inputs() {
            args.push(self.part(*arg, 0, design.nodes[*arg as usize].width)?);
        }
        let word = self.apply(node.op, node.width, &args)?;
        self.busy.remove(&id);
        self.memo.insert(id, word.clone());
        Ok(word)
    }

    /// Rechnet ein Bauteil auf Diagrammen aus. Muss zu [`crate::netlist::eval`] passen.
    fn apply(&mut self, op: Op, width: u32, args: &[Word]) -> Res<Word> {
        let width = width as usize;
        let bit = |b: Bdd| vec![b];
        Ok(match op {
            Op::Const(value) => (0..width).map(|i| if value >> i & 1 == 1 { TRUE } else { FALSE }).collect(),
            Op::Not => self.map(&args[0], Manager::not)?,
            Op::And => self.zip(&args[0], &args[1], Manager::and)?,
            Op::Or => self.zip(&args[0], &args[1], Manager::or)?,
            Op::Xor => self.zip(&args[0], &args[1], Manager::xor)?,
            Op::Nand | Op::Nor | Op::Xnor => {
                let inner = match op {
                    Op::Nand => Op::And,
                    Op::Nor => Op::Or,
                    _ => Op::Xor,
                };
                let word = self.apply(inner, width as u32, args)?;
                self.map(&word, Manager::not)?
            }
            Op::Add => self.add(&args[0], &args[1], FALSE)?.0,
            Op::Sub => {
                let flipped = self.map(&args[1], Manager::not)?;
                self.add(&args[0], &flipped, TRUE)?.0
            }
            Op::Mux => {
                let cond = args[0][0];
                self.zip(&args[1], &args[2], |m, a, b| m.ite(cond, a, b))?
            }
            Op::Slice(low) => args[0][low as usize..][..width].to_vec(),
            Op::Concat => args[1].iter().chain(&args[0]).copied().collect(),
            Op::Sext => {
                let top = args[0].last().copied().unwrap_or(FALSE);
                (0..width).map(|i| args[0].get(i).copied().unwrap_or(top)).collect()
            }
            Op::Any => bit(self.any(&args[0])?),
            Op::All => {
                let mut all = TRUE;
                for b in &args[0] {
                    all = self.m.and(all, *b)?;
                }
                bit(all)
            }
            Op::Parity => {
                let mut odd = FALSE;
                for b in &args[0] {
                    odd = self.m.xor(odd, *b)?;
                }
                bit(odd)
            }
            Op::Eq | Op::Ne => {
                let differ = self.zip(&args[0], &args[1], Manager::xor)?;
                let differ = self.any(&differ)?;
                bit(if op == Op::Ne { differ } else { self.m.not(differ)? })
            }
            Op::Lt => bit(self.less(&args[0], &args[1])?),
            Op::Le => {
                let greater = self.less(&args[1], &args[0])?;
                bit(self.m.not(greater)?)
            }
            Op::LtS => {
                // Mit gedrehtem Vorzeichen ist es ein Vergleich ohne Vorzeichen.
                let mut sides = [args[0].clone(), args[1].clone()];
                for side in &mut sides {
                    if let Some(top) = side.last_mut() {
                        *top = self.m.not(*top)?;
                    }
                }
                bit(self.less(&sides[0], &sides[1])?)
            }
            Op::Shl | Op::Shr | Op::Sar => self.shift(op, &args[0], &args[1])?,
            Op::Mul => return Err(Stop::TooBig),
            Op::Input(_) | Op::Reg(_) | Op::Sig(_) | Op::Read(_) => return Err(Stop::NotPure),
        })
    }

    fn map(&mut self, a: &[Bdd], f: impl Fn(&mut Manager, Bdd) -> Result<Bdd, TooBig>) -> Res<Word> {
        a.iter().map(|x| f(&mut self.m, *x).map_err(Stop::from)).collect()
    }

    fn zip(&mut self, a: &[Bdd], b: &[Bdd], f: impl Fn(&mut Manager, Bdd, Bdd) -> Result<Bdd, TooBig>) -> Res<Word> {
        a.iter().zip(b).map(|(x, y)| f(&mut self.m, *x, *y).map_err(Stop::from)).collect()
    }

    fn any(&mut self, a: &[Bdd]) -> Res<Bdd> {
        a.iter().try_fold(FALSE, |all, b| self.m.or(all, *b).map_err(Stop::from))
    }

    /// Summe und Übertrag.
    fn add(&mut self, a: &[Bdd], b: &[Bdd], carry: Bdd) -> Res<(Word, Bdd)> {
        let mut carry = carry;
        let mut sum = Vec::with_capacity(a.len());
        for (x, y) in a.iter().zip(b) {
            let half = self.m.xor(*x, *y)?;
            sum.push(self.m.xor(half, carry)?);
            carry = self.m.ite(half, carry, *x)?;
        }
        Ok((sum, carry))
    }

    fn less(&mut self, a: &[Bdd], b: &[Bdd]) -> Res<Bdd> {
        let flipped = self.map(b, Manager::not)?;
        let (_, no_borrow) = self.add(a, &flipped, TRUE)?;
        Ok(self.m.not(no_borrow)?)
    }

    fn shift(&mut self, op: Op, value: &[Bdd], by: &[Bdd]) -> Res<Word> {
        let fill = if op == Op::Sar { value.last().copied().unwrap_or(FALSE) } else { FALSE };
        let mut word = value.to_vec();
        for (stage, cond) in by.iter().enumerate() {
            let distance = if stage < 7 { 1usize << stage } else { 128 };
            let moved: Word = (0..word.len())
                .map(|i| match op {
                    Op::Shl => i.checked_sub(distance).map_or(FALSE, |from| word[from]),
                    _ => word.get(i + distance).copied().unwrap_or(fill),
                })
                .collect();
            word = self.zip(&moved, &word, |m, a, b| m.ite(*cond, a, b))?;
        }
        Ok(word)
    }

    fn formula(&mut self, formula: &Formula) -> Res<Word> {
        match formula {
            Formula::Input(index) => Ok(self.inputs[*index].clone()),
            Formula::Const(value, width) => self.apply(Op::Const(*value), *width, &[]),
            Formula::Op(op, width, args) => {
                let args = args.iter().map(|a| self.formula(a)).collect::<Res<Vec<_>>>()?;
                self.apply(*op, *width, &args)
            }
        }
    }

    /// Sucht eine Formel, die für alle Eingaben dasselbe liefert.
    fn search(&mut self, wanted: &Word) -> Res<Option<Formula>> {
        for candidate in self.candidates(wanted.len() as u32) {
            if self.formula(&candidate)? == *wanted {
                return Ok(Some(candidate));
            }
        }
        Ok(None)
    }

    fn candidates(&self, width: u32) -> Vec<Formula> {
        use Formula as F;
        let mut found = vec![F::Const(0, width), F::Const(u64::MAX >> (64 - width), width)];
        let ports: Vec<F> = (0..self.widths.len()).map(F::Input).collect();
        let of_width = |w: u32| ports.iter().filter(|p| p.width(&self.widths) == w).collect::<Vec<_>>();
        let same = of_width(width);
        let single = of_width(1);
        let one = F::Const(1, width);
        for a in &same {
            found.push((*a).clone());
            found.push(F::op(Op::Not, width, &[a]));
            if width > 1 {
                found.extend([Op::Add, Op::Sub].map(|op| F::op(op, width, &[a, &one])));
                found.push(F::op(Op::Sub, width, &[&F::Const(0, width), a]));
            }
            for (index, amount) in ports.iter().enumerate() {
                if width > 1 && self.widths[index] <= 7 && self.widths[index] < width {
                    found.extend([Op::Shl, Op::Shr, Op::Sar].map(|op| F::op(op, width, &[a, amount])));
                }
            }
        }
        for (i, a) in same.iter().enumerate() {
            for (j, b) in same.iter().enumerate() {
                if i < j {
                    let ops = [Op::And, Op::Or, Op::Xor, Op::Nand, Op::Nor, Op::Xnor, Op::Add];
                    found.extend(ops.map(|op| F::op(op, width, &[a, b])));
                }
                if i == j {
                    continue;
                }
                found.push(F::op(Op::Sub, width, &[a, b]));
                for s in &single {
                    let distinct = !matches!((s, a, b), (F::Input(s), F::Input(a), F::Input(b)) if s == a || s == b);
                    if !distinct {
                        continue;
                    }
                    found.push(F::op(Op::Mux, width, &[s, a, b]));
                    if width > 1 {
                        found.push(F::op(
                            Op::Mux,
                            width,
                            &[s, &F::op(Op::Sub, width, &[a, b]), &F::op(Op::Add, width, &[a, b])],
                        ));
                    }
                    if i < j {
                        let carry = if width > 1 {
                            F::op(Op::Concat, width, &[&F::Const(0, width - 1), s])
                        } else {
                            (*s).clone()
                        };
                        let step = if width > 1 { Op::Add } else { Op::Xor };
                        found.push(F::op(step, width, &[&F::op(step, width, &[a, b]), &carry]));
                    }
                }
            }
        }
        if width == 1 {
            self.single_bit_candidates(&ports, &mut found);
        }
        found
    }

    /// Vergleiche und Überträge über breite Eingänge.
    fn single_bit_candidates(&self, ports: &[Formula], found: &mut Vec<Formula>) {
        use Formula as F;
        let single: Vec<&F> = ports.iter().filter(|p| p.width(&self.widths) == 1).collect();
        for (i, a) in ports.iter().enumerate() {
            let w = self.widths[i];
            if w > 1 {
                found.extend([Op::Any, Op::All, Op::Parity].map(|op| F::op(op, 1, &[a])));
                found.push(F::op(Op::Eq, 1, &[a, &F::Const(0, w)]));
            }
            for (j, b) in ports.iter().enumerate().filter(|(j, _)| self.widths[*j] == w && *j != i) {
                if i < j {
                    found.extend([Op::Eq, Op::Ne].map(|op| F::op(op, 1, &[a, b])));
                }
                found.extend([Op::Lt, Op::Le, Op::LtS].map(|op| F::op(op, 1, &[a, b])));
                if i > j || w >= 64 {
                    continue;
                }
                let wide = |f: &F| F::op(Op::Concat, w + 1, &[&F::Const(0, 1), f]);
                let sum = F::op(Op::Add, w + 1, &[&wide(a), &wide(b)]);
                found.push(F::op(Op::Slice(w), 1, &[&sum]));
                for s in single.iter().filter(|s| !matches!(s, F::Input(k) if *k == i || *k == j)) {
                    let carry = F::op(Op::Concat, w + 1, &[&F::Const(0, w), s]);
                    found.push(F::op(Op::Slice(w), 1, &[&F::op(Op::Add, w + 1, &[&sum, &carry])]));
                }
            }
        }
    }
}
