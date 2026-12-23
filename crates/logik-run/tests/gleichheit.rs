//! Zufallstests: Zeitlupe, unoptimierte und optimierte Fassung müssen immer dasselbe rechnen.

use std::sync::Arc;

use logik_core::netlist::{Graph, Id, MemState, NONE, Node, Op, Port, RegState, WritePort, mask};
use logik_core::opt::optimize;
use logik_core::sim::Sim;
use logik_core::wasm::generate;
use logik_run::Machine;

/// Kleiner Zufallsgenerator mit festem Start, damit jeder Fehler wiederholbar ist.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, limit: u32) -> u32 {
        (self.next() >> 32) as u32 % limit
    }

    fn value(&mut self, width: u32) -> u64 {
        // Randwerte kommen öfter vor als bei reinem Zufall.
        match self.below(6) {
            0 => 0,
            1 => mask(width),
            2 => 1 & mask(width),
            _ => self.next() & mask(width),
        }
    }
}

struct Maker {
    r: Random,
    graph: Graph,
}

impl Maker {
    fn push(&mut self, op: Op, args: &[Id], width: u32) -> Id {
        let mut all = [NONE; 3];
        all[..args.len()].copy_from_slice(args);
        self.graph.nodes.push(Node { op, args: all, width });
        self.graph.nodes.len() as Id - 1
    }

    fn any(&mut self) -> Id {
        let count = self.graph.nodes.len() as u32;
        // Meist etwas Neues, damit tiefe Schaltungen entstehen.
        if self.r.below(3) > 0 { count - 1 - self.r.below(count.min(12)) } else { self.r.below(count) }
    }

    /// Ein vorhandener Wert, auf die gewünschte Breite gebracht.
    fn of_width(&mut self, width: u32) -> Id {
        let id = self.any();
        let own = self.graph.width(id);
        if own == width {
            id
        } else if own > width {
            let low = self.r.below(own - width + 1);
            self.push(Op::Slice(low), &[id], width)
        } else if self.r.below(2) == 0 {
            self.push(Op::Sext, &[id], width)
        } else {
            let value = self.r.value(width - own);
            let high = self.push(Op::Const(value), &[], width - own);
            self.push(Op::Concat, &[high, id], width)
        }
    }

    fn width(&mut self) -> u32 {
        [1, 1, 1, 2, 4, 7, 8, 16, 31, 32, 33, 48, 63, 64][self.r.below(14) as usize]
    }

    fn part(&mut self) {
        let width = self.width();
        let same = [Op::And, Op::Or, Op::Xor, Op::Nand, Op::Nor, Op::Xnor, Op::Add, Op::Sub, Op::Mul];
        let compare = [Op::Eq, Op::Ne, Op::Lt, Op::Le, Op::LtS];
        match self.r.below(12) {
            0..=3 => {
                let op = same[self.r.below(9) as usize];
                let args = [self.of_width(width), self.of_width(width)];
                self.push(op, &args, width);
            }
            4 => {
                let arg = self.of_width(width);
                self.push(Op::Not, &[arg], width);
            }
            5 => {
                let op = compare[self.r.below(5) as usize];
                let args = [self.of_width(width), self.of_width(width)];
                self.push(op, &args, 1);
            }
            6 | 7 => {
                let args = [self.of_width(1), self.of_width(width), self.of_width(width)];
                self.push(Op::Mux, &args, width);
            }
            8 => {
                let op = [Op::Shl, Op::Shr, Op::Sar][self.r.below(3) as usize];
                let by = 1 + self.r.below(8);
                let args = [self.of_width(width), self.of_width(by)];
                self.push(op, &args, width);
            }
            9 => {
                let op = [Op::Any, Op::All, Op::Parity][self.r.below(3) as usize];
                let arg = self.of_width(width);
                self.push(op, &[arg], 1);
            }
            10 => {
                let low = 1 + self.r.below(32);
                let args = [self.of_width(width.min(32)), self.of_width(low)];
                self.push(Op::Concat, &args, width.min(32) + low);
            }
            _ if !self.graph.mems.is_empty() => {
                let mem = self.r.below(self.graph.mems.len() as u32);
                let (depth, width) = (self.graph.mems[mem as usize].depth, self.graph.mems[mem as usize].width);
                let addr = self.of_width(depth.next_power_of_two().trailing_zeros().max(1));
                self.push(Op::Read(mem), &[addr], width);
            }
            _ => {}
        }
    }

