//! Übersetzt eine Schaltung in ein WebAssembly-Modul.
//!
//! Das Modul enthält den ganzen Zustand in seinem Speicher und bietet zwei Funktionen:
//! `run(n)` rechnet n Takte, `peek()` rechnet die Ausgänge aus.

use std::collections::HashMap;

use serde::Serialize;

use crate::netlist::{Graph, Id, Op, mask};

/// Bis hierhin läuft alles in einer Funktion mit den Registern in Prozessorregistern.
const MAX_SINGLE: usize = 4_000;
/// Größere Schaltungen werden in Funktionen dieser Größe geteilt, sonst übersetzt der Browser sie schlecht.
const CHUNK: usize = 1_500;
/// So tief dürfen Rechnungen ineinander stecken.
const MAX_DEPTH: u32 = 40;
/// Mehr Speicher darf eine Schaltung nicht belegen.
pub const MAX_MEMORY: u64 = 256 << 20;

const PAGE: u32 = 65_536;
const EMPTY: u32 = u32::MAX;

#[derive(Clone, Debug, Serialize)]
pub struct Slot {
    pub name: String,
    pub width: u32,
    pub offset: u32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cells {
    pub name: String,
    pub depth: u32,
    pub width: u32,
    pub offset: u32,
    /// Bytes je Zelle: 1, 2, 4 oder 8.
    pub cell_bytes: u32,
}

/// Wo was im Speicher des Moduls liegt. Einzelne Werte belegen immer 8 Byte.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Layout {
    pub inputs: Vec<Slot>,
    pub regs: Vec<Slot>,
    pub outputs: Vec<Slot>,
    pub mems: Vec<Cells>,
}

