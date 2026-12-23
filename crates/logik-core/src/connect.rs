//! Löst benannte Leitungen auf: Jedes Bauteil zeigt danach direkt auf seine Vorgänger.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::design::Design;
use crate::diag::Diagnostic;
use crate::netlist::{Graph, Id, MemState, NONE, Node, Op, Port, RegState, WritePort};

pub struct Connected {
    pub graph: Graph,
    /// Zu jedem Knoten der Schaltung der Knoten im Graphen, sonst [`NONE`].
    pub of: Vec<Id>,
}

/// `everything` nimmt auch Bauteile mit, deren Ergebnis niemand braucht (für die Zeitlupe).
pub fn connect(design: &Design, images: Vec<Arc<Vec<u64>>>, everything: bool) -> Result<Connected, Diagnostic> {
    let mut c = Connector {
        design,
        nodes: Vec::new(),
        of: vec![NONE; design.nodes.len()],
        parts: HashMap::new(),
        busy: HashSet::new(),
        todo: Vec::new(),
    };
    let mut graph = Graph::default();
    for (index, (name, width)) in design.inputs.iter().enumerate() {
        c.nodes.push(Node { op: Op::Input(index as u32), args: [NONE; 3], width: *width });
        graph.inputs.push(Port { name: name.clone(), width: *width, id: c.nodes.len() as Id - 1 });
    }
    for (raw, node) in design.nodes.iter().enumerate() {
        if let Op::Input(index) = node.op {
            c.of[raw] = graph.inputs[index as usize].id;
        }
    }
    if everything {
        for raw in 0..design.nodes.len() as Id {
            if !matches!(design.nodes[raw as usize].op, Op::Sig(_)) {
                c.whole(raw)?;
            }
        }
    }
    for (name, width, raw) in &design.outputs {
        graph.outputs.push(Port { name: name.clone(), width: *width, id: c.whole(*raw)? });
    }
    for reg in &design.regs {
        let next = c.signal(reg.next, 0, reg.width)?;
        let name = design.full_name(reg.inst, &reg.name);
        graph.regs.push(RegState { name, width: reg.width, init: reg.init, next });
    }
    for (mem, init) in design.mems.iter().zip(images) {
        let mut writes = Vec::new();
        for write in &mem.writes {
            writes.push(WritePort {
                addr: c.whole(write.addr)?,
                data: c.whole(write.data)?,
                enable: c.whole(write.enable)?,
            });
        }
        let name = design.full_name(mem.inst, &mem.name);
        graph.mems.push(MemState { name, depth: mem.depth, width: mem.width, init, writes });
    }
    c.finish()?;
    graph.nodes = c.nodes;
    Ok(Connected { graph, of: c.of })
}

/// Meldet Schleifen ohne Register. In der Zeitlupe sind sie erlaubt, darum ist es eine Warnung.
pub fn loop_warning(design: &Design, connected: &Connected) -> Option<Diagnostic> {
    let all = 0..connected.graph.nodes.len() as Id;
    let cycle = connected.graph.order(all).err()?;
    let on_cycle: HashSet<Id> = cycle.iter().copied().collect();
    let mut names = Vec::new();
    let mut span = None;
    for sig in &design.sigs {
        if sig.pieces.iter().any(|p| p.id != NONE && on_cycle.contains(&connected.of[p.id as usize])) {
            names.push(design.full_name(sig.inst, &sig.name));
            span = span.or(Some(sig.span));
        }
    }
    let span = span.or_else(|| {
        let raw = connected.of.iter().position(|id| on_cycle.contains(id))?;
        Some(design.origins[raw].1)
    })?;
    names.truncate(6);
    Some(
        Diagnostic::warning(span, format!("Schleife ohne Register: {}", names.join(" → ")))
            .hint("In der Zeitlupe kannst du sie beobachten. Für Volldampf muss ein reg dazwischen."),
    )
}

