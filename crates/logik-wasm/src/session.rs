//! Eine Sitzung: das geöffnete Projekt, die laufende Zeitlupe und der gezeigte Schaltplan.

use std::collections::{BTreeMap, BTreeSet};

use logik_core::asm::{ASM_ENDING, ISA_ENDING, assemble_all, parse_isa};
use logik_core::bench::{TestResult, run_tests};
use logik_core::compile::compile;
use logik_core::connect::{connect, loop_warning};
use logik_core::design::{Design, InstId, Port};
use logik_core::diag::Diagnostic;
use logik_core::elab::{default_params, elaborate};
use logik_core::image::load_images;
use logik_core::netlist::{Id, NONE, Op, mask};
use logik_core::project::{ChipRef, Project};
use logik_core::schematic::{Schematic, draw, value_of};
use logik_core::sim::Sim;
use logik_core::wasm::Layout;
use serde_json::{Value, json};

use crate::reply::{diagnostic, number, numbers, parse_number, span};

/// Mehr Eingangsbits zeigt eine erzeugte Wahrheitstabelle nicht, das wären schon 256 Zeilen.
const MAX_TABLE_BITS: u32 = 8;

#[derive(Default)]
pub struct Reply {
    pub text: Vec<u8>,
    pub bytes: Vec<u8>,
}

/// Der gerade geöffnete Chip.
struct Open {
    chip: ChipRef,
    design: Design,
    /// Fehlt, solange der Chip Fehler hat.
    sim: Option<Running>,
    view: InstId,
    drawn: Schematic,
    /// Aufteilung des Speichers im zuletzt übersetzten Modul.
    layout: Layout,
}

struct Running {
    sim: Sim,
    of: Vec<Id>,
    oscillates: bool,
}

#[derive(Default)]
pub struct Session {
    project: Option<Project>,
    open: Option<Open>,
}

type Answer = Result<Value, String>;

impl Session {
    pub fn handle(&mut self, text: &[u8], bytes: &[u8]) -> Reply {
        let mut out = Vec::new();
        let answer = serde_json::from_slice::<Value>(text)
            .map_err(|error| format!("Der Auftrag ist kein gültiges JSON: {error}"))
            .and_then(|request| self.dispatch(&request, bytes, &mut out));
        let answer = match answer {
            Ok(value) => json!({ "ok": value }),
            Err(message) => json!({ "error": message }),
        };
        Reply { text: answer.to_string().into_bytes(), bytes: out }
    }

    fn dispatch(&mut self, request: &Value, bytes: &[u8], out: &mut Vec<u8>) -> Answer {
        let command = request["cmd"].as_str().unwrap_or_default();
        match command {
            "check" => Ok(self.check(files(&request["files"])?)),
            "test" => self.test(request["file"].as_str()),
            "judge" => judge(files(&request["files"])?, text(request, "file")?),
            "assemble" => self.assemble(text(request, "file")?),
            "open" => self.open(text(request, "file")?, text(request, "chip")?),
            "view" => self.view(request["inst"].as_u64().unwrap_or(0) as InstId),
            "set" => self.set(&request["values"]),
            "run" => self.run(text(request, "kind")?, request["count"].as_u64().unwrap_or(1)),
            "state" => self.state(),
            "reset" => self.reset(),
            "cells" => self.cells(request, out),
            "table" => self.table(),
            "compile" => self.compile(request["optimized"].as_bool().unwrap_or(true), out),
            "save" => self.save(out),
            "load" => self.load(bytes, request["ticks"].as_u64().unwrap_or(0)),
            _ => Err(format!("Den Auftrag „{command}“ gibt es nicht.")),
        }
    }

    fn project(&self) -> Result<&Project, String> {
        self.project.as_ref().ok_or_else(|| "Es ist noch kein Projekt geöffnet.".to_string())
    }

    fn current(&mut self) -> Result<&mut Open, String> {
        self.open.as_mut().ok_or_else(|| "Es ist noch kein Chip geöffnet.".to_string())
    }

    // ---------------------------------------------------------------- Prüfen und Testen