pub struct Module {
    pub bytes: Vec<u8>,
    pub layout: Layout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooMuchMemory;

/// Die Schaltung muss frei von Schleifen sein.
pub fn generate(graph: &Graph) -> Result<Module, TooMuchMemory> {
    let mut end = 16u64;
    let layout = layout(graph, &mut end)?;
    let tick: Vec<Id> = tick_roots(graph);
    let show: Vec<Id> = graph.outputs.iter().map(|p| p.id).collect();
    let mut functions = Vec::new();
    let run = if Plan::new(graph, &tick, false, &mut 0).weight <= MAX_SINGLE {
        let plan = Plan::new(graph, &tick, false, &mut end);
        functions.push(run_single(graph, &layout, &plan));
        0
    } else {
        let plan = Plan::new(graph, &tick, true, &mut end);
        for chunk in 0..plan.chunks {
            functions.push(chunk_function(graph, &layout, &plan, chunk));
        }
        functions.push(commit_function(graph, &layout, &plan));
        functions.push(run_chunks(plan.chunks + 1));
        functions.len() as u32 - 1
    };
    let plan = Plan::new(graph, &show, true, &mut end);
    let first = functions.len() as u32;
    for chunk in 0..plan.chunks {
        functions.push(chunk_function(graph, &layout, &plan, chunk));
    }
    functions.push(peek_function(graph, &layout, &plan, first));
    let peek = functions.len() as u32 - 1;
    if end > MAX_MEMORY {
        return Err(TooMuchMemory);
    }
    let bytes = assemble(&functions, run, peek, end as u32, &data(graph, &layout));
    Ok(Module { bytes, layout })
}

fn tick_roots(graph: &Graph) -> Vec<Id> {
    let regs = graph.regs.iter().map(|r| r.next);
    let writes = graph.mems.iter().flat_map(|m| &m.writes).flat_map(|w| [w.addr, w.data, w.enable]);
    regs.chain(writes).collect()
}

fn layout(graph: &Graph, end: &mut u64) -> Result<Layout, TooMuchMemory> {
    let mut slot = |name: &str, width: u32| {
        *end += 8;
        Slot { name: name.to_string(), width, offset: (*end - 8) as u32 }
    };
    let mut layout = Layout {
        inputs: graph.inputs.iter().map(|p| slot(&p.name, p.width)).collect(),
        regs: graph.regs.iter().map(|r| slot(&r.name, r.width)).collect(),
        outputs: graph.outputs.iter().map(|p| slot(&p.name, p.width)).collect(),
        mems: Vec::new(),
    };
    for mem in &graph.mems {
        let cell_bytes = mem.width.div_ceil(8).next_power_of_two();
        *end = end.next_multiple_of(64);
        layout.mems.push(Cells {
            name: mem.name.clone(),
            depth: mem.depth,
            width: mem.width,
            offset: *end as u32,
            cell_bytes,
        });
        // Bis zur nächsten Zweierpotenz auffüllen, dann braucht Lesen keine Prüfung.
        *end += u64::from(mem.depth.next_power_of_two()) * u64::from(cell_bytes);
        if *end > MAX_MEMORY {
            return Err(TooMuchMemory);
        }
    }
    *end = end.next_multiple_of(8);
    Ok(layout)
}

/// Anfangswerte als Blöcke: Adresse und Bytes.
fn data(graph: &Graph, layout: &Layout) -> Vec<(u32, Vec<u8>)> {
    let mut blocks = Vec::new();
    for (reg, slot) in graph.regs.iter().zip(&layout.regs).filter(|(r, _)| r.init != 0) {
        blocks.push((slot.offset, reg.init.to_le_bytes().to_vec()));
    }
    for (mem, cells) in graph.mems.iter().zip(&layout.mems).filter(|(m, _)| !m.init.is_empty()) {
        let bytes = mem.init.iter().flat_map(|v| v.to_le_bytes().into_iter().take(cells.cell_bytes as usize));
        blocks.push((cells.offset, bytes.collect()));
    }
    blocks
}

// -------------------------------------------------------------------- Aufteilung

/// Welche Werte zwischengespeichert werden und welche Funktion was rechnet.
struct Plan {
    order: Vec<Id>,
    chunk: Vec<u32>,
    chunks: u32,
    /// Bekommt eine eigene Variable, weil mehrere den Wert brauchen.
    keep: Vec<bool>,
    /// Platz im Speicher für Werte, die eine andere Funktion braucht.
    spill: Vec<u32>,
    weight: usize,
}

impl Plan {
    fn new(graph: &Graph, roots: &[Id], split: bool, end: &mut u64) -> Self {
        let order = graph.order(roots.iter().copied()).unwrap_or_default();
        let count = graph.nodes.len();
        let is_source = |id: Id| matches!(graph.node(id).op, Op::Const(_) | Op::Input(_) | Op::Reg(_));
        let order: Vec<Id> = order.into_iter().filter(|id| !is_source(*id)).collect();
        let mut chunk = vec![EMPTY; count];
        for (index, id) in order.iter().enumerate() {
            chunk[*id as usize] = if split { (index / CHUNK) as u32 } else { 0 };
        }
        let mut uses = vec![0u32; count];
        let mut crosses = vec![false; count];
        for id in &order {
            for arg in graph.node(*id).inputs() {
                uses[*arg as usize] += 1;
                crosses[*arg as usize] |= chunk[*arg as usize] != chunk[*id as usize];
            }
        }
        for root in roots {
            uses[*root as usize] += 1;
            crosses[*root as usize] |= split;
        }
        let mut keep = vec![false; count];
        let mut depth = vec![0u32; count];
        let mut spill = vec![EMPTY; count];
        for id in &order {
            let index = *id as usize;
            let inner = graph.node(*id).inputs().iter().filter(|a| !keep[**a as usize]).map(|a| depth[*a as usize]);
            depth[index] = 1 + inner.max().unwrap_or(0);
            keep[index] = uses[index] > 1 || crosses[index] || depth[index] > MAX_DEPTH;
            if crosses[index] {
                spill[index] = *end as u32;
                *end += 8;
            }
        }
        let chunks = if split { order.len().div_ceil(CHUNK) as u32 } else { 1 };
        Self { weight: order.len(), order, chunk, chunks, keep, spill }
    }
}

// -------------------------------------------------------------------- Funktionen

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ty {
    I32,
    I64,
}

fn ty(width: u32) -> Ty {
    if width <= 32 { Ty::I32 } else { Ty::I64 }
}

impl Ty {
    fn bits(self) -> u32 {
        if self == Ty::I32 { 32 } else { 64 }
    }

