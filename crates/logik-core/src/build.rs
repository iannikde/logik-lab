//! Baut einen Graphen und vereinfacht dabei jedes Bauteil sofort.

use std::collections::HashMap;

use crate::netlist::{Graph, Id, NONE, Node, Op, eval, mask};

#[derive(Default)]
pub struct Builder {
    pub nodes: Vec<Node>,
    known: HashMap<Node, Id>,
}

impl Builder {
    pub fn node(&self, id: Id) -> Node {
        self.nodes[id as usize]
    }

    pub fn width(&self, id: Id) -> u32 {
        self.node(id).width
    }

    pub fn as_const(&self, id: Id) -> Option<u64> {
        match self.node(id).op {
            Op::Const(value) => Some(value),
            _ => None,
        }
    }

    pub fn constant(&mut self, value: u64, width: u32) -> Id {
        self.raw(Op::Const(value & mask(width)), &[], width)
    }

    /// Legt ein Bauteil ohne Vereinfachen an. Gleiches gibt es nur einmal.
    pub fn raw(&mut self, op: Op, args: &[Id], width: u32) -> Id {
        let mut all = [NONE; 3];
        all[..args.len()].copy_from_slice(args);
        if is_commutative(op) && all[0] > all[1] {
            all.swap(0, 1);
        }
        let node = Node { op, args: all, width };
        *self.known.entry(node).or_insert_with(|| {
            self.nodes.push(node);
            self.nodes.len() as Id - 1
        })
    }

    pub fn slice(&mut self, id: Id, low: u32, width: u32) -> Id {
        self.add(Op::Slice(low), &[id], width)
    }

    pub fn not(&mut self, id: Id) -> Id {
        let width = self.width(id);
        self.add(Op::Not, &[id], width)
    }

    /// Hängt vorne Nullen an.
    pub fn widen(&mut self, id: Id, width: u32) -> Id {
        let own = self.width(id);
        if own == width {
            return id;
        }
        let zero = self.constant(0, width - own);
        self.add(Op::Concat, &[zero, id], width)
    }

    pub fn add(&mut self, op: Op, args: &[Id], width: u32) -> Id {
        if !matches!(op, Op::Read(_)) && !args.is_empty() && args.iter().all(|a| self.as_const(*a).is_some()) {
            let mut values = [0; 3];
            let mut widths = [0; 3];
            for (index, arg) in args.iter().enumerate() {
                values[index] = self.as_const(*arg).unwrap_or(0);
                widths[index] = self.width(*arg);
            }
            return self.constant(eval(op, width, values, widths), width);
        }
        match self.simplify(op, args, width) {
            Some(id) => id,
            None => self.raw(op, args, width),
        }
    }

    /// `None`, wenn es nichts zu vereinfachen gibt.
    fn simplify(&mut self, op: Op, args: &[Id], width: u32) -> Option<Id> {
        let full = mask(width);
        match op {
            Op::Nand | Op::Nor | Op::Xnor => {
                let inner = match op {
                    Op::Nand => Op::And,
                    Op::Nor => Op::Or,
                    _ => Op::Xor,
                };
                let id = self.add(inner, args, width);
                Some(self.not(id))
            }
            Op::Not => self.simplify_not(args[0]),
            Op::And | Op::Or | Op::Xor | Op::Add | Op::Sub | Op::Mul => self.simplify_arithmetic(op, args, width),
            Op::Shl | Op::Shr => match self.as_const(args[1])? {
                0 => Some(args[0]),
                by if by >= u64::from(width) => Some(self.constant(0, width)),
                by => {
                    // Feste Verschiebung ist nur Verdrahtung.
                    let (by, keep) = (by as u32, width - by as u32);
                    if op == Op::Shl {
                        let low = self.slice(args[0], 0, keep);
                        let zero = self.constant(0, by);
                        Some(self.add(Op::Concat, &[low, zero], width))
                    } else {
                        let high = self.slice(args[0], by, keep);
                        Some(self.widen(high, width))
                    }
                }
            },
            Op::Sar => (self.as_const(args[1])? == 0).then_some(args[0]),
            Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::LtS => self.simplify_compare(op, args),
            Op::Any | Op::All => {
                if self.width(args[0]) == 1 {
                    return Some(args[0]);
                }
                let wide = self.width(args[0]);
                let (op, value) = if op == Op::Any { (Op::Ne, 0) } else { (Op::Eq, mask(wide)) };
                let value = self.constant(value, wide);
                Some(self.add(op, &[args[0], value], 1))
            }
            Op::Parity => (self.width(args[0]) == 1).then_some(args[0]),
            Op::Mux => self.simplify_mux(args, width, full),
            Op::Slice(low) => self.simplify_slice(low, args[0], width),
            Op::Concat => self.simplify_concat(args, width),
            Op::Sext => (self.width(args[0]) == width).then_some(args[0]),
            Op::Const(_) | Op::Input(_) | Op::Reg(_) | Op::Sig(_) | Op::Read(_) => None,
        }
    }