    fn check(&mut self, files: BTreeMap<String, String>) -> Value {
        let project = Project::new(files);
        let mut diags = project.diags.clone();
        let mut chips = Vec::new();
        for (chip, ast) in project.chips() {
            let built = elaborate(&project, chip, &default_params(&project, chip));
            let broken = built.diags.iter().any(Diagnostic::is_error);
            for diag in built.diags {
                if !diags.contains(&diag) {
                    diags.push(diag);
                }
            }
            let top = built.design.insts.first();
            let ports = |list: fn(&logik_core::design::Inst) -> &Vec<Port>| ports(top.map_or(&[], |i| list(i)));
            let params: Vec<&str> = ast.params.iter().map(|p| p.name.name.as_str()).collect();
            chips.push(json!({
                "name": ast.name.name,
                "file": project.files[chip.file as usize].path,
                "main": ast.is_main,
                "broken": broken,
                "span": span(&project, ast.name.span),
                "params": params,
                "inputs": ports(|i| &i.inputs),
                "outputs": ports(|i| &i.outputs),
                "hasDevices": !built.design.devices.is_empty(),
                "parts": parts(&built.design),
            }));
        }
        for (index, file) in project.files.iter().enumerate() {
            let found = if file.path.ends_with(ASM_ENDING) {
                assemble_all(&project, index as u32).1
            } else if file.path.ends_with(ISA_ENDING) {
                parse_isa(index as u32, &file.text).1
            } else {
                Vec::new()
            };
            diags.extend(found.into_iter().filter(|d| !project.diags.contains(d)));
        }
        let tests: usize = project.files.iter().map(|f| f.ast.tests.len()).sum();
        let diags: Vec<Value> = diags.iter().map(|d| diagnostic(&project, d)).collect();
        self.project = Some(project);
        json!({ "diagnostics": diags, "chips": chips, "tests": tests })
    }

    fn test(&self, file: Option<&str>) -> Answer {
        let project = self.project()?;
        let index = file.map(|f| find_file(project, f)).transpose()?;
        Ok(test_results(project, &run_tests(project, index)))
    }

    fn assemble(&self, file: &str) -> Answer {
        let project = self.project()?;
        let (result, _) = assemble_all(project, find_file(project, file)?);
        let listing: Vec<Value> = result
            .listing
            .iter()
            .map(|(line, address, count)| {
                let words = &result.words[*address as usize..(*address + *count) as usize];
                json!({ "line": line, "address": address, "words": numbers(words.iter().copied().take(8)) })
            })
            .collect();
        Ok(json!({ "listing": listing, "size": result.words.len(), "labels": result.labels }))
    }

    // ---------------------------------------------------------------- Zeitlupe

    fn open(&mut self, file: &str, name: &str) -> Answer {
        let project = self.project()?;
        let index = find_file(project, file)?;
        let chip = project.find_in_file(index, name).ok_or_else(|| format!("Den Chip „{name}“ gibt es nicht."))?;
        let built = elaborate(project, chip, &default_params(project, chip));
        let mut problem = built.diags.iter().find(|d| d.is_error()).cloned();
        let mut sim = None;
        let mut warning = None;
        if problem.is_none() {
            match start(project, &built.design) {
                Ok((running, found)) => {
                    sim = Some(running);
                    warning = found;
                }
                Err(error) => problem = Some(error),
            }
        }
        let design = built.design;
        if design.insts.is_empty() {
            return Err("Dieser Chip lässt sich noch nicht zeigen.".to_string());
        }
        let info = json!({
            "problem": problem.map(|d| diagnostic(project, &d)),
            "loop": warning.map(|d| diagnostic(project, &d)),
            "inputs": design.inputs.iter().map(|(name, width)| json!({ "name": name, "width": width })).collect::<Value>(),
            "outputs": design.outputs.iter().map(|(name, width, _)| json!({ "name": name, "width": width })).collect::<Value>(),
            "devices": design.devices,
            "mems": design.mems.iter().map(|m| json!({
                "name": design.full_name(m.inst, &m.name), "depth": m.depth, "width": m.width
            })).collect::<Value>(),
            "clocked": !design.regs.is_empty() || !design.mems.is_empty(),
        });
        self.open = Some(Open { chip, design, sim, view: 0, drawn: Schematic::default(), layout: Layout::default() });
        Ok(info)
    }