    /// Wählt den Befehl passend zur Größe.
    fn op(self, small: u8, big: u8) -> u8 {
        if self == Ty::I32 { small } else { big }
    }
}

struct Function {
    /// 1, wenn die Funktion eine Zahl annimmt.
    params: u32,
    locals: Vec<Ty>,
    code: Vec<u8>,
}

const GET: u8 = 0x20;
const SET: u8 = 0x21;
const TEE: u8 = 0x22;
const CALL: u8 = 0x10;
const LOOP: u8 = 0x03;
const IF: u8 = 0x04;
const END: u8 = 0x0b;
const BR_IF: u8 = 0x0d;
const VOID: u8 = 0x40;
const SELECT: u8 = 0x1b;
const I32_SUB: u8 = 0x6b;
const I32_AND: u8 = 0x71;
const I32_SHL: u8 = 0x74;
const I32_LT_U: u8 = 0x49;

struct Emitter<'g> {
    graph: &'g Graph,
    layout: &'g Layout,
    plan: &'g Plan,
    chunk: u32,
    f: Function,
    held: HashMap<Id, u32>,
}

impl<'g> Emitter<'g> {
    fn new(graph: &'g Graph, layout: &'g Layout, plan: &'g Plan, chunk: u32, params: u32) -> Self {
        let f = Function { params, locals: Vec::new(), code: Vec::new() };
        Self { graph, layout, plan, chunk, f, held: HashMap::new() }
    }

    fn byte(&mut self, byte: u8) {
        self.f.code.push(byte);
    }

    fn with(&mut self, op: u8, value: u32) {
        self.f.code.push(op);
        unsigned(&mut self.f.code, u64::from(value));
    }

    fn constant(&mut self, ty: Ty, value: u64) {
        self.byte(ty.op(0x41, 0x42));
        let value = if ty == Ty::I32 { i64::from(value as u32 as i32) } else { value as i64 };
        signed(&mut self.f.code, value);
    }

    fn local(&mut self, ty: Ty) -> u32 {
        self.f.locals.push(ty);
        self.f.params + self.f.locals.len() as u32 - 1
    }

    fn access(&mut self, op: u8, offset: u32) {
        // Ausrichtung 0 ist immer erlaubt, sie ist nur ein Hinweis.
        self.f.code.extend([op, 0]);
        unsigned(&mut self.f.code, u64::from(offset));
    }

    /// Lädt einen einzeln abgelegten Wert.
    fn load_slot(&mut self, offset: u32, width: u32) {
        self.constant(Ty::I32, 0);
        self.access(ty(width).op(0x28, 0x29), offset);
    }

    /// `value` legt den Wert auf den Stapel, danach wird er abgelegt.
    fn store_slot(&mut self, offset: u32, width: u32, value: impl FnOnce(&mut Self)) {
        self.constant(Ty::I32, 0);
        value(self);
        self.access(ty(width).op(0x36, 0x37), offset);
    }

    fn mask(&mut self, width: u32) {
        let ty = ty(width);
        if width < ty.bits() {
            self.constant(ty, mask(width));
            self.byte(ty.op(I32_AND, 0x83));
        }
    }

    fn convert(&mut self, from: Ty, to: Ty) {
        match (from, to) {
            (Ty::I64, Ty::I32) => self.byte(0xa7),
            (Ty::I32, Ty::I64) => self.byte(0xad),
            _ => {}
        }
    }

    /// Legt den Wert eines Bauteils auf den Stapel.
    fn value(&mut self, id: Id) {
        if let Some(local) = self.held.get(&id) {
            let local = *local;
            return self.with(GET, local);
        }
        let node = self.graph.node(id);
        let offset = match node.op {
            Op::Const(value) => return self.constant(ty(node.width), value),
            Op::Input(index) => self.layout.inputs[index as usize].offset,
            Op::Reg(index) => self.layout.regs[index as usize].offset,
            _ if self.plan.chunk[id as usize] != self.chunk => self.plan.spill[id as usize],
            _ => return self.compute(id),
        };
        self.load_slot(offset, node.width);
        let local = self.local(ty(node.width));
        self.with(TEE, local);
        self.held.insert(id, local);
    }

