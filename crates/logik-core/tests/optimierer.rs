//! Prüft, dass der Optimierer in selbst gebauten Gattern die eigentliche Rechnung wiederfindet.

use logik_core::compile::build_graph;
use logik_core::elab::{default_params, elaborate};
use logik_core::netlist::{Graph, Op};
use logik_core::opt::optimize;
use logik_core::project::Project;
use logik_core::sim::Sim;

const NAND_ADDER: &str = "
chip Xor2 { in a, b  out y
  n = nand(a, b)
  y = nand(nand(a, n), nand(b, n))
}
chip Voll { in a, b, c  out s, u
  x = Xor2(a, b)
  y = Xor2(x.y, c)
  s = y.y
  u = nand(nand(a, b), nand(x.y, c))
}
chip Plus<N = 32> { in a[N], b[N]  out s[N], u
  wire c[N + 1]
  c[0] = 0
  for i in 0..N-1 {
    v = Voll(a[i], b[i], c[i])
    s[i] = v.s
    c[i + 1] = v.u
  }
  u = c[N]
}";

fn graph(source: &str, chip: &str) -> (Graph, Vec<(String, u32)>) {
    let project = Project::new([("a.chip".to_string(), source.to_string())].into());
    assert!(project.diags.is_empty(), "{:?}", project.diags);
    let chip = project.chips().find(|(_, c)| c.name.name == chip).expect("Chip").0;
    let mut built = elaborate(&project, chip, &default_params(&project, chip));
    assert!(!built.diags.iter().any(|d| d.is_error()), "{:?}", built.diags);
    let (graph, report) = build_graph(&project, &mut built.design, true).expect("ohne Schleife");
    (graph, report.proven)
}

fn count(graph: &Graph, wanted: impl Fn(Op) -> bool) -> usize {
    graph.nodes.iter().filter(|n| wanted(n.op)).count()
}

fn parts(graph: &Graph) -> usize {
    count(graph, |op| op.arity() > 0 && !op.is_wiring())
}

#[test]
fn addierer_aus_nand_wird_bewiesen_und_ersetzt() {
    let source =
        format!("{NAND_ADDER}\nchip Oben {{ in a[32], b[32] out s[32], u\n p = Plus(a, b)\n s = p.s\n u = p.u }}");
    let (graph, proven) = graph(&source, "Oben");
    assert_eq!(proven, vec![("Plus".to_string(), 1)]);
    assert!(parts(&graph) <= 2, "{:?}", graph.nodes);
}

#[test]
fn ein_versteckter_fehler_verhindert_den_beweis() {
    // Nur wenn beide Eingänge ganz bestimmte Werte haben, ist das Ergebnis anders.
    let source = format!(
        "{NAND_ADDER}\nchip Fast {{ in a[32], b[32] out s[32]\n p = Plus(a, b)\n
           falle = a == 123456789 & b == 987654321\n s = p.s ^ extend(falle, 32) }}
         chip Oben {{ in a[32], b[32] out s[32]\n f = Fast(a, b)\n s = f.s }}"
    );
    let (graph, proven) = graph(&source, "Oben");
    assert!(!proven.iter().any(|(name, _)| name == "Fast"));
    let mut sim = Sim::new(graph);
    sim.set_input(0, 123_456_789);
    sim.set_input(1, 987_654_321);
    sim.settle().expect("ohne Schleife");
    assert_eq!(sim.output(0), (123_456_789 + 987_654_321) ^ 1);
}

#[test]
fn gatter_nebeneinander_werden_eine_rechnung() {
    let (graph, _) = graph(
        "chip Oben { in a[16], b[16], s  out y[16], z[16]
           for i in 0..15 {
             y[i] = (s & a[i]) | (~s & b[i])
             z[i] = ~(a[i] & b[i])
           } }",
        "Oben",
    );
    assert_eq!(count(&graph, |op| op == Op::Mux), 1, "{:?}", graph.nodes);
    assert!(parts(&graph) <= 3, "{:?}", graph.nodes);
}

#[test]
fn addierer_aus_logik_wird_ohne_beweis_erkannt() {
    // Direkt im Hauptchip, hier gibt es keinen eigenen Chip zum Beweisen.
    let (graph, _) = graph(
        "chip Oben { in a[24], b[24]  out s[24]
           wire c[25]
           c[0] = 0
           for i in 0..23 {
             s[i] = a[i] ^ b[i] ^ c[i]
             c[i + 1] = (a[i] & b[i]) | ((a[i] ^ b[i]) & c[i])
           } }",
        "Oben",
    );
    assert_eq!(count(&graph, |op| op == Op::Add), 1, "{:?}", graph.nodes);
    assert_eq!(parts(&graph), 1, "{:?}", graph.nodes);
}

#[test]
fn bekannte_teile_werden_erkannt() {
    let sources = [
        (
            "Gleich",
            "in a[16], b[16] out y\n wire g[16]\n for i in 0..15 { g[i] = ~(a[i] ^ b[i]) }\n y = all(g)",
            Op::Eq,
        ),
        (
            "Weiche",
            "in s, a[16], b[16] out y[16]\n for i in 0..15 { y[i] = nand(nand(s, a[i]), nand(~s, b[i])) }",
            Op::Mux,
        ),
        ("Kleiner", "in a[16], b[16] out y\n y = ((extend(a, 17) + extend(~b, 17) + 1) >> 16) == 0", Op::Lt),
    ];
    for (name, body, op) in sources {
        let ports = body.split("out").next().unwrap_or_default();
        let width = if name == "Weiche" { "[16]" } else { "" };
        let names = if name == "Weiche" { "s, a, b" } else { "a, b" };
        let source =
            format!("chip {name} {{ {body} }}\nchip Oben {{ {ports} out y{width}\n t = {name}({names})\n y = t.y }}");
        let (graph, proven) = graph(&source, "Oben");
        assert_eq!(proven.len(), 1, "{name}");
        assert_eq!(count(&graph, |o| o == op), 1, "{name}: {:?}", graph.nodes);
        assert_eq!(parts(&graph), 1, "{name}: {:?}", graph.nodes);
    }
}

#[test]
fn zweimal_optimieren_aendert_nichts_mehr_am_ergebnis() {
    let (graph, _) =
        graph(&format!("{NAND_ADDER}\nchip Oben {{ in a[32], b[32] out s[32]\n p = Plus(a, b)\n s = p.s }}"), "Oben");
    assert_eq!(parts(&optimize(&graph)), parts(&graph));
}
