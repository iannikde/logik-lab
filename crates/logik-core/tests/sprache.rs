//! Prüft die Sprache von außen: Schaltungen bauen, Tabellen rechnen, Meldungen lesen.

use logik_core::bench::run_tests;
use logik_core::connect::{connect, loop_warning};
use logik_core::elab::{default_params, elaborate};
use logik_core::project::Project;
use logik_core::sim::Sim;

fn project(files: &[(&str, &str)]) -> Project {
    Project::new(files.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect())
}

#[track_caller]
fn assert_tests_pass(files: &[(&str, &str)]) {
    let project = project(files);
    assert!(project.diags.is_empty(), "{:?}", project.diags);
    let results = run_tests(&project, None);
    assert!(!results.is_empty());
    for result in results {
        assert!(result.passed(), "{}: {:?} {:?}", result.chip, result.problem, result.rows.iter().find(|r| !r.ok));
    }
}

/// Alle Meldungen eines Chips, der allein in `a.chip` steht.
fn messages(body: &str) -> Vec<String> {
    let project = project(&[("a.chip", body)]);
    let mut all: Vec<String> = project.diags.iter().map(|d| d.message.clone()).collect();
    let chips: Vec<_> = project.chips().map(|(c, _)| c).collect();
    for chip in chips {
        let built = elaborate(&project, chip, &default_params(&project, chip));
        all.extend(built.diags.iter().map(|d| d.message.clone()));
    }
    all
}

const GATES: &str = "
chip HalfAdder { in a, b  out sum, carry
  sum = a ^ b
  carry = a & b
}
test HalfAdder {
  a b | sum carry
  0 0 | 0 0
  0 1 | 1 0
  1 0 | 1 0
  1 1 | 0 1
}
chip FullAdder { in a, b, cin  out sum, cout
  h1 = HalfAdder(a, b)
  h2 = HalfAdder(b: cin, a: h1.sum)
  sum = h2.sum
  cout = h1.carry | h2.carry
}";

#[test]
fn addierer_aus_importierten_chips() {
    assert_tests_pass(&[
        ("gatter/addierer.chip", GATES),
        (
            "rechnen/adder.chip",
            "import \"gatter/addierer\"
             chip Adder<N = 8> {
               in a[N], b[N]  out sum[N], cout
               wire c[N + 1]
               c[0] = 0
               for i in 0..N-1 {
                 fa = FullAdder(a[i], b[i], c[i])
                 sum[i] = fa.sum
                 c[i + 1] = fa.cout
               }
               cout = c[N]
             }
             test Adder { a b | sum cout
               1 2 | 3 0
               200 100 | 44 1
               255 255 | 254 1
             }
             test Adder<16> { a b | sum cout
               65535 1 | 0 1
             }",
        ),
    ]);
}

#[test]
fn operatoren_und_match() {
    assert_tests_pass(&[(
        "a.chip",
        "chip Alu { in a[8], b[8], op[3]  out y[8], zero, less, neg
           y = match op { 0 => a + b, 1 => a - b, 2 => a & b, 3 => a | b
                          4 => a ^ b, 5 => a << b[0..2], 6 => shiftSigned(a, b[0..2]), else => ~a }
           zero = y == 0
           less = a < b
           neg = lessSigned(a, b)
         }
         test Alu { a b op | y zero less neg
           5 3 0 | 8 0 0 0
           3 5 1 | 254 0 1 1
           12 10 2 | 8 0 0 0
           12 10 3 | 14 0 0 0
           7 7 4 | 0 1 0 0
           3 2 5 | 12 0 0 0
           128 1 6 | 192 0 0 1
           0x0F 0 7 | 0xF0 0 0 0
         }
         chip Bits { in a[8]  out swapped[8], wide[12], top, any1, all1, odd
           swapped = a[0..3] ++ a[4..7]
           wide = signExtend(a, 12)
           top = a[7]
           any1 = any(a)
           all1 = all(a)
           odd = parity(a)
         }
         test Bits { a | swapped wide top any1 all1 odd
           0xA5 | 0x5A 0xFA5 1 1 0 0
           0xFF | 0xFF 0xFFF 1 1 1 0
           0x07 | 0x70 0x007 0 1 0 1
         }",
    )]);
}