    /// Rechnet alle Werte aus, die eine eigene Variable haben.
    fn body(&mut self) {
        let (plan, chunk) = (self.plan, self.chunk);
        for id in plan.order.iter().filter(|id| plan.keep[**id as usize] && plan.chunk[**id as usize] == chunk) {
            self.compute(*id);
            let width = self.graph.width(*id);
            let local = self.local(ty(width));
            self.with(SET, local);
            self.held.insert(*id, local);
            let spill = plan.spill[*id as usize];
            if spill != EMPTY {
                self.store_slot(spill, width, |e| e.with(GET, local));
            }
        }
    }

    fn values(&mut self, ids: &[Id]) {
        ids.iter().for_each(|id| self.value(*id));
    }

    fn compute(&mut self, id: Id) {
        let node = *self.graph.node(id);
        let width = node.width;
        let own = ty(width);
        let [a, b, c] = node.args;
        let arg = node.inputs().first().map_or(1, |a| self.graph.width(*a));
        let arg_ty = ty(arg);
        match node.op {
            Op::Const(_) | Op::Input(_) | Op::Reg(_) => self.value(id),
            // Benannte Leitungen gibt es nach dem Verbinden nicht mehr.
            Op::Sig(_) => self.constant(own, 0),
            Op::Not => {
                self.value(a);
                self.invert(width);
            }
            Op::And | Op::Or | Op::Xor | Op::Nand | Op::Nor | Op::Xnor => {
                self.values(&[a, b]);
                self.byte(match node.op {
                    Op::And | Op::Nand => own.op(I32_AND, 0x83),
                    Op::Or | Op::Nor => own.op(0x72, 0x84),
                    _ => own.op(0x73, 0x85),
                });
                if matches!(node.op, Op::Nand | Op::Nor | Op::Xnor) {
                    self.invert(width);
                }
            }
            Op::Add | Op::Sub | Op::Mul => {
                self.values(&[a, b]);
                self.byte(match node.op {
                    Op::Add => own.op(0x6a, 0x7c),
                    Op::Sub => own.op(I32_SUB, 0x7d),
                    _ => own.op(0x6c, 0x7e),
                });
                self.mask(width);
            }
            Op::Shl | Op::Shr | Op::Sar => self.shift(node.op, a, b, width),
            Op::Eq | Op::Ne | Op::Lt | Op::Le => {
                self.values(&[a, b]);
                self.byte(match node.op {
                    Op::Eq => arg_ty.op(0x46, 0x51),
                    Op::Ne => arg_ty.op(0x47, 0x52),
                    Op::Lt => arg_ty.op(I32_LT_U, 0x54),
                    _ => arg_ty.op(0x4d, 0x58),
                });
            }
            Op::LtS => {
                // Nach oben schieben, dann sitzt das Vorzeichen an der richtigen Stelle.
                for side in [a, b] {
                    self.value(side);
                    self.shift_by(arg_ty, arg_ty.op(I32_SHL, 0x86), arg_ty.bits() - arg);
                }
                self.byte(arg_ty.op(0x48, 0x53));
            }
            Op::Mux => {
                self.values(&[b, c, a]);
                self.byte(SELECT);
            }
            Op::Slice(low) => {
                self.value(a);
                self.shift_by(arg_ty, arg_ty.op(0x76, 0x88), low);
                self.convert(arg_ty, own);
                if low + width < arg {
                    self.mask(width);
                }
            }
            Op::Concat => {
                let low = self.graph.width(b);
                let empty = matches!(self.graph.node(a).op, Op::Const(0));
                if !empty {
                    self.value(a);
                    self.convert(arg_ty, own);
                    self.shift_by(own, own.op(I32_SHL, 0x86), low);
                }
                self.value(b);
                self.convert(ty(low), own);
                if !empty {
                    self.byte(own.op(0x72, 0x84));
                }
            }
            Op::Sext => {
                self.value(a);
                self.convert(arg_ty, own);
                let up = own.bits() - arg;
                self.shift_by(own, own.op(I32_SHL, 0x86), up);
                self.shift_by(own, own.op(0x75, 0x87), up);
                self.mask(width);
            }
            Op::Any | Op::All => {
                self.value(a);
                let wanted = if node.op == Op::Any { 0 } else { mask(arg) };
                self.constant(arg_ty, wanted);
                self.byte(if node.op == Op::Any { arg_ty.op(0x47, 0x52) } else { arg_ty.op(0x46, 0x51) });
            }
            Op::Parity => {
                self.value(a);
                self.byte(arg_ty.op(0x69, 0x7b));
                self.convert(arg_ty, Ty::I32);
                self.mask(1);
            }
            Op::Read(mem) => self.read(mem, a),
        }
    }

