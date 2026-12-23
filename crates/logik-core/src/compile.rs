//! Der ganze Weg vom Chip zum fertigen Modul für den Volldampf.

use serde::Serialize;

use crate::connect::{connect, loop_warning};
use crate::design::{Design, Device};
use crate::diag::Diagnostic;
use crate::elab::{default_params, elaborate};
use crate::image::load_images;
use crate::netlist::{Graph, Op};
use crate::opt::optimize;
use crate::project::{ChipRef, Project};
use crate::prove::replace_known_chips;
use crate::wasm::{Layout, generate};

/// Was der Optimierer erreicht hat.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub gates_before: u32,
    pub gates_after: u32,
    /// Bewiesene Chips und wie oft sie ersetzt wurden.
    pub proven: Vec<(String, u32)>,
}

pub struct Compiled {
    pub bytes: Vec<u8>,
    pub layout: Layout,
    pub devices: Vec<Device>,
    pub report: Report,
}

pub fn compile(project: &Project, chip: ChipRef, optimized: bool) -> Result<Compiled, Diagnostic> {
    let built = elaborate(project, chip, &default_params(project, chip));
    if let Some(error) = built.diags.into_iter().find(Diagnostic::is_error) {
        return Err(error);
    }
    let mut design = built.design;
    let span = design.insts[0].definition;
    let (graph, report) = build_graph(project, &mut design, optimized)?;
    let module = generate(&graph).map_err(|_| {
        Diagnostic::error(span, "Diese Schaltung braucht mehr als 256 MB Speicher.")
            .hint("Mache die Speicher (mem) kleiner.")
    })?;
    Ok(Compiled { bytes: module.bytes, layout: module.layout, devices: design.devices, report })
}

/// Verbindet die Schaltung und optimiert sie auf Wunsch. Schleifen sind hier ein Fehler.
pub fn build_graph(project: &Project, design: &mut Design, optimized: bool) -> Result<(Graph, Report), Diagnostic> {
    let images = load_images(project, design)?;
    let plain = connect(design, images.clone(), false)?;
    if let Some(warning) = loop_warning(design, &plain) {
        return Err(Diagnostic::error(warning.span, warning.message)
            .hint("Volldampf braucht in jeder Schleife ein Register (reg). In der Zeitlupe läuft die Schaltung."));
    }
    let gates_before = gates(&plain.graph);
    if !optimized {
        return Ok((plain.graph, Report { gates_before, gates_after: gates_before, proven: Vec::new() }));
    }
    let proven = replace_known_chips(design);
    let graph = if proven.is_empty() { plain.graph } else { connect(design, images, false)?.graph };
    let graph = optimize(&graph);
    let report = Report { gates_before, gates_after: gates(&graph), proven };
    Ok((graph, report))
}

/// Bauteile, die wirklich rechnen. Verdrahtung und feste Werte zählen nicht.
fn gates(graph: &Graph) -> u32 {
    let real = |op: Op| op.arity() > 0 && !op.is_wiring();
    let order = graph.order(graph.roots()).unwrap_or_default();
    order.iter().filter(|id| real(graph.node(**id).op)).count() as u32
}