    /// Dieselbe Verknüpfung Bit für Bit, wie in einer for-Schleife.
    fn gates_side_by_side(&mut self) {
        let width = 2 + self.r.below(15);
        let (a, b, s) = (self.of_width(width), self.of_width(width), self.of_width(1));
        let kind = self.r.below(6);
        let invert = self.push(Op::Not, &[s], 1);
        let mut carry = s;
        let mut word = NONE;
        for i in 0..width {
            let x = self.push(Op::Slice(i), &[a], 1);
            let y = self.push(Op::Slice(i), &[b], 1);
            let bit = match kind {
                0 => self.push(Op::Nand, &[x, y], 1),
                1 => {
                    let left = self.push(Op::And, &[s, x], 1);
                    let right = self.push(Op::And, &[y, invert], 1);
                    self.push(Op::Or, &[left, right], 1)
                }
                2 | 3 => {
                    let y = if kind == 3 { self.push(Op::Not, &[y], 1) } else { y };
                    let half = self.push(Op::Xor, &[x, y], 1);
                    let sum = self.push(Op::Xor, &[half, carry], 1);
                    let first = self.push(Op::And, &[x, y], 1);
                    let second = self.push(Op::And, &[half, carry], 1);
                    carry = self.push(Op::Or, &[first, second], 1);
                    sum
                }
                4 => {
                    let differ = self.push(Op::Xor, &[x, y], 1);
                    carry = self.push(Op::Or, &[carry, differ], 1);
                    differ
                }
                _ => self.push(Op::Mux, &[s, x, y], 1),
            };
            word = if i == 0 { bit } else { self.push(Op::Concat, &[bit, word], i + 1) };
        }
        // Übertrag und Summe sollen beide benutzt werden.
        self.push(Op::Not, &[carry], 1);
        self.push(Op::Not, &[word], width);
    }
}

fn random_graph(seed: u64, parts: u32) -> Graph {
    let mut m = Maker { r: Random(seed | 1), graph: Graph::default() };
    for index in 0..1 + m.r.below(4) {
        let width = m.width();
        let id = m.push(Op::Input(index), &[], width);
        m.graph.inputs.push(Port { name: format!("i{index}"), width, id });
    }
    let regs = m.r.below(6);
    for index in 0..regs {
        let width = m.width();
        m.push(Op::Reg(index), &[], width);
        let init = m.r.value(width);
        m.graph.regs.push(RegState { name: format!("r{index}"), width, init, next: NONE });
    }
    for index in 0..m.r.below(3) {
        let (depth, width) = (1 + m.r.below(20), m.width());
        let init = Arc::new((0..m.r.below(depth + 1)).map(|_| m.r.value(width)).collect::<Vec<_>>());
        m.graph.mems.push(MemState { name: format!("m{index}"), depth, width, init, writes: Vec::new() });
    }
    for _ in 0..parts {
        if m.r.below(12) == 0 { m.gates_side_by_side() } else { m.part() }
    }
    for index in 0..regs as usize {
        let next = m.of_width(m.graph.regs[index].width);
        m.graph.regs[index].next = next;
    }
    for index in 0..m.graph.mems.len() {
        for _ in 0..m.r.below(3) {
            let (depth, width) = (m.graph.mems[index].depth, m.graph.mems[index].width);
            let addr = m.of_width(depth.next_power_of_two().trailing_zeros().max(1));
            let write = WritePort { addr, data: m.of_width(width), enable: m.of_width(1) };
            m.graph.mems[index].writes.push(write);
        }
    }
    for index in 0..1 + m.r.below(5) {
        let id = m.any();
        let width = m.graph.width(id);
        m.graph.outputs.push(Port { name: format!("o{index}"), width, id });
    }
    m.graph
}