    fn invert(&mut self, width: u32) {
        let ty = ty(width);
        self.constant(ty, mask(width));
        self.byte(ty.op(0x73, 0x85));
    }

    fn shift_by(&mut self, ty: Ty, op: u8, by: u32) {
        if by > 0 {
            self.constant(ty, u64::from(by));
            self.byte(op);
        }
    }

    fn shift(&mut self, op: Op, value: Id, by: Id, width: u32) {
        let own = ty(width);
        let by_width = self.graph.width(by);
        let by_ty = ty(by_width);
        let bits = own.bits();
        // WebAssembly schiebt nur um den Rest, zu große Abstände brauchen eine Sonderbehandlung.
        let may_overflow = mask(by_width) >= u64::from(bits);
        self.value(value);
        if op == Op::Sar {
            self.shift_by(own, own.op(I32_SHL, 0x86), bits - width);
            self.shift_by(own, own.op(0x75, 0x87), bits - width);
        }
        self.value(by);
        if may_overflow && op == Op::Sar {
            self.constant(by_ty, u64::from(bits - 1));
            self.in_range(by, bits);
            self.byte(SELECT);
        }
        self.convert(by_ty, own);
        self.byte(match op {
            Op::Shl => own.op(I32_SHL, 0x86),
            Op::Shr => own.op(0x76, 0x88),
            _ => own.op(0x75, 0x87),
        });
        if may_overflow && op != Op::Sar {
            self.constant(own, 0);
            self.in_range(by, bits);
            self.byte(SELECT);
        }
        if op != Op::Shr {
            self.mask(width);
        }
    }

    /// Legt auf den Stapel, ob `id` kleiner als `limit` ist.
    fn in_range(&mut self, id: Id, limit: u32) {
        let ty = ty(self.graph.width(id));
        self.value(id);
        self.constant(ty, u64::from(limit));
        self.byte(ty.op(I32_LT_U, 0x54));
    }

    /// Byte-Adresse einer Zelle ohne den Anfang des Speichers.
    fn address(&mut self, addr: Id, cell_bytes: u32) {
        self.value(addr);
        self.convert(ty(self.graph.width(addr)), Ty::I32);
        self.shift_by(Ty::I32, I32_SHL, cell_bytes.trailing_zeros());
    }

    fn read(&mut self, mem: u32, addr: Id) {
        let cells = &self.layout.mems[mem as usize];
        let load = |e: &mut Self| {
            e.address(addr, cells.cell_bytes);
            e.access([0x2d, 0x2f, 0x28, 0x29][cells.cell_bytes.trailing_zeros() as usize], cells.offset);
        };
        let room = cells.depth.next_power_of_two();
        if mask(self.graph.width(addr)) < u64::from(room) {
            return load(self);
        }
        let own = ty(cells.width);
        self.in_range(addr, room);
        self.f.code.extend([IF, own.op(0x7f, 0x7e)]);
        load(self);
        self.byte(0x05);
        self.constant(own, 0);
        self.byte(END);
    }

    /// Schreibt eine Zelle. Alle Werte müssen schon feststehen.
    fn write(&mut self, mem: usize, port: &crate::netlist::WritePort) {
        let cells = &self.layout.mems[mem];
        if matches!(self.graph.node(port.enable).op, Op::Const(0)) {
            return;
        }
        self.value(port.enable);
        if mask(self.graph.width(port.addr)) >= u64::from(cells.depth) {
            self.in_range(port.addr, cells.depth);
            self.byte(I32_AND);
        }
        self.f.code.extend([IF, VOID]);
        self.address(port.addr, cells.cell_bytes);
        self.value(port.data);
        self.access([0x3a, 0x3b, 0x36, 0x37][cells.cell_bytes.trailing_zeros() as usize], cells.offset);
        self.byte(END);
    }