    fn simplify_not(&mut self, arg: Id) -> Option<Id> {
        let node = self.node(arg);
        let [a, b, _] = node.args;
        match node.op {
            Op::Not => Some(a),
            Op::Eq => Some(self.add(Op::Ne, &[a, b], 1)),
            Op::Ne => Some(self.add(Op::Eq, &[a, b], 1)),
            Op::Lt => Some(self.add(Op::Le, &[b, a], 1)),
            Op::Le => Some(self.add(Op::Lt, &[b, a], 1)),
            _ => None,
        }
    }

    fn simplify_arithmetic(&mut self, op: Op, args: &[Id], width: u32) -> Option<Id> {
        let (mut a, mut b) = (args[0], args[1]);
        if is_commutative(op) && self.as_const(a).is_some() {
            std::mem::swap(&mut a, &mut b);
        }
        let full = mask(width);
        if a == b {
            match op {
                Op::And | Op::Or => return Some(a),
                Op::Xor | Op::Sub => return Some(self.constant(0, width)),
                _ => {}
            }
        }
        if width == 1 && matches!(op, Op::Add | Op::Sub) {
            return Some(self.add(Op::Xor, &[a, b], 1));
        }
        let opposite = self.node(a).op == Op::Not && self.node(a).args[0] == b
            || self.node(b).op == Op::Not && self.node(b).args[0] == a;
        if opposite {
            match op {
                Op::And => return Some(self.constant(0, width)),
                Op::Or | Op::Xor => return Some(self.constant(full, width)),
                _ => {}
            }
        }
        if let Some(id) = self.pull_out_not(op, a, b, width) {
            return Some(id);
        }
        let value = self.as_const(b)?;
        match (op, value) {
            (Op::Or | Op::Xor | Op::Add | Op::Sub, 0) => Some(a),
            (Op::And | Op::Mul, 0) => Some(self.constant(0, width)),
            (Op::Mul, 1) => Some(a),
            (Op::Mul, v) if v.is_power_of_two() => {
                let by = self.constant(u64::from(v.trailing_zeros()), 7);
                Some(self.add(Op::Shl, &[a, by], width))
            }
            (Op::And, v) if v == full => Some(a),
            (Op::Or, v) if v == full => Some(self.constant(full, width)),
            (Op::Xor, v) if v == full => Some(self.not(a)),
            _ => None,
        }
    }

    /// Zwei Verneinungen am Eingang werden eine am Ausgang.
    fn pull_out_not(&mut self, op: Op, a: Id, b: Id, width: u32) -> Option<Id> {
        let inner = |node: Node| (node.op == Op::Not).then_some(node.args[0]);
        let (x, y) = (inner(self.node(a)), inner(self.node(b)));
        match (op, x, y) {
            (Op::And, Some(x), Some(y)) => {
                let or = self.add(Op::Or, &[x, y], width);
                Some(self.not(or))
            }
            (Op::Or, Some(x), Some(y)) => {
                let and = self.add(Op::And, &[x, y], width);
                Some(self.not(and))
            }
            (Op::Xor, Some(x), Some(y)) => Some(self.add(Op::Xor, &[x, y], width)),
            (Op::Xor, Some(x), None) if self.as_const(b).is_none() => {
                let xor = self.add(Op::Xor, &[x, b], width);
                Some(self.not(xor))
            }
            (Op::Xor, None, Some(y)) if self.as_const(a).is_none() => {
                let xor = self.add(Op::Xor, &[a, y], width);
                Some(self.not(xor))
            }
            _ => None,
        }
    }

    fn simplify_compare(&mut self, op: Op, args: &[Id]) -> Option<Id> {
        let (mut a, mut b) = (args[0], args[1]);
        if a == b {
            return Some(self.constant(u64::from(matches!(op, Op::Eq | Op::Le)), 1));
        }
        if !matches!(op, Op::Eq | Op::Ne) {
            return None;
        }
        if self.as_const(a).is_some() {
            std::mem::swap(&mut a, &mut b);
        }
        let width = self.width(a);
        let value = self.as_const(b);
        if width == 1 {
            return match value {
                Some(value) if (value == 1) == (op == Op::Eq) => Some(a),
                Some(_) => Some(self.not(a)),
                None => {
                    let differ = self.add(Op::Xor, &[a, b], 1);
                    Some(if op == Op::Ne { differ } else { self.not(differ) })
                }
            };
        }
        let node = self.node(a);
        match (node.op, value) {
            // (x ^ y) == 0 heißt x == y
            (Op::Xor, Some(0)) => Some(self.add(op, &[node.args[0], node.args[1]], 1)),
            (Op::Not, Some(value)) => {
                let flipped = self.constant(!value, width);
                Some(self.add(op, &[node.args[0], flipped], 1))
            }
            _ => None,
        }
    }

