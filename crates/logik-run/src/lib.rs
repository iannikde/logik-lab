//! Führt übersetzte Schaltungen ohne Browser aus.

pub mod folder;

use logik_core::netlist::mask;
use logik_core::wasm::Layout;
use wasmtime::{Engine, Instance, Memory, Module, Store, TypedFunc};

#[derive(Debug, thiserror::Error)]
#[error("Das Modul ließ sich nicht starten: {0}")]
pub struct RunError(String);

impl From<wasmtime::Error> for RunError {
    fn from(error: wasmtime::Error) -> Self {
        RunError(format!("{error:#}"))
    }
}

/// Eine laufende Schaltung im Volldampf.
pub struct Machine {
    store: Store<()>,
    memory: Memory,
    run: TypedFunc<u32, ()>,
    peek: TypedFunc<(), ()>,
    layout: Layout,
}

impl Machine {
    pub fn new(bytes: &[u8], layout: Layout) -> Result<Self, RunError> {
        let engine = Engine::default();
        let module = Module::new(&engine, bytes)?;
        let mut store = Store::new(&engine, ());
        let instance = Instance::new(&mut store, &module, &[])?;
        let memory =
            instance.get_memory(&mut store, "memory").ok_or_else(|| RunError("Der Speicher fehlt.".to_string()))?;
        let run = instance.get_typed_func(&mut store, "run")?;
        let peek = instance.get_typed_func(&mut store, "peek")?;
        Ok(Self { store, memory, run, peek, layout })
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn set_input(&mut self, index: usize, value: u64) {
        let slot = &self.layout.inputs[index];
        let value = value & mask(slot.width);
        let at = slot.offset as usize;
        self.memory.data_mut(&mut self.store)[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }

    pub fn run(&mut self, ticks: u32) -> Result<(), RunError> {
        Ok(self.run.call(&mut self.store, ticks)?)
    }

    /// Rechnet die Ausgänge für den jetzigen Stand aus.
    pub fn outputs(&mut self) -> Result<Vec<u64>, RunError> {
        self.peek.call(&mut self.store, ())?;
        Ok(self.layout.outputs.iter().map(|s| self.number(s.offset, 8)).collect())
    }

    pub fn regs(&self) -> Vec<u64> {
        self.layout.regs.iter().map(|s| self.number(s.offset, 8)).collect()
    }

    pub fn mem(&self, index: usize) -> Vec<u64> {
        let cells = &self.layout.mems[index];
        (0..cells.depth).map(|i| self.number(cells.offset + i * cells.cell_bytes, cells.cell_bytes)).collect()
    }

    fn number(&self, offset: u32, bytes: u32) -> u64 {
        let mut all = [0; 8];
        let from = offset as usize;
        all[..bytes as usize].copy_from_slice(&self.memory.data(&self.store)[from..from + bytes as usize]);
        u64::from_le_bytes(all)
    }
}
