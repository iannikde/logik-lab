//! Die Netzliste: alle Bauteile einer Schaltung mit ihren Verbindungen.

use std::sync::Arc;

pub type Id = u32;
/// Platzhalter für nicht benutzte Anschlüsse.
pub const NONE: Id = u32::MAX;
/// Breiter kann ein einzelner Bus nicht sein.
pub const MAX_WIDTH: u32 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Op {
    Const(u64),
    Input(u32),
    Reg(u32),
    /// Benannte Leitung, nur vor dem Verbinden.
    Sig(u32),
    Not,
    And,
    Or,
    Xor,
    Nand,
    Nor,
    Xnor,
    Add,
    Sub,
    Mul,
    Shl,
    Shr,
    /// Schieben nach rechts mit Vorzeichen.
    Sar,
    Eq,
    Ne,
    Lt,
    Le,
    /// Kleiner mit Vorzeichen.
    LtS,
    /// `args`: Bedingung, Wert bei 1, Wert bei 0.
    Mux,
    /// Ab diesem Bit, so breit wie der Knoten.
    Slice(u32),
    /// `args`: hoher Teil, tiefer Teil.
    Concat,
    Sext,
    Any,
    All,
    Parity,
    /// Speicher lesen, `args[0]` ist die Adresse.
    Read(u32),
}

impl Op {
    /// Zahl der benutzten Anschlüsse.
    pub fn arity(self) -> usize {
        match self {
            Op::Const(_) | Op::Input(_) | Op::Reg(_) | Op::Sig(_) => 0,
            Op::Not | Op::Slice(_) | Op::Sext | Op::Any | Op::All | Op::Parity | Op::Read(_) => 1,
            Op::Mux => 3,
            _ => 2,
        }
    }

    /// Nur Umsortieren von Leitungen, kein Bauteil.
    pub fn is_wiring(self) -> bool {
        matches!(self, Op::Slice(_) | Op::Concat | Op::Sext)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Node {
    pub op: Op,
    pub args: [Id; 3],
    pub width: u32,
}

impl Node {
    pub fn inputs(&self) -> &[Id] {
        &self.args[..self.op.arity()]
    }
}

pub fn mask(width: u32) -> u64 {
    if width >= 64 { u64::MAX } else { (1 << width) - 1 }
}

pub fn sign_extend(value: u64, from: u32) -> u64 {
    let shift = 64 - from.clamp(1, 64);
    ((value << shift) as i64 >> shift) as u64
}

/// Rechnet ein Bauteil aus. `widths` sind die Breiten der Anschlüsse.
pub fn eval(op: Op, width: u32, args: [u64; 3], widths: [u32; 3]) -> u64 {
    let [a, b, c] = args;
    let shift = |value: u64, by: u64, f: fn(u64, u32) -> u64| if by >= 64 { 0 } else { f(value, by as u32) };
    let result = match op {
        Op::Const(v) => v,
        Op::Input(_) | Op::Reg(_) | Op::Sig(_) | Op::Read(_) => a,
        Op::Not => !a,
        Op::And => a & b,
        Op::Or => a | b,
        Op::Xor => a ^ b,
        Op::Nand => !(a & b),
        Op::Nor => !(a | b),
        Op::Xnor => !(a ^ b),
        Op::Add => a.wrapping_add(b),
        Op::Sub => a.wrapping_sub(b),
        Op::Mul => a.wrapping_mul(b),
        Op::Shl => shift(a, b, |v, s| v << s),
        Op::Shr => shift(a, b, |v, s| v >> s),
        Op::Sar => (sign_extend(a, widths[0]) as i64 >> b.min(63)) as u64,
        Op::Eq => u64::from(a == b),
        Op::Ne => u64::from(a != b),
        Op::Lt => u64::from(a < b),
        Op::Le => u64::from(a <= b),
        Op::LtS => u64::from((sign_extend(a, widths[0]) as i64) < sign_extend(b, widths[1]) as i64),
        Op::Mux => {
            if a != 0 {
                b
            } else {
                c
            }
        }
        Op::Slice(low) => a >> low,
        Op::Concat => shift(a, u64::from(widths[1]), |v, s| v << s) | b,
        Op::Sext => sign_extend(a, widths[0]),
        Op::Any => u64::from(a != 0),
        Op::All => u64::from(a == mask(widths[0])),
        Op::Parity => u64::from(a.count_ones() & 1),
    };
    result & mask(width)
}

#[derive(Clone, Debug)]
pub struct Port {
    pub name: String,
    pub width: u32,
    pub id: Id,
}

#[derive(Clone, Debug)]
pub struct RegState {
    pub name: String,
    pub width: u32,
    pub init: u64,
    pub next: Id,
}

#[derive(Clone, Copy, Debug)]
pub struct WritePort {
    pub addr: Id,
    pub data: Id,
    pub enable: Id,
}

#[derive(Clone, Debug)]
pub struct MemState {
    pub name: String,
    pub depth: u32,
    pub width: u32,
    pub init: Arc<Vec<u64>>,
    pub writes: Vec<WritePort>,
}

/// Fertig verbundene Schaltung ohne Hierarchie.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub inputs: Vec<Port>,
    pub outputs: Vec<Port>,
    pub regs: Vec<RegState>,
    pub mems: Vec<MemState>,
}

impl Graph {
    pub fn node(&self, id: Id) -> &Node {
        &self.nodes[id as usize]
    }