fn check(seed: u64, parts: u32, rounds: u32) {
    let graph = random_graph(seed, parts);
    let better = optimize(&graph);
    let machine = |graph: &Graph| {
        let module = generate(graph).expect("passt in den Speicher");
        Machine::new(&module.bytes, module.layout).expect("gültiges Modul")
    };
    let (mut plain, mut fast) = (machine(&graph), machine(&better));
    let mut sim = Sim::new(graph.clone());
    let mut r = Random(seed.wrapping_mul(31) | 1);
    for round in 0..rounds {
        for (index, port) in graph.inputs.iter().enumerate() {
            let value = r.value(port.width);
            sim.set_input(index, value);
            plain.set_input(index, value);
            fast.set_input(index, value);
        }
        sim.settle().expect("ohne Schleife");
        let wanted: Vec<u64> = (0..graph.outputs.len()).map(|i| sim.output(i)).collect();
        assert_eq!(plain.outputs().expect("läuft"), wanted, "ohne Optimierer, Start {seed}, Runde {round}");
        assert_eq!(fast.outputs().expect("läuft"), wanted, "mit Optimierer, Start {seed}, Runde {round}");
        let ticks = 1 + r.below(3);
        for _ in 0..ticks {
            sim.tick().expect("ohne Schleife");
        }
        plain.run(ticks).expect("läuft");
        fast.run(ticks).expect("läuft");
        assert_eq!(plain.regs(), sim.regs(), "Register ohne Optimierer, Start {seed}, Runde {round}");
        assert_eq!(fast.regs(), sim.regs(), "Register mit Optimierer, Start {seed}, Runde {round}");
        for index in 0..graph.mems.len() {
            assert_eq!(plain.mem(index), sim.mem(index), "Speicher ohne Optimierer, Start {seed}, Runde {round}");
            assert_eq!(fast.mem(index), sim.mem(index), "Speicher mit Optimierer, Start {seed}, Runde {round}");
        }
    }
}

/// Verteilt die Startwerte auf mehrere Kerne. `FUZZ=20` prüft zwanzigmal so viele Schaltungen.
fn check_many(from: u64, count: u64, parts: u32, rounds: u32) {
    let factor = std::env::var("FUZZ").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let count = count * factor;
    std::thread::scope(|scope| {
        for lane in 0..4 {
            scope.spawn(move || {
                (from..from + count).filter(|s| s % 4 == lane).for_each(|s| check(s * 0x9E37_79B9 + 7, parts, rounds))
            });
        }
    });
}

#[test]
fn kleine_schaltungen_rechnen_gleich() {
    check_many(0, 600, 25, 12);
}

#[test]
fn mittlere_schaltungen_rechnen_gleich() {
    check_many(10_000, 120, 300, 12);
}

#[test]
fn grosse_schaltungen_in_mehreren_funktionen_rechnen_gleich() {
    check_many(20_000, 4, 9_000, 6);
}

/// Zeigt eine einzelne Schaltung: `SEED=… PARTS=… cargo test -p logik-run zeige -- --ignored --nocapture`
#[test]
#[ignore = "nur zur Fehlersuche"]
fn zeige_schaltung() {
    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let graph = random_graph(number("SEED"), number("PARTS") as u32);
    for (title, graph) in [("vorher", &graph), ("nachher", &optimize(&graph))] {
        println!("{title}");
        for id in graph.order(graph.roots()).unwrap_or_default() {
            let node = graph.node(id);
            println!("  {id}: {:?} {:?} [{}]", node.op, node.inputs(), node.width);
        }
        println!("  Register {:?}", graph.regs.iter().map(|r| (r.next, r.init)).collect::<Vec<_>>());
    }
    check(number("SEED"), number("PARTS") as u32, 12);
}