    fn simplify_mux(&mut self, args: &[Id], width: u32, full: u64) -> Option<Id> {
        let (cond, yes, no) = (args[0], args[1], args[2]);
        if let Some(value) = self.as_const(cond) {
            return Some(if value != 0 { yes } else { no });
        }
        if yes == no {
            return Some(yes);
        }
        if self.node(cond).op == Op::Not {
            let inner = self.node(cond).args[0];
            return Some(self.add(Op::Mux, &[inner, no, yes], width));
        }
        if width > 1 {
            return match (self.as_const(yes), self.as_const(no)) {
                (Some(y), Some(0)) if y == full => Some(self.add(Op::Sext, &[cond], width)),
                _ => None,
            };
        }
        match (self.as_const(yes), self.as_const(no)) {
            (Some(1), Some(0)) => Some(cond),
            (Some(0), Some(1)) => Some(self.not(cond)),
            (Some(1), None) => Some(self.add(Op::Or, &[cond, no], 1)),
            (None, Some(0)) => Some(self.add(Op::And, &[cond, yes], 1)),
            (Some(0), None) => {
                let inverse = self.not(cond);
                Some(self.add(Op::And, &[inverse, no], 1))
            }
            (None, Some(1)) => {
                let inverse = self.not(cond);
                Some(self.add(Op::Or, &[inverse, yes], 1))
            }
            _ => None,
        }
    }

    fn simplify_slice(&mut self, low: u32, arg: Id, width: u32) -> Option<Id> {
        let node = self.node(arg);
        if low == 0 && width == node.width {
            return Some(arg);
        }
        match node.op {
            Op::Slice(from) => Some(self.slice(node.args[0], from + low, width)),
            Op::Concat => {
                let [high, deep, _] = node.args;
                let split = self.width(deep);
                if low >= split {
                    Some(self.slice(high, low - split, width))
                } else if low + width <= split {
                    Some(self.slice(deep, low, width))
                } else {
                    let upper = self.slice(high, 0, low + width - split);
                    let lower = self.slice(deep, low, split - low);
                    Some(self.add(Op::Concat, &[upper, lower], width))
                }
            }
            Op::Sext if low + width <= self.width(node.args[0]) => Some(self.slice(node.args[0], low, width)),
            _ => None,
        }
    }

    fn simplify_concat(&mut self, args: &[Id], width: u32) -> Option<Id> {
        let (high, low) = (self.node(args[0]), self.node(args[1]));
        // Zwei Nachbarstücke desselben Werts gehören zusammen.
        let source = |node: Node, id: Id| match node.op {
            Op::Slice(from) => (node.args[0], from),
            _ => (id, 0),
        };
        let (upper, lower) = (source(high, args[0]), source(low, args[1]));
        if upper.0 == lower.0 && lower.1 + low.width == upper.1 {
            return Some(self.slice(lower.0, lower.1, width));
        }
        // Das oberste Bit wiederholt davor ist eine Erweiterung mit Vorzeichen.
        let repeated = if high.op == Op::Sext { high.args[0] } else { args[0] };
        if self.width(repeated) == 1 && self.as_const(repeated).is_none() {
            let base = if low.op == Op::Sext { low.args[0] } else { args[1] };
            let top = self.width(base) - 1;
            if self.slice(base, top, 1) == repeated {
                return Some(self.add(Op::Sext, &[base], width));
            }
        }
        // Nullen vor Nullen zusammenfassen
        if let (Op::Const(0), Op::Concat) = (high.op, low.op)
            && self.as_const(low.args[0]) == Some(0)
        {
            return Some(self.widen(low.args[1], width));
        }
        None
    }
}

fn is_commutative(op: Op) -> bool {
    matches!(op, Op::And | Op::Or | Op::Xor | Op::Nand | Op::Nor | Op::Xnor | Op::Add | Op::Mul | Op::Eq | Op::Ne)
}

/// Behält nur, was gebraucht wird, und nummeriert in Rechenreihenfolge.
/// Die Schaltung muss ohne Schleife sein.
pub fn compact(graph: &Graph) -> Graph {
    let inputs = graph.inputs.iter().map(|p| p.id);
    let order = graph.order(inputs.chain(graph.roots())).unwrap_or_default();
    let mut new_id = vec![NONE; graph.nodes.len()];
    let mut nodes = Vec::with_capacity(order.len());
    for id in order {
        let mut node = *graph.node(id);
        for arg in node.args.iter_mut().filter(|a| **a != NONE) {
            *arg = new_id[*arg as usize];
        }
        new_id[id as usize] = nodes.len() as Id;
        nodes.push(node);
    }
    renumber(graph, nodes, |id| new_id[id as usize])
}

/// Dieselbe Schaltung mit anderen Knoten.
pub fn renumber(graph: &Graph, nodes: Vec<Node>, mut to: impl FnMut(Id) -> Id) -> Graph {
    let mut result = Graph { nodes, ..graph.clone() };
    result.inputs.iter_mut().for_each(|p| p.id = to(p.id));
    result.outputs.iter_mut().for_each(|p| p.id = to(p.id));
    result.regs.iter_mut().for_each(|r| r.next = to(r.next));
    for write in result.mems.iter_mut().flat_map(|m| &mut m.writes) {
        write.addr = to(write.addr);
        write.data = to(write.data);
        write.enable = to(write.enable);
    }
    result
}