    fn view(&mut self, inst: InstId) -> Answer {
        let open = self.open.as_mut().ok_or("Es ist noch kein Chip geöffnet.")?;
        let project = self.project.as_ref().ok_or("Es ist noch kein Projekt geöffnet.")?;
        if inst as usize >= open.design.insts.len() {
            return Err("Dieses Bauteil gibt es nicht mehr.".to_string());
        }
        open.view = inst;
        open.drawn = draw(&open.design, inst);
        let mut path = Vec::new();
        let mut current = Some(inst);
        while let Some(id) = current {
            let info = &open.design.insts[id as usize];
            path.push(json!({ "inst": id, "name": info.name, "chip": info.chip }));
            current = info.parent;
        }
        path.reverse();
        let mut drawn = serde_json::to_value(&open.drawn).map_err(|e| e.to_string())?;
        for (value, block) in drawn["blocks"].as_array_mut().into_iter().flatten().zip(&open.drawn.blocks) {
            value["span"] = span(project, block.span);
        }
        drawn["path"] = Value::Array(path);
        Ok(drawn)
    }

    fn set(&mut self, values: &Value) -> Answer {
        let running = self.current()?.sim.as_mut().ok_or("Der Chip hat noch Fehler.")?;
        for pair in values.as_array().into_iter().flatten() {
            let index = pair[0].as_u64().unwrap_or(u64::MAX) as usize;
            let value = parse_number(&pair[1]).ok_or("Ein Eingang hat keinen gültigen Wert.")?;
            if index < running.sim.inputs().len() {
                running.sim.set_input(index, value);
            }
        }
        Ok(Value::Null)
    }

    fn run(&mut self, kind: &str, count: u64) -> Answer {
        let running = self.current()?.sim.as_mut().ok_or("Der Chip hat noch Fehler.")?;
        running.oscillates = false;
        match kind {
            "settle" => running.oscillates = running.sim.settle().is_err(),
            "step" => {
                running.sim.step();
            }
            "clock" => running.sim.clock(),
            "tick" => {
                running.oscillates = running.sim.settle().is_err();
                for _ in 0..count.min(100_000) {
                    if running.oscillates {
                        break;
                    }
                    running.oscillates = running.sim.tick().is_err();
                }
            }
            _ => return Err(format!("„{kind}“ kenne ich nicht.")),
        }
        self.state()
    }

    fn state(&mut self) -> Answer {
        let open = self.current()?;
        let Some(running) = &open.sim else { return Ok(Value::Null) };
        let sim = &running.sim;
        let mut value = |id: Id| match running.of[id as usize] {
            NONE => match open.design.nodes[id as usize].op {
                Op::Const(value) => value,
                _ => 0,
            },
            node => sim.value(node),
        };
        let wires = open.drawn.wires.iter().map(|w| value_of(&open.design, w.source, &mut value) & mask(w.width));
        Ok(json!({
            "wires": numbers(wires),
            "inputs": numbers(sim.inputs().iter().copied()),
            "outputs": numbers((0..sim.graph.outputs.len()).map(|i| sim.output(i))),
            "ticks": number(sim.ticks),
            "settled": sim.is_settled(),
            "oscillates": running.oscillates,
        }))
    }

    fn reset(&mut self) -> Answer {
        let project = self.project.as_ref().ok_or("Es ist noch kein Projekt geöffnet.")?;
        let open = self.open.as_mut().ok_or("Es ist noch kein Chip geöffnet.")?;
        open.sim = start(project, &open.design).ok().map(|(running, _)| running);
        self.state()
    }

    /// Speicherinhalt als Zahlen mit 32 Bit, zum Zeichnen von Bildschirmen und für die Speicheransicht.
    fn cells(&mut self, request: &Value, out: &mut Vec<u8>) -> Answer {
        let running = self.current()?.sim.as_ref().ok_or("Der Chip hat noch Fehler.")?;
        let mem = request["mem"].as_u64().unwrap_or(0) as usize;
        if mem >= running.sim.graph.mems.len() {
            return Err("Diesen Speicher gibt es nicht.".to_string());
        }
        let start = request["start"].as_u64().unwrap_or(0) as usize;
        let count = request["count"].as_u64().unwrap_or(0) as usize;
        let cells = running.sim.mem(mem).iter().skip(start).take(count);
        out.extend(cells.flat_map(|cell| (*cell as u32).to_le_bytes()));
        Ok(Value::Null)
    }