struct Connector<'d> {
    design: &'d Design,
    nodes: Vec<Node>,
    of: Vec<Id>,
    /// Schon aufgelöste Ausschnitte: Knoten, erstes Bit, Breite.
    parts: HashMap<(Id, u32, u32), Id>,
    busy: HashSet<(Id, u32, u32)>,
    todo: Vec<Id>,
}

impl Connector<'_> {
    fn whole(&mut self, raw: Id) -> Result<Id, Diagnostic> {
        self.part(raw, 0, self.design.nodes[raw as usize].width)
    }

    fn push(&mut self, op: Op, args: [Id; 3], width: u32) -> Id {
        self.nodes.push(Node { op, args, width });
        self.nodes.len() as Id - 1
    }

    /// Der Knoten, der genau diese Bits liefert.
    fn part(&mut self, raw: Id, low: u32, width: u32) -> Result<Id, Diagnostic> {
        let key = (raw, low, width);
        if let Some(id) = self.parts.get(&key) {
            return Ok(*id);
        }
        if !self.busy.insert(key) {
            let span = self.design.origins[raw as usize].1;
            return Err(Diagnostic::error(span, "Diese Leitung ist nur mit sich selbst verbunden.")
                .hint("Irgendwo in der Kette muss ein echter Wert herkommen."));
        }
        let node = self.design.nodes[raw as usize];
        let id = match node.op {
            Op::Sig(sig) => self.signal(sig, low, width)?,
            Op::Slice(from) => self.part(node.args[0], from + low, width)?,
            Op::Concat => {
                let split = self.design.nodes[node.args[1] as usize].width;
                if low >= split {
                    self.part(node.args[0], low - split, width)?
                } else if low + width <= split {
                    self.part(node.args[1], low, width)?
                } else {
                    let high = self.part(node.args[0], 0, low + width - split)?;
                    let deep = self.part(node.args[1], low, split - low)?;
                    self.push(Op::Concat, [high, deep, NONE], width)
                }
            }
            _ => {
                let base = self.component(raw, node);
                if width == node.width { base } else { self.push(Op::Slice(low), [base, NONE, NONE], width) }
            }
        };
        if low == 0 && width == node.width {
            self.of[raw as usize] = id;
        }
        self.busy.remove(&key);
        self.parts.insert(key, id);
        Ok(id)
    }

    /// Legt ein Bauteil an. Seine Eingänge kommen später dran, darum sind Schleifen möglich.
    fn component(&mut self, raw: Id, node: Node) -> Id {
        if self.of[raw as usize] == NONE {
            self.of[raw as usize] = self.push(node.op, [NONE; 3], node.width);
            self.todo.push(raw);
        }
        self.of[raw as usize]
    }

    fn signal(&mut self, sig: u32, low: u32, width: u32) -> Result<Id, Diagnostic> {
        let design = self.design;
        let sig = &design.sigs[sig as usize];
        let mut pieces: Vec<_> = sig.pieces.iter().filter(|p| p.low < low + width && low < p.low + p.width).collect();
        pieces.sort_by_key(|p| p.low);
        let mut result: Option<(Id, u32)> = None;
        for piece in pieces {
            let from = low.max(piece.low);
            let to = (low + width).min(piece.low + piece.width);
            let part = self.part(piece.id, from - piece.low, to - from)?;
            result = Some(match result {
                None => (part, to - from),
                Some((below, w)) => (self.push(Op::Concat, [part, below, NONE], w + to - from), w + to - from),
            });
        }
        let full = result.filter(|(_, w)| *w == width);
        full.map(|(id, _)| id)
            .ok_or_else(|| Diagnostic::error(sig.span, format!("„{}“ hat noch keinen Wert.", sig.name)))
    }

    fn finish(&mut self) -> Result<(), Diagnostic> {
        while let Some(raw) = self.todo.pop() {
            let node = self.design.nodes[raw as usize];
            for (index, arg) in node.inputs().iter().enumerate() {
                let arg = self.whole(*arg)?;
                let id = self.of[raw as usize];
                self.nodes[id as usize].args[index] = arg;
            }
        }
        Ok(())
    }
}