#[test]
fn register_und_speicher_im_takt() {
    assert_tests_pass(&[
        (
            "a.chip",
            "chip Counter { in reset, go  out value[4]
           reg count[4] = 7
           count <- reset ? 0 : count + 1 when go | reset
           value = count
         }
         test Counter { reset go | value
           0 1 | 7
           0 1 | 8
           0 0 | 9
           1 0 | 9
           0 1 | 0
           0 0 | 1
         }
         chip Store { in addr[2], data[8], write  out read[8]
           mem cells[4][8] from \"start.hex\"
           cells[addr] <- data when write
           read = cells[addr]
         }
         test Store { addr data write | read
           1 0 0 | 0x22
           1 9 1 | 0x22
           1 0 0 | 9
           3 0 0 | 0
         }",
        ),
        ("start.hex", "11 22 // Anfang\n33"),
    ]);
}

#[test]
fn latch_aus_nand_laeuft_in_der_zeitlupe() {
    let files = [(
        "a.chip",
        "chip Latch { in s, r  out q, qn
           q = nand(s, qn)
           qn = nand(r, q)
         }
         test Latch { s r | q qn
           0 1 | 1 0
           1 1 | 1 0
           1 0 | 0 1
           1 1 | 0 1
         }",
    )];
    assert_tests_pass(&files);
    let project = project(&files);
    let built = elaborate(&project, project.chips().next().expect("Chip").0, &[]);
    let connected = connect(&built.design, Vec::new(), true).expect("verbunden");
    let warning = loop_warning(&built.design, &connected).expect("Schleife");
    assert!(warning.message.contains('q'), "{}", warning.message);
}

#[test]
fn zeitlupe_zeigt_die_verzoegerung() {
    let project = project(&[("a.chip", "chip A { in a out y\n y = ~(~(~a)) }")]);
    let built = elaborate(&project, project.chips().next().expect("Chip").0, &[]);
    let mut sim = Sim::new(connect(&built.design, Vec::new(), true).expect("verbunden").graph);
    assert_eq!(sim.output(0), 1);
    sim.set_input(0, 1);
    let mut seen = Vec::new();
    while sim.step() {
        seen.push(sim.output(0));
    }
    assert_eq!(seen, vec![1, 1, 1], "Eingang und drei Gatter schalten nacheinander");
    assert_eq!(sim.output(0), 0);
}

#[test]
fn bei_registern_gewinnt_die_unterste_zeile() {
    let source = "
chip Zaehler { in an, zurueck, unten[2]  out z[4]
  reg r[4] = 5
  r <- r + 1 when an
  r[0..1] <- unten when unten != 0
  r[3] <- 1 when an & zurueck
  r <- 0 when zurueck & ~an
  z = r
}
test Zaehler {
  an zurueck unten | z
  0 0 0 | 5
  1 0 0 | 5
  1 0 1 | 6
  1 1 2 | 5
  0 0 3 | 14
  0 1 3 | 15
  1 0 0 | 0
  0 0 0 | 1
}";
    assert_tests_pass(&[("a.chip", source)]);
    let found = messages("chip A { in a out y\n reg r\n r <- 1 when a\n r <- 0\n y = r }");
    assert!(found.iter().any(|m| m.contains("Zeile darüber zählt dann nie")), "{found:?}");
}

#[test]
fn meldungen_helfen_weiter() {
    let cases = [
        ("chip A { in a, b out y\n y = a }", "Der Eingang „b“ wird nicht benutzt."),
        ("chip A { in a out y }", "Der Ausgang „y“ hat noch keinen Wert."),
        ("chip A { in a out y[4]\n y[0] = a }", "es fehlt: Bit 1 bis 3"),
        ("chip A { in a out y\n y = a\n y = ~a }", "ein zweites Mal belegt"),
        ("chip A { in a[4] out y[8]\n y = a }", "hat 8 Bit, hier kommen 4 Bit an"),
        ("chip A { in a out y\n y = aa }", "„aa“ gibt es in diesem Chip nicht."),
        ("chip A { in a[4] out y[4]\n y = a + 16 }", "Die Zahl 16 passt nicht in 4 Bit."),
        ("chip A { in a out y\n y = Aa(a) }", "Den Chip „Aa“ gibt es nicht."),
        ("chip A { in a out y\n y = A(a) }", "enthält sich selbst"),
        ("chip A { in a out y\n reg r\n r = a\n y = r }", "ist ein Register und wird mit <- belegt"),
        ("chip A { in a[2] out y\n y = match a { 0 => 1, 1 => 0 } }", "deckt nicht alle Fälle ab"),
        ("chip A { in a out y\n Screen(8, 8)\n y = a }", "gehört in den Hauptchip"),
    ];
    for (source, wanted) in cases {
        let found = messages(source);
        assert!(found.iter().any(|m| m.contains(wanted)), "„{wanted}“ fehlt in {found:?}");
    }
}
