//! Wahrheitstabellen: prüft Chips Zeile für Zeile.

use std::sync::Arc;

use serde::Serialize;

use crate::ast::{ExprKind, Test};
use crate::connect::connect;
use crate::diag::{Diagnostic, Span};
use crate::elab::elaborate;
use crate::image::load_images;
use crate::netlist::mask;
use crate::project::Project;
use crate::sim::Sim;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    pub chip: String,
    pub file: u32,
    pub span: Span,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    /// Jede Zeile ist ein Takt.
    pub clocked: bool,
    pub rows: Vec<RowResult>,
    /// Die Tabelle konnte gar nicht laufen.
    pub problem: Option<Diagnostic>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RowResult {
    pub inputs: Vec<u64>,
    pub expected: Vec<Option<u64>>,
    pub got: Vec<u64>,
    pub ok: bool,
    pub span: Span,
}

impl TestResult {
    pub fn passed(&self) -> bool {
        self.problem.is_none() && self.rows.iter().all(|r| r.ok)
    }
}

/// Läuft alle Tabellen einer Datei oder des ganzen Projekts.
pub fn run_tests(project: &Project, file: Option<u32>) -> Vec<TestResult> {
    let files = project.files.iter().enumerate().filter(|(i, _)| file.is_none_or(|f| f as usize == *i));
    files.flat_map(|(i, f)| f.ast.tests.iter().map(move |test| run_test(project, i as u32, test))).collect()
}

fn run_test(project: &Project, file: u32, test: &Test) -> TestResult {
    let mut result = TestResult {
        chip: test.chip.name.clone(),
        file,
        span: test.span,
        inputs: test.inputs.iter().map(|i| i.name.clone()).collect(),
        outputs: test.outputs.iter().map(|i| i.name.clone()).collect(),
        clocked: false,
        rows: Vec::new(),
        problem: None,
    };
    if let Err(problem) = fill(project, file, test, &mut result) {
        result.problem = Some(problem);
    }
    result
}

fn fill(project: &Project, file: u32, test: &Test, result: &mut TestResult) -> Result<(), Diagnostic> {
    let chip = project.find_chip(file, &test.chip.name, test.chip.span)?;
    let mut params = Vec::new();
    for param in &test.params {
        match param.kind {
            ExprKind::Num { value, .. } => params.push(value as i64),
            _ => return Err(Diagnostic::error(param.span, "Hier steht eine feste Zahl.")),
        }
    }
    let built = elaborate(project, chip, &params);
    if let Some(first) = built.diags.iter().find(|d| d.is_error()) {
        return Err(first.clone());
    }
    let design = built.design;
    let images: Vec<Arc<Vec<u64>>> = load_images(project, &design)?;
    let mut sim = Sim::new(connect(&design, images, false)?.graph);
    result.clocked = !design.regs.is_empty() || !design.mems.is_empty();

    let top = &design.insts[0];
    let find = |ports: &[crate::design::Port], ident: &crate::ast::Ident, what: &str| {
        ports.iter().position(|p| p.name == ident.name).ok_or_else(|| {
            Diagnostic::error(ident.span, format!("„{}“ hat keinen {what} „{}“.", test.chip.name, ident.name))
        })
    };
    let inputs = test.inputs.iter().map(|i| find(&top.inputs, i, "Eingang")).collect::<Result<Vec<_>, _>>()?;
    let outputs = test.outputs.iter().map(|o| find(&top.outputs, o, "Ausgang")).collect::<Result<Vec<_>, _>>()?;
    if let Some(port) = top.inputs.iter().enumerate().find(|(i, _)| !inputs.contains(i)).map(|(_, p)| p) {
        return Err(Diagnostic::error(test.span, format!("In der Tabelle fehlt der Eingang „{}“.", port.name)));
    }
    for row in &test.rows {
        for (slot, value) in inputs.iter().zip(&row.inputs) {
            let port = &top.inputs[*slot];
            if *value > mask(port.width) {
                let message = format!("{value} passt nicht in „{}“ mit {} Bit.", port.name, port.width);
                return Err(Diagnostic::error(row.span, message));
            }
            sim.set_input(*slot, *value);
        }
        if sim.settle().is_err() {
            return Err(Diagnostic::error(row.span, "Bei dieser Zeile schwingt die Schaltung und kommt nie zur Ruhe."));
        }
        let got: Vec<u64> = outputs.iter().map(|slot| sim.output(*slot)).collect();
        let ok = got.iter().zip(&row.outputs).all(|(got, want)| want.is_none_or(|w| w == *got));
        result.rows.push(RowResult {
            inputs: row.inputs.clone(),
            expected: row.outputs.clone(),
            got,
            ok,
            span: row.span,
        });
        if result.clocked {
            sim.clock();
        }
    }
    Ok(())
}