    /// Rechnet alle Eingaben durch, solange es wenige sind.
    fn table(&mut self) -> Answer {
        let project = self.project.as_ref().ok_or("Es ist noch kein Projekt geöffnet.")?;
        let open = self.open.as_ref().ok_or("Es ist noch kein Chip geöffnet.")?;
        let (mut running, _) = start(project, &open.design).map_err(|d| d.message)?;
        let sim = &mut running.sim;
        let widths: Vec<u32> = sim.graph.inputs.iter().map(|p| p.width).collect();
        let total: u32 = widths.iter().sum();
        let fits = total <= MAX_TABLE_BITS && sim.graph.regs.is_empty() && sim.graph.mems.is_empty();
        if !fits || sim.has_loop() || widths.is_empty() {
            return Ok(Value::Null);
        }
        let mut rows = Vec::new();
        for case in 0..1u64 << total {
            let mut left = total;
            let mut row = Vec::new();
            for (index, width) in widths.iter().enumerate() {
                left -= width;
                let value = case >> left & mask(*width);
                sim.set_input(index, value);
                row.push(value);
            }
            // Ohne Schleife kommt die Schaltung immer zur Ruhe.
            let _ = sim.settle();
            let outputs = (0..sim.graph.outputs.len()).map(|i| sim.output(i));
            rows.push(json!({ "inputs": numbers(row), "outputs": numbers(outputs) }));
        }
        Ok(Value::Array(rows))
    }

    // ---------------------------------------------------------------- Volldampf

    fn compile(&mut self, optimized: bool, out: &mut Vec<u8>) -> Answer {
        let project = self.project.as_ref().ok_or("Es ist noch kein Projekt geöffnet.")?;
        let open = self.open.as_mut().ok_or("Es ist noch kein Chip geöffnet.")?;
        match compile(project, open.chip, optimized) {
            Err(problem) => Ok(json!({ "problem": diagnostic(project, &problem) })),
            Ok(compiled) => {
                *out = compiled.bytes;
                open.layout = compiled.layout;
                Ok(json!({ "layout": open.layout, "devices": compiled.devices, "report": compiled.report }))
            }
        }
    }

    /// Schreibt den Stand der Zeitlupe so auf, wie ihn das übersetzte Modul in seinem Speicher erwartet.
    fn save(&mut self, out: &mut Vec<u8>) -> Answer {
        let open = self.current()?;
        let sim = &open.sim.as_ref().ok_or("Der Chip hat noch Fehler.")?.sim;
        let layout = &open.layout;
        let mut put = |offset: u32, size: u32, value: u64| {
            let from = offset as usize;
            let to = from + size as usize;
            if out.len() < to {
                out.resize(to, 0);
            }
            out[from..to].copy_from_slice(&value.to_le_bytes()[..size as usize]);
        };
        for (slot, value) in layout.inputs.iter().zip(sim.inputs()).chain(layout.regs.iter().zip(sim.regs())) {
            put(slot.offset, 8, *value);
        }
        for (index, cells) in layout.mems.iter().enumerate() {
            for (i, value) in sim.mem(index).iter().enumerate() {
                put(cells.offset + i as u32 * cells.cell_bytes, cells.cell_bytes, *value);
            }
        }
        Ok(json!({ "ticks": number(sim.ticks) }))
    }

    /// Übernimmt den Speicher eines angehaltenen Moduls in die Zeitlupe.
    fn load(&mut self, bytes: &[u8], ticks: u64) -> Answer {
        let open = self.current()?;
        let running = open.sim.as_mut().ok_or("Der Chip hat noch Fehler.")?;
        let read = |offset: u32, size: u32| {
            let mut all = [0; 8];
            let from = offset as usize;
            let part = bytes.get(from..from + size as usize)?;
            all[..size as usize].copy_from_slice(part);
            Some(u64::from_le_bytes(all))
        };
        let short = "Der Speicherinhalt passt nicht zu dieser Schaltung.";
        let slots = |slots: &[logik_core::wasm::Slot]| {
            slots.iter().map(|s| read(s.offset, 8)).collect::<Option<Vec<u64>>>().ok_or(short)
        };
        let (inputs, regs) = (slots(&open.layout.inputs)?, slots(&open.layout.regs)?);
        let mut mems = Vec::new();
        for cells in &open.layout.mems {
            let values = (0..cells.depth).map(|i| read(cells.offset + i * cells.cell_bytes, cells.cell_bytes));
            mems.push(values.collect::<Option<Vec<u64>>>().ok_or(short)?);
        }
        let sim = &running.sim;
        if regs.len() != sim.regs().len() || mems.len() != sim.graph.mems.len() || inputs.len() != sim.inputs().len() {
            return Err(short.to_string());
        }
        for (index, value) in inputs.into_iter().enumerate() {
            running.sim.set_input(index, value);
        }
        running.oscillates = running.sim.load_state(&regs, mems, ticks).is_err();
        self.state()
    }
}