    /// Hält einen Wert in einer Variable fest, damit spätere Änderungen ihn nicht berühren.
    fn hold(&mut self, id: Id) {
        if self.held.contains_key(&id) || matches!(self.graph.node(id).op, Op::Const(_)) {
            return;
        }
        self.value(id);
        if let Some(local) = self.held.get(&id) {
            // `value` hat ihn gerade schon festgehalten, der Stapel wird nur geleert.
            let local = *local;
            return self.with(SET, local);
        }
        let local = self.local(ty(self.graph.width(id)));
        self.with(SET, local);
        self.held.insert(id, local);
    }

    /// Zieht eins vom Zähler ab und springt zurück, solange er nicht null ist.
    fn repeat(&mut self) {
        self.with(GET, 0);
        self.constant(Ty::I32, 1);
        self.byte(I32_SUB);
        self.with(TEE, 0);
        self.f.code.extend([BR_IF, 0, END]);
    }

    fn done(mut self) -> Function {
        self.byte(END);
        self.f
    }
}

/// Kleine Schaltungen: Alle Register liegen während des Laufs in Variablen.
fn run_single(graph: &Graph, layout: &Layout, plan: &Plan) -> Function {
    let mut e = Emitter::new(graph, layout, plan, 0, 1);
    e.with(GET, 0);
    e.f.code.extend([IF, VOID]);
    let mut reg_locals = Vec::new();
    for slot in &layout.regs {
        e.load_slot(slot.offset, slot.width);
        let local = e.local(ty(slot.width));
        e.with(SET, local);
        reg_locals.push(local);
    }
    let mut input_locals = Vec::new();
    for slot in &layout.inputs {
        e.load_slot(slot.offset, slot.width);
        let local = e.local(ty(slot.width));
        e.with(SET, local);
        input_locals.push(local);
    }
    for (id, node) in graph.nodes.iter().enumerate() {
        match node.op {
            Op::Reg(index) => e.held.insert(id as Id, reg_locals[index as usize]),
            Op::Input(index) => e.held.insert(id as Id, input_locals[index as usize]),
            _ => None,
        };
    }
    e.f.code.extend([LOOP, VOID]);
    e.body();
    for id in tick_roots(graph) {
        e.hold(id);
    }
    for (index, mem) in graph.mems.iter().enumerate() {
        mem.writes.iter().for_each(|port| e.write(index, port));
    }
    // Erst alle neuen Werte auf den Stapel, dann alle übernehmen: Register tauschen gleichzeitig.
    let moving: Vec<(u32, Id)> = graph
        .regs
        .iter()
        .zip(&reg_locals)
        .filter(|(reg, local)| e.held.get(&reg.next) != Some(local))
        .map(|(reg, local)| (*local, reg.next))
        .collect();
    moving.iter().for_each(|(_, next)| e.value(*next));
    moving.iter().rev().for_each(|(local, _)| e.with(SET, *local));
    e.repeat();
    for (slot, local) in layout.regs.iter().zip(&reg_locals) {
        e.store_slot(slot.offset, slot.width, |e| e.with(GET, *local));
    }
    e.byte(END);
    e.done()
}

fn chunk_function(graph: &Graph, layout: &Layout, plan: &Plan, chunk: u32) -> Function {
    let mut e = Emitter::new(graph, layout, plan, chunk, 0);
    e.body();
    e.done()
}

/// Taktflanke, wenn die Schaltung auf mehrere Funktionen verteilt ist.
fn commit_function(graph: &Graph, layout: &Layout, plan: &Plan) -> Function {
    let mut e = Emitter::new(graph, layout, plan, EMPTY, 0);
    for reg in graph.regs.iter().filter(|r| matches!(graph.node(r.next).op, Op::Reg(_))) {
        e.hold(reg.next);
    }
    for (index, mem) in graph.mems.iter().enumerate() {
        mem.writes.iter().for_each(|port| {
            [port.enable, port.addr, port.data].into_iter().for_each(|id| e.hold(id));
            e.write(index, port);
        });
    }
    for (index, (reg, slot)) in graph.regs.iter().zip(&layout.regs).enumerate() {
        if graph.node(reg.next).op != Op::Reg(index as u32) {
            e.store_slot(slot.offset, slot.width, |e| e.value(reg.next));
        }
    }
    e.done()
}