    pub fn width(&self, id: Id) -> u32 {
        self.node(id).width
    }

    /// Alles, was am Ende eines Taktes gebraucht wird.
    pub fn roots(&self) -> impl Iterator<Item = Id> + '_ {
        let writes = self.mems.iter().flat_map(|m| m.writes.iter().flat_map(|w| [w.addr, w.data, w.enable]));
        self.regs.iter().map(|r| r.next).chain(writes).chain(self.outputs.iter().map(|p| p.id))
    }

    /// Reihenfolge, in der jedes Bauteil nach seinen Eingängen kommt.
    /// Bei einer Schleife ohne Register kommen die beteiligten Bauteile als Fehler zurück.
    pub fn order(&self, roots: impl IntoIterator<Item = Id>) -> Result<Vec<Id>, Vec<Id>> {
        const NEW: u8 = 0;
        const OPEN: u8 = 1;
        const DONE: u8 = 2;
        let mut state = vec![NEW; self.nodes.len()];
        let mut order = Vec::new();
        let mut stack: Vec<(Id, usize)> = Vec::new();
        for root in roots {
            if state[root as usize] == NEW {
                state[root as usize] = OPEN;
                stack.push((root, 0));
            }
            while let Some((id, next)) = stack.last_mut() {
                let inputs = self.nodes[*id as usize].inputs();
                if let Some(&input) = inputs.get(*next) {
                    *next += 1;
                    match state[input as usize] {
                        NEW => {
                            state[input as usize] = OPEN;
                            stack.push((input, 0));
                        }
                        OPEN => {
                            let from = stack.iter().position(|(id, _)| *id == input).unwrap_or(0);
                            return Err(stack[from..].iter().map(|(id, _)| *id).collect());
                        }
                        _ => {}
                    }
                } else {
                    state[*id as usize] = DONE;
                    order.push(*id);
                    stack.pop();
                }
            }
        }
        Ok(order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rechnet_mit_breite() {
        assert_eq!(eval(Op::Add, 4, [15, 1, 0], [4, 4, 0]), 0);
        assert_eq!(eval(Op::Concat, 8, [0b1010, 0b0101, 0], [4, 4, 0]), 0b1010_0101);
        assert_eq!(eval(Op::Sar, 4, [0b1000, 2, 0], [4, 2, 0]), 0b1110);
        assert_eq!(eval(Op::LtS, 1, [0b1111, 0, 0], [4, 4, 0]), 1);
        assert_eq!(eval(Op::Shl, 8, [1, 200, 0], [8, 8, 0]), 0);
        assert_eq!(eval(Op::All, 1, [0b111, 0, 0], [3, 0, 0]), 1);
    }
}