/// Baut die Zeitlupe für einen fehlerfreien Chip. Eine Schleife ist nur eine Warnung.
fn start(project: &Project, design: &Design) -> Result<(Running, Option<Diagnostic>), Diagnostic> {
    let images = load_images(project, design)?;
    let connected = connect(design, images, true)?;
    let warning = loop_warning(design, &connected);
    let mut sim = Sim::new(connected.graph);
    let oscillates = sim.has_loop() && !sim.is_settled() && sim.settle().is_err();
    Ok((Running { sim, of: connected.of, oscillates }, warning))
}

/// Prüft eine Aufgabe, ohne das geöffnete Projekt anzutasten.
fn judge(files: BTreeMap<String, String>, file: &str) -> Answer {
    let project = Project::new(files);
    let index = find_file(&project, file)?;
    let mut diags = project.diags.clone();
    let mut used = BTreeSet::new();
    for (chip, _) in project.chips() {
        let built = elaborate(&project, chip, &default_params(&project, chip));
        diags.extend(built.diags.iter().filter(|d| d.is_error() && !diags.contains(d)).cloned().collect::<Vec<_>>());
        used.extend(parts(&built.design));
    }
    let results = run_tests(&project, Some(index));
    let diags: Vec<Value> = diags.iter().filter(|d| d.is_error()).map(|d| diagnostic(&project, d)).collect();
    let passed = diags.is_empty() && !results.is_empty() && results.iter().all(TestResult::passed);
    Ok(json!({
        "passed": passed,
        "diagnostics": diags,
        "tests": test_results(&project, &results),
        "parts": used,
    }))
}

fn test_results(project: &Project, results: &[TestResult]) -> Value {
    let row = |row: &logik_core::bench::RowResult| {
        json!({
            "inputs": numbers(row.inputs.iter().copied()),
            "expected": row.expected.iter().map(|e| e.map_or(Value::Null, number)).collect::<Value>(),
            "got": numbers(row.got.iter().copied()),
            "ok": row.ok,
            "span": span(project, row.span),
        })
    };
    let results = results.iter().map(|r| {
        json!({
            "chip": r.chip,
            "span": span(project, r.span),
            "inputs": r.inputs,
            "outputs": r.outputs,
            "clocked": r.clocked,
            "passed": r.passed(),
            "problem": r.problem.as_ref().map(|p| diagnostic(project, p)),
            "rows": r.rows.iter().map(row).collect::<Value>(),
        })
    });
    results.collect()
}

/// Welche Rechenzeichen und Bauteile ein Chip mit allem darin benutzt.
fn parts(design: &Design) -> BTreeSet<&'static str> {
    let name = |op: Op| match op {
        Op::Not => "nicht",
        Op::And | Op::All => "und",
        Op::Or | Op::Any => "oder",
        Op::Xor | Op::Xnor | Op::Parity => "xor",
        Op::Nand => "nand",
        Op::Nor => "nor",
        Op::Add | Op::Sub | Op::Mul => "rechnen",
        Op::Shl | Op::Shr | Op::Sar => "schieben",
        Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::LtS => "vergleichen",
        Op::Mux => "wahl",
        _ => "",
    };
    let mut used: BTreeSet<&str> = design.nodes.iter().map(|n| name(n.op)).filter(|n| !n.is_empty()).collect();
    if !design.regs.is_empty() {
        used.insert("register");
    }
    if !design.mems.is_empty() {
        used.insert("speicher");
    }
    used
}

fn ports(ports: &[Port]) -> Value {
    ports.iter().map(|p| json!({ "name": p.name, "width": p.width })).collect()
}

fn files(value: &Value) -> Result<BTreeMap<String, String>, String> {
    let files = value.as_object().ok_or("Es fehlen die Dateien.")?;
    let text = |v: &Value| v.as_str().map(str::to_string).ok_or("Eine Datei hat keinen Text.");
    files.iter().map(|(path, value)| Ok((path.clone(), text(value)?))).collect()
}

fn text<'v>(request: &'v Value, name: &str) -> Result<&'v str, String> {
    request[name].as_str().ok_or_else(|| format!("Die Angabe „{name}“ fehlt."))
}

fn find_file(project: &Project, path: &str) -> Result<u32, String> {
    let found = project.files.iter().position(|f| f.path == path);
    found.map(|i| i as u32).ok_or_else(|| format!("Die Datei „{path}“ gibt es nicht."))
}