fn run_chunks(count: u32) -> Function {
    let mut code = vec![GET, 0, IF, VOID, LOOP, VOID];
    for index in 0..count {
        code.push(CALL);
        unsigned(&mut code, u64::from(index));
    }
    code.extend([GET, 0, 0x41, 1, I32_SUB, TEE, 0, BR_IF, 0, END, END, END]);
    Function { params: 1, locals: Vec::new(), code }
}

fn peek_function(graph: &Graph, layout: &Layout, plan: &Plan, first: u32) -> Function {
    let mut e = Emitter::new(graph, layout, plan, EMPTY, 0);
    for index in 0..plan.chunks {
        e.with(CALL, first + index);
    }
    for (port, slot) in graph.outputs.iter().zip(&layout.outputs) {
        e.store_slot(slot.offset, slot.width, |e| e.value(port.id));
    }
    e.done()
}

// -------------------------------------------------------------------- Dateiformat

fn unsigned(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let byte = value as u8 & 0x7f;
        value >>= 7;
        if value == 0 {
            return out.push(byte);
        }
        out.push(byte | 0x80);
    }
}

fn signed(out: &mut Vec<u8>, mut value: i64) {
    loop {
        let byte = value as u8 & 0x7f;
        value >>= 7;
        let is_last = value == 0 && byte & 0x40 == 0 || value == -1 && byte & 0x40 != 0;
        if is_last {
            return out.push(byte);
        }
        out.push(byte | 0x80);
    }
}

fn section(out: &mut Vec<u8>, id: u8, content: &[u8]) {
    out.push(id);
    unsigned(out, content.len() as u64);
    out.extend(content);
}

fn assemble(functions: &[Function], run: u32, peek: u32, memory: u32, data: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = b"\0asm\x01\0\0\0".to_vec();
    // Zwei Arten von Funktionen: ohne Eingabe und mit einer Zahl.
    section(&mut out, 1, &[2, 0x60, 0, 0, 0x60, 1, 0x7f, 0]);
    let mut content = Vec::new();
    unsigned(&mut content, functions.len() as u64);
    content.extend(functions.iter().map(|f| f.params as u8));
    section(&mut out, 3, &content);

    let mut content = vec![1, 0];
    unsigned(&mut content, u64::from(memory.div_ceil(PAGE)));
    section(&mut out, 5, &content);

    let mut content = vec![3];
    for (name, kind, index) in [("memory", 2, 0), ("run", 0, run), ("peek", 0, peek)] {
        content.push(name.len() as u8);
        content.extend(name.as_bytes());
        content.push(kind);
        unsigned(&mut content, u64::from(index));
    }
    section(&mut out, 7, &content);

    let mut content = Vec::new();
    unsigned(&mut content, functions.len() as u64);
    for function in functions {
        let mut groups: Vec<(u32, Ty)> = Vec::new();
        for ty in &function.locals {
            match groups.last_mut() {
                Some((count, last)) if last == ty => *count += 1,
                _ => groups.push((1, *ty)),
            }
        }
        let mut body = Vec::new();
        unsigned(&mut body, groups.len() as u64);
        for (count, ty) in groups {
            unsigned(&mut body, u64::from(count));
            body.push(ty.op(0x7f, 0x7e));
        }
        body.extend(&function.code);
        unsigned(&mut content, body.len() as u64);
        content.extend(body);
    }
    section(&mut out, 10, &content);

    if !data.is_empty() {
        let mut content = Vec::new();
        unsigned(&mut content, data.len() as u64);
        for (offset, bytes) in data {
            content.extend([0, 0x41]);
            signed(&mut content, i64::from(*offset as i32));
            content.push(END);
            unsigned(&mut content, bytes.len() as u64);
            content.extend(bytes);
        }
        section(&mut out, 11, &content);
    }
    out
}
