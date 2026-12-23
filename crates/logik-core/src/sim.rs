//! Zeitlupe: rechnet die Schaltung Bauteil für Bauteil, mit einem Schritt Verzögerung je Gatter.

use crate::netlist::{Graph, Id, NONE, Op, eval, mask};

/// Nach so vielen Schritten ohne Ruhe gilt eine Schaltung als schwingend.
const MAX_STEPS: u32 = 20_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Oscillates;

pub struct Sim {
    pub graph: Graph,
    /// `None` bei einer Schleife ohne Register.
    order: Option<Vec<Id>>,
    values: Vec<u64>,
    inputs: Vec<u64>,
    regs: Vec<u64>,
    mems: Vec<Vec<u64>>,
    fanout: Vec<Vec<Id>>,
    pending: Vec<Id>,
    is_pending: Vec<bool>,
    changed: Vec<Id>,
    pub ticks: u64,
}

impl Sim {
    pub fn new(graph: Graph) -> Self {
        let count = graph.nodes.len();
        let mut fanout = vec![Vec::new(); count];
        for (id, node) in graph.nodes.iter().enumerate() {
            for input in node.inputs().iter().filter(|i| **i != NONE) {
                fanout[*input as usize].push(id as Id);
            }
        }
        let mut sim = Self {
            order: graph.order(0..count as Id).ok(),
            values: vec![0; count],
            inputs: vec![0; graph.inputs.len()],
            regs: graph.regs.iter().map(|r| r.init).collect(),
            mems: graph.mems.iter().map(|m| filled(&m.init, m.depth)).collect(),
            fanout,
            pending: (0..count as Id).collect(),
            is_pending: vec![true; count],
            changed: Vec::new(),
            ticks: 0,
            graph,
        };
        // Der Anfangszustand soll ruhig sein. Schwingt die Schaltung, zeigt es der erste Schritt.
        let _ = sim.settle();
        sim
    }

    pub fn has_loop(&self) -> bool {
        self.order.is_none()
    }

    pub fn value(&self, id: Id) -> u64 {
        self.values[id as usize]
    }

    pub fn output(&self, index: usize) -> u64 {
        self.value(self.graph.outputs[index].id)
    }

    pub fn regs(&self) -> &[u64] {
        &self.regs
    }

    pub fn mem(&self, index: usize) -> &[u64] {
        &self.mems[index]
    }

    pub fn inputs(&self) -> &[u64] {
        &self.inputs
    }

    /// Bauteile, deren Wert sich im letzten Schritt geändert hat.
    pub fn changed(&self) -> &[Id] {
        &self.changed
    }

    pub fn is_settled(&self) -> bool {
        self.pending.is_empty()
    }

    pub fn set_input(&mut self, index: usize, value: u64) {
        let value = value & mask(self.graph.inputs[index].width);
        if self.inputs[index] != value {
            self.inputs[index] = value;
            self.mark(self.graph.inputs[index].id);
        }
    }

    /// Übernimmt den Stand aus dem Volldampf.
    pub fn load_state(&mut self, regs: &[u64], mems: Vec<Vec<u64>>, ticks: u64) -> Result<(), Oscillates> {
        self.regs.copy_from_slice(regs);
        self.mems = mems;
        self.ticks = ticks;
        self.pending.clear();
        for id in 0..self.values.len() as Id {
            self.is_pending[id as usize] = false;
            self.mark(id);
        }
        self.settle()
    }

    fn mark(&mut self, id: Id) {
        if !std::mem::replace(&mut self.is_pending[id as usize], true) {
            self.pending.push(id);
        }
    }

    fn compute(&self, id: Id) -> u64 {
        let node = self.graph.node(id);
        let mut args = [0; 3];
        let mut widths = [0; 3];
        for (index, input) in node.inputs().iter().enumerate() {
            args[index] = self.values[*input as usize];
            widths[index] = self.graph.width(*input);
        }
        match node.op {
            Op::Input(index) => self.inputs[index as usize],
            Op::Reg(index) => self.regs[index as usize],
            Op::Read(mem) => self.mems[mem as usize].get(args[0] as usize).copied().unwrap_or(0),
            op => eval(op, node.width, args, widths),
        }
    }

    /// Ein Gatterschritt: Alle wartenden Bauteile schalten gleichzeitig. `false`, wenn Ruhe herrscht.
    pub fn step(&mut self) -> bool {
        self.changed.clear();
        if self.pending.is_empty() {
            return false;
        }
        let pending = std::mem::take(&mut self.pending);
        let results: Vec<(Id, u64)> = pending.iter().map(|id| (*id, self.compute(*id))).collect();
        for (id, _) in &results {
            self.is_pending[*id as usize] = false;
        }
        for (id, value) in results {
            self.change(id, value);
        }
        !self.pending.is_empty()
    }

    /// Setzt einen Wert. Reine Verdrahtung dahinter folgt sofort, Bauteile erst im nächsten Schritt.
    fn change(&mut self, id: Id, value: u64) {
        let mut stack = vec![(id, value)];
        while let Some((id, value)) = stack.pop() {
            if self.values[id as usize] == value {
                continue;
            }
            self.values[id as usize] = value;
            self.changed.push(id);
            for index in 0..self.fanout[id as usize].len() {
                let next = self.fanout[id as usize][index];
                if self.graph.node(next).op.is_wiring() {
                    stack.push((next, self.compute(next)));
                } else {
                    self.mark(next);
                }
            }
        }
    }

    /// Rechnet, bis sich nichts mehr ändert.
    pub fn settle(&mut self) -> Result<(), Oscillates> {
        if let Some(order) = self.order.take() {
            for &id in &order {
                self.values[id as usize] = self.compute(id);
            }
            self.order = Some(order);
            for id in std::mem::take(&mut self.pending) {
                self.is_pending[id as usize] = false;
            }
            return Ok(());
        }
        for _ in 0..MAX_STEPS {
            if !self.step() {
                return Ok(());
            }
        }
        Err(Oscillates)
    }

    /// Taktflanke: Register und Speicher übernehmen ihre neuen Werte.
    pub fn clock(&mut self) {
        let next: Vec<u64> = self.graph.regs.iter().map(|r| self.values[r.next as usize]).collect();
        let mut writes = Vec::new();
        for (index, mem) in self.graph.mems.iter().enumerate() {
            for port in &mem.writes {
                if self.values[port.enable as usize] != 0 {
                    writes.push((index, self.values[port.addr as usize] as usize, self.values[port.data as usize]));
                }
            }
        }
        let mut touched = vec![false; self.graph.mems.len()];
        for (mem, addr, data) in writes {
            if let Some(cell) = self.mems[mem].get_mut(addr) {
                *cell = data;
                touched[mem] = true;
            }
        }
        for id in 0..self.graph.nodes.len() as Id {
            let affected = match self.graph.node(id).op {
                Op::Reg(index) => self.regs[index as usize] != next[index as usize],
                Op::Read(mem) => touched[mem as usize],
                _ => false,
            };
            if affected {
                self.mark(id);
            }
        }
        self.regs = next;
        self.ticks += 1;
    }

    /// Ganzer Takt: Flanke und danach zur Ruhe kommen.
    pub fn tick(&mut self) -> Result<(), Oscillates> {
        self.clock();
        self.settle()
    }
}

fn filled(init: &[u64], depth: u32) -> Vec<u64> {
    let mut cells = init.to_vec();
    cells.resize(depth as usize, 0);
    cells
}
