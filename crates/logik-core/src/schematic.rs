//! Zeichnet einen Chip als Schaltplan: Bauteile in Spalten von links nach rechts, Leitungen rechtwinklig.

use std::collections::HashMap;

use serde::Serialize;

use crate::design::{Design, InstId, Piece, SigId, SigKind};
use crate::diag::Span;
use crate::netlist::{Id, NONE, Op, mask};
use crate::route::{Net, Shape, place};

/// Mehr Bauteile sind auf einem Bild nicht mehr zu erkennen.
const MAX_BLOCKS: usize = 1_200;
const PIN_GAP: f32 = 20.0;
const TITLE: f32 = 26.0;
const LETTER: f32 = 7.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Input,
    Output,
    Gate,
    Chip,
    Device,
    Register,
    Memory,
    /// Fasst einzelne Leitungen zu einem Bus zusammen.
    Bundle,
}

#[derive(Clone, Debug, Serialize)]
pub struct Pin {
    pub name: String,
    pub width: u32,
    /// Höhe ab der Oberkante des Bauteils.
    pub y: f32,
    /// Fester Wert oder Ausschnitt eines Busses, der hier ankommt.
    pub note: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Block {
    pub kind: Kind,
    /// Kurzzeichen oder Name, der im Kasten steht.
    pub label: String,
    /// Bei Chips: welcher Chip es ist. Bei Gattern: der ausgeschriebene Name.
    pub detail: String,
    /// Kreis am Ausgang für die Verneinung.
    pub inverted: bool,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub span: Span,
    /// Hineinschauen in diesen eingesetzten Chip.
    pub inst: Option<InstId>,
    pub inputs: Vec<Pin>,
    pub outputs: Vec<Pin>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Wire {
    /// SVG-Pfad.
    pub path: String,
    pub dots: Vec<[f32; 2]>,
    pub width: u32,
    pub name: Option<String>,
    pub from: u32,
    pub to: Vec<u32>,
    /// Knoten in der Schaltung, der den Wert liefert.
    #[serde(skip)]
    pub source: Value,
}

/// Woher eine Leitung ihren Wert hat.
#[derive(Clone, Copy, Debug)]
pub enum Value {
    Node(Id),
    Sig(SigId),
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Schematic {
    pub blocks: Vec<Block>,
    pub wires: Vec<Wire>,
    pub width: f32,
    pub height: f32,
    pub too_big: bool,
}

pub fn draw(design: &Design, inst: InstId) -> Schematic {
    let mut b = Builder { design, inst, blocks: Vec::new(), known: HashMap::new(), nets: Vec::new(), todo: Vec::new() };
    b.collect();
    if b.blocks.len() > MAX_BLOCKS {
        return Schematic { too_big: true, ..Schematic::default() };
    }
    let shapes: Vec<Shape> = b.blocks.iter().map(shape).collect();
    let nets: Vec<Net> = b.nets.iter().map(|n| Net { from: n.from, to: n.to.clone() }).collect();
    let placed = place(&shapes, &nets);
    for (block, (x, y)) in b.blocks.iter_mut().zip(&placed.positions) {
        (block.x, block.y) = (*x, *y);
    }
    let wires = b.nets.into_iter().zip(placed.routes).map(|(net, route)| Wire {
        path: route.path,
        dots: route.dots,
        width: net.width,
        name: net.name,
        from: net.from.0 as u32,
        to: net.to.iter().map(|(block, _)| *block as u32).collect(),
        source: net.source,
    });
    Schematic { wires: wires.collect(), blocks: b.blocks, width: placed.width, height: placed.height, too_big: false }
}

fn shape(block: &Block) -> Shape {
    let column = match block.kind {
        Kind::Input => Some(false),
        Kind::Output => Some(true),
        _ => None,
    };
    Shape {
        w: block.w,
        h: block.h,
        inputs: block.inputs.iter().map(|p| p.y).collect(),
        outputs: block.outputs.iter().map(|p| p.y).collect(),
        at_end: column,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Input(usize),
    Node(Id),
    Child(InstId),
    Reg(u32),
    Mem(u32),
    Bundle(SigId),
}

/// Leitung von einem Ausgang zu allen Eingängen, die ihn benutzen.
struct Line {
    from: (usize, usize),
    to: Vec<(usize, usize)>,
    width: u32,
    name: Option<String>,
    source: Value,
}

/// Was an einem Eingang ankommt.
enum Origin {
    Const(u64),
    Pin { block: usize, pin: usize, low: u32, source: Value },
    Nothing,
}

struct Builder<'d> {
    design: &'d Design,
    inst: InstId,
    blocks: Vec<Block>,
    known: HashMap<Key, usize>,
    nets: Vec<Line>,
    /// Eingänge, deren Herkunft noch gesucht wird: Bauteil, Anschluss, Quelle.
    todo: Vec<(usize, usize, Value)>,
}

impl Builder<'_> {
    fn collect(&mut self) {
        let design = self.design;
        let inst = &design.insts[self.inst as usize];
        for (index, port) in inst.inputs.iter().enumerate() {
            let mut block = new_block(Kind::Input, &port.name, "", design.sigs[port.sig as usize].span);
            block.outputs.push(pin("", port.width));
            self.add(Key::Input(index), block);
        }
        for port in &inst.outputs {
            let mut block = new_block(Kind::Output, &port.name, "", design.sigs[port.sig as usize].span);
            block.inputs.push(pin("", port.width));
            finish(&mut block);
            self.blocks.push(block);
            self.todo.push((self.blocks.len() - 1, 0, Value::Sig(port.sig)));
        }
        for child in &inst.children {
            self.child(*child);
        }
        let own = self.inst;
        for (index, reg) in design.regs.iter().enumerate().filter(|(_, r)| r.inst == own) {
            let mut block = new_block(Kind::Register, &reg.name, "Register", reg.span);
            block.inputs.push(pin("neu", reg.width));
            block.outputs.push(pin("", reg.width));
            let id = self.add(Key::Reg(index as u32), block);
            self.todo.push((id, 0, Value::Sig(reg.next)));
        }
        for (index, mem) in design.mems.iter().enumerate().filter(|(_, m)| m.inst == own) {
            let detail = format!("{} × {} Bit", mem.depth, mem.width);
            let mut block = new_block(Kind::Memory, &mem.name, &detail, mem.span);
            let mut sources = Vec::new();
            for write in &mem.writes {
                for (name, id) in [("Adresse", write.addr), ("Wert", write.data), ("schreiben", write.enable)] {
                    block.inputs.push(pin(name, design.nodes[id as usize].width));
                    sources.push(id);
                }
            }
            let id = self.add(Key::Mem(index as u32), block);
            self.todo.extend(sources.into_iter().enumerate().map(|(slot, source)| (id, slot, Value::Node(source))));
        }
        while let Some((block, slot, source)) = self.todo.pop() {
            if self.blocks.len() > MAX_BLOCKS {
                return;
            }
            self.connect(block, slot, source);
        }
        self.blocks.iter_mut().for_each(finish);
    }

    fn add(&mut self, key: Key, mut block: Block) -> usize {
        finish(&mut block);
        self.blocks.push(block);
        self.known.insert(key, self.blocks.len() - 1);
        self.blocks.len() - 1
    }

    fn child(&mut self, id: InstId) {
        let child = &self.design.insts[id as usize];
        let is_device = child.definition == Span::default();
        let kind = if is_device { Kind::Device } else { Kind::Chip };
        let mut block = new_block(kind, &child.name, &child.chip, child.span);
        block.inst = (!is_device).then_some(id);
        block.inputs = child.inputs.iter().map(|p| pin(&p.name, p.width)).collect();
        block.outputs = child.outputs.iter().map(|p| pin(&p.name, p.width)).collect();
        let index = self.add(Key::Child(id), block);
        let sources = child.inputs.iter().enumerate().map(|(slot, p)| (index, slot, Value::Sig(p.sig)));
        self.todo.extend(sources);
    }

    fn connect(&mut self, block: usize, slot: usize, source: Value) {
        let width = self.blocks[block].inputs[slot].width;
        let (origin, name) = match source {
            Value::Node(id) => self.trace(id, 0, width, None),
            Value::Sig(sig) => self.pieces(sig, 0, width),
        };
        match origin {
            Origin::Nothing => {}
            Origin::Const(value) => self.blocks[block].inputs[slot].note = Some(number(value, width)),
            Origin::Pin { block: from, pin, low, source } => {
                let full = self.blocks[from].outputs[pin].width;
                if width < full {
                    let last = low + width - 1;
                    let note = if width == 1 { format!("[{low}]") } else { format!("[{low}..{last}]") };
                    self.blocks[block].inputs[slot].note = Some(note);
                }
                match self.nets.iter_mut().find(|n| n.from == (from, pin)) {
                    Some(net) => {
                        net.to.push((block, slot));
                        net.name = net.name.take().or(name);
                    }
                    None => {
                        self.nets.push(Line { from: (from, pin), to: vec![(block, slot)], width: full, name, source })
                    }
                }
            }
        }
    }

    /// Folgt benannten Leitungen und Ausschnitten bis zu dem Bauteil, das den Wert liefert.
    fn trace(&mut self, id: Id, low: u32, width: u32, name: Option<String>) -> (Origin, Option<String>) {
        let node = self.design.nodes[id as usize];
        let found = |block, pin| Origin::Pin { block, pin, low, source: Value::Node(id) };
        match node.op {
            Op::Sig(sig) => {
                let (origin, own) = self.signal(sig, low, width);
                (origin, name.or(own))
            }
            Op::Slice(from) => self.trace(node.args[0], low + from, width, name),
            Op::Const(value) => (Origin::Const(value >> low & mask(width)), None),
            Op::Concat => {
                let split = self.design.nodes[node.args[1] as usize].width;
                if low >= split {
                    self.trace(node.args[0], low - split, width, name)
                } else if low + width <= split {
                    self.trace(node.args[1], low, width, name)
                } else {
                    (found(self.concat(id), 0), name)
                }
            }
            Op::Read(mem) => match self.known.get(&Key::Mem(mem)).copied() {
                Some(block) => (found(block, self.read(block, id, node.args[0])), name),
                None => (Origin::Nothing, None),
            },
            Op::Reg(reg) => {
                let own = self.design.regs[reg as usize].name.clone();
                let block = self.known.get(&Key::Reg(reg)).copied();
                (block.map_or(Origin::Nothing, |b| found(b, 0)), name.or(Some(own)))
            }
            Op::Input(_) => (Origin::Nothing, None),
            _ => (found(self.gate(id), 0), name),
        }
    }

    fn signal(&mut self, sig: SigId, low: u32, width: u32) -> (Origin, Option<String>) {
        let design = self.design;
        let info = &design.sigs[sig as usize];
        let name = Some(info.name.clone());
        let found = |block, pin| Origin::Pin { block, pin, low, source: Value::Sig(sig) };
        if let SigKind::Reg(reg) = info.kind {
            let block = self.known.get(&Key::Reg(reg)).copied();
            return (block.map_or(Origin::Nothing, |b| found(b, 0)), name);
        }
        if info.inst != self.inst {
            let ports = &design.insts[info.inst as usize].outputs;
            let block = self.known.get(&Key::Child(info.inst)).copied();
            let pin = ports.iter().position(|p| p.sig == sig);
            return match (block, pin) {
                (Some(block), Some(pin)) => (found(block, pin), None),
                _ => (Origin::Nothing, None),
            };
        }
        if info.kind == SigKind::In {
            let slot = design.insts[self.inst as usize].inputs.iter().position(|p| p.sig == sig);
            let block = slot.and_then(|s| self.known.get(&Key::Input(s))).copied();
            return (block.map_or(Origin::Nothing, |b| found(b, 0)), name);
        }
        let (origin, inner) = self.pieces(sig, low, width);
        (origin, inner.or(name))
    }

    /// Was eine Leitung treibt. Kommt es aus mehreren Stücken, entsteht ein Bündel.
    fn pieces(&mut self, sig: SigId, low: u32, width: u32) -> (Origin, Option<String>) {
        let design = self.design;
        let info = &design.sigs[sig as usize];
        let touching = |p: &&Piece| p.low < low + width && low < p.low + p.width && p.id != NONE;
        let mut pieces = info.pieces.iter().filter(touching);
        match (pieces.next(), pieces.next()) {
            (None, _) => (Origin::Nothing, None),
            (Some(p), None) if p.low <= low && low + width <= p.low + p.width => {
                let name = matches!(info.kind, SigKind::Wire | SigKind::Out).then(|| info.name.clone());
                self.trace(p.id, low - p.low, width, name.filter(|_| info.inst == self.inst))
            }
            _ => {
                let block = self.bundle(sig);
                (Origin::Pin { block, pin: 0, low, source: Value::Sig(sig) }, Some(info.name.clone()))
            }
        }
    }

    fn bundle(&mut self, sig: SigId) -> usize {
        if let Some(block) = self.known.get(&Key::Bundle(sig)) {
            return *block;
        }
        let info = &self.design.sigs[sig as usize];
        let mut pieces = info.pieces.clone();
        pieces.sort_by_key(|p| p.low);
        let mut block = new_block(Kind::Bundle, "", &info.name, info.span);
        for piece in &pieces {
            let last = piece.low + piece.width - 1;
            let name = if piece.width == 1 { piece.low.to_string() } else { format!("{}..{last}", piece.low) };
            block.inputs.push(pin(&name, piece.width));
        }
        block.outputs.push(pin("", info.width));
        let id = self.add(Key::Bundle(sig), block);
        self.todo.extend(pieces.iter().enumerate().map(|(slot, p)| (id, slot, Value::Node(p.id))));
        id
    }

    fn concat(&mut self, id: Id) -> usize {
        if let Some(block) = self.known.get(&Key::Node(id)) {
            return *block;
        }
        // Ketten wie a ++ b ++ c werden ein einziges Bündel. Oben steht der hohe Teil.
        let mut parts = Vec::new();
        let mut stack = vec![id];
        while let Some(part) = stack.pop() {
            let node = &self.design.nodes[part as usize];
            if node.op == Op::Concat {
                stack.extend([node.args[1], node.args[0]]);
            } else {
                parts.push(part);
            }
        }
        let mut block = new_block(Kind::Bundle, "", "zusammengesetzt mit ++", self.design.origins[id as usize].1);
        block.inputs = parts.iter().map(|p| pin("", self.design.nodes[*p as usize].width)).collect();
        block.outputs.push(pin("", self.design.nodes[id as usize].width));
        let index = self.add(Key::Node(id), block);
        self.todo.extend(parts.iter().enumerate().map(|(slot, p)| (index, slot, Value::Node(*p))));
        index
    }

    /// Jede Lesestelle bekommt einen eigenen Anschluss am Speicher.
    fn read(&mut self, block: usize, id: Id, addr: Id) -> usize {
        if let Some(pin) = self.known.get(&Key::Node(id)) {
            return *pin;
        }
        let number = self.blocks[block].outputs.len() + 1;
        let widths = (self.design.nodes[addr as usize].width, self.design.nodes[id as usize].width);
        self.blocks[block].inputs.push(pin(&format!("Stelle {number}"), widths.0));
        self.blocks[block].outputs.push(pin(&format!("{number}"), widths.1));
        self.known.insert(Key::Node(id), number - 1);
        self.todo.push((block, self.blocks[block].inputs.len() - 1, Value::Node(addr)));
        number - 1
    }

    fn gate(&mut self, id: Id) -> usize {
        if let Some(block) = self.known.get(&Key::Node(id)) {
            return *block;
        }
        let node = self.design.nodes[id as usize];
        let (label, detail, inverted) = symbol(node.op);
        let mut block = new_block(Kind::Gate, label, detail, self.design.origins[id as usize].1);
        block.inverted = inverted;
        for (slot, arg) in node.inputs().iter().enumerate() {
            let name = if node.op == Op::Mux { ["?", "ja", "nein"][slot] } else { "" };
            block.inputs.push(pin(name, self.design.nodes[*arg as usize].width));
        }
        block.outputs.push(pin("", node.width));
        let index = self.add(Key::Node(id), block);
        self.todo.extend(node.inputs().iter().enumerate().map(|(slot, arg)| (index, slot, Value::Node(*arg))));
        index
    }
}

/// Schaltzeichen nach DIN EN 60617, ausgeschriebener Name und ob der Ausgang verneint ist.
fn symbol(op: Op) -> (&'static str, &'static str, bool) {
    match op {
        Op::And => ("&", "UND", false),
        Op::Nand => ("&", "NAND: UND, danach verneint", true),
        Op::Or => ("≥1", "ODER", false),
        Op::Nor => ("≥1", "NOR: ODER, danach verneint", true),
        Op::Xor => ("=1", "Entweder-oder", false),
        Op::Xnor => ("=1", "Gleichheit: Entweder-oder, danach verneint", true),
        Op::Not => ("1", "NICHT", true),
        Op::Add => ("+", "Plus", false),
        Op::Sub => ("−", "Minus", false),
        Op::Mul => ("×", "Mal", false),
        Op::Shl => ("<<", "Nach links schieben", false),
        Op::Shr => (">>", "Nach rechts schieben", false),
        Op::Sar => (">>", "Nach rechts schieben, Vorzeichen bleibt", false),
        Op::Eq => ("=", "Gleich?", false),
        Op::Ne => ("≠", "Verschieden?", false),
        Op::Lt => ("<", "Kleiner?", false),
        Op::Le => ("≤", "Kleiner oder gleich?", false),
        Op::LtS => ("<", "Kleiner, mit Vorzeichen?", false),
        Op::Mux => ("Wahl", "Wählt zwischen zwei Werten", false),
        Op::Any => ("≥1", "Ist irgendein Bit 1?", false),
        Op::All => ("&", "Sind alle Bits 1?", false),
        Op::Parity => ("2k+1", "Ist die Zahl der Einsen ungerade?", false),
        Op::Sext => ("±", "Breiter machen, Vorzeichen bleibt", false),
        _ => ("", "", false),
    }
}

fn number(value: u64, width: u32) -> String {
    if value > 9_999 && width > 8 { format!("0x{value:X}") } else { value.to_string() }
}

fn pin(name: &str, width: u32) -> Pin {
    Pin { name: name.to_string(), width, y: 0.0, note: None }
}

fn new_block(kind: Kind, label: &str, detail: &str, span: Span) -> Block {
    let (label, detail) = (label.to_string(), detail.to_string());
    Block {
        kind,
        label,
        detail,
        inverted: false,
        x: 0.0,
        y: 0.0,
        w: 0.0,
        h: 0.0,
        span,
        inst: None,
        inputs: Vec::new(),
        outputs: Vec::new(),
    }
}

/// Berechnet Größe und Lage der Anschlüsse.
fn finish(block: &mut Block) {
    let text = |s: &str| s.chars().count() as f32 * LETTER;
    let widest = |pins: &[Pin]| pins.iter().map(|p| text(&p.name)).fold(0.0, f32::max);
    let has_title = matches!(block.kind, Kind::Chip | Kind::Device | Kind::Register | Kind::Memory);
    let top = if has_title { TITLE } else { 0.0 };
    let rows = block.inputs.len().max(block.outputs.len()).max(1) as f32;
    let names = widest(&block.inputs) + widest(&block.outputs);
    let (w, h) = match block.kind {
        Kind::Input | Kind::Output => ((text(&block.label) + 28.0).max(48.0), 28.0),
        Kind::Gate => ((text(&block.label) + names + 26.0).max(40.0), (rows * PIN_GAP).max(36.0)),
        Kind::Bundle => (names.max(4.0) + 8.0, rows * PIN_GAP),
        _ => {
            let title = text(&block.label).max(text(&block.detail) * 0.9);
            ((title + 24.0).max(names + 40.0).max(72.0), top + rows * PIN_GAP + 8.0)
        }
    };
    (block.w, block.h) = (w, h);
    for pins in [&mut block.inputs, &mut block.outputs] {
        let room = h - top;
        let gap = room / pins.len().max(1) as f32;
        for (index, pin) in pins.iter_mut().enumerate() {
            pin.y = top + gap * (index as f32 + 0.5);
        }
    }
}

/// Setzt den Wert einer Leitung aus den gerechneten Bauteilen zusammen.
pub fn value_of(design: &Design, value: Value, node_value: &mut impl FnMut(Id) -> u64) -> u64 {
    match value {
        Value::Sig(sig) => {
            let info = &design.sigs[sig as usize];
            if let SigKind::Reg(reg) = info.kind {
                return node_value(design.regs[reg as usize].q);
            }
            info.pieces.iter().filter(|p| p.id != NONE).fold(0, |all, piece| {
                all | (value_of(design, Value::Node(piece.id), node_value) & mask(piece.width)) << piece.low
            })
        }
        Value::Node(id) => {
            let node = &design.nodes[id as usize];
            match node.op {
                Op::Sig(sig) => value_of(design, Value::Sig(sig), node_value),
                Op::Slice(low) => value_of(design, Value::Node(node.args[0]), node_value) >> low & mask(node.width),
                Op::Concat => {
                    let low = design.nodes[node.args[1] as usize].width;
                    let high = value_of(design, Value::Node(node.args[0]), node_value);
                    high << low | value_of(design, Value::Node(node.args[1]), node_value)
                }
                _ => node_value(id),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elab::{default_params, elaborate};
    use crate::project::Project;

    /// Alle Leitungen als „von → nach“, sortiert.
    fn wires(text: &str) -> Vec<String> {
        let project = Project::new([("a.chip".to_string(), text.to_string())].into());
        let chip = project.chips().next().expect("Chip").0;
        let built = elaborate(&project, chip, &default_params(&project, chip));
        assert!(built.diags.is_empty(), "{:?}", built.diags);
        let plan = draw(&built.design, 0);
        let name = |block: u32| plan.blocks[block as usize].label.clone();
        let mut all: Vec<String> =
            plan.wires.iter().flat_map(|w| w.to.iter().map(|to| format!("{} → {}", name(w.from), name(*to)))).collect();
        all.sort();
        all
    }

    #[test]
    fn register_haben_leitungen_nach_vorn_und_zurueck() {
        let found = wires("chip Z { in an out y[4], oben\n reg z[4]\n z <- z + 1 when an\n y = z\n oben = z[3] }");
        assert_eq!(found, ["+ → Wahl", "Wahl → z", "an → Wahl", "z → +", "z → Wahl", "z → oben", "z → y"]);
    }

    #[test]
    fn speicher_zeigen_lesen_und_schreiben() {
        let found = wires("chip S { in a[2], w[4], s out y[4]\n mem m[4][4]\n y = m[a]\n m[a] <- w when s }");
        assert_eq!(found, ["a → m", "a → m", "m → y", "s → m", "w → m"]);
    }
}
