//! Alle mitgelieferten Projekte müssen fehlerfrei sein, ihre Tabellen bestehen und wirklich laufen.

use std::path::{Path, PathBuf};

use logik_core::bench::run_tests;
use logik_core::compile::compile;
use logik_core::design::Device;
use logik_core::elab::{default_params, elaborate};
use logik_core::project::Project;
use logik_run::Machine;
use logik_run::folder::read_project;

fn folder(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(name)
}

fn main_machine(project: &Project) -> (Machine, Vec<Device>) {
    let chip = project.chips().find(|(_, c)| c.is_main).expect("Hauptchip").0;
    let compiled = compile(project, chip, true).expect("lässt sich übersetzen");
    (Machine::new(&compiled.bytes, compiled.layout).expect("startet"), compiled.devices)
}

#[test]
fn alle_beispiele_sind_fehlerfrei() {
    for entry in std::fs::read_dir(folder("beispiele")).expect("Ordner beispiele") {
        let path = entry.expect("Eintrag").path();
        if !path.is_dir() {
            continue;
        }
        let project = read_project(&path).expect("lesbar");
        let name = path.display();
        assert!(project.diags.is_empty(), "{name}: {:?}", project.diags);
        for (chip, ast) in project.chips() {
            let built = elaborate(&project, chip, &default_params(&project, chip));
            assert!(built.diags.is_empty(), "{name}, {}: {:?}", ast.name.name, built.diags);
        }
        for test in run_tests(&project, None) {
            assert!(test.passed(), "{name}, {}: {:?}", test.chip, test.rows.iter().find(|r| !r.ok));
        }
        main_machine(&project);
    }
}

#[test]
fn betriebssystem_rechnet_auf_dem_prozessor_aus_nand() {
    let project = read_project(&folder("beispiele/mini16-computer")).expect("lesbar");
    let (mut machine, devices) = main_machine(&project);
    let Some(&Device::TextScreen { mem, start, .. }) = devices.iter().find(|d| matches!(d, Device::TextScreen { .. }))
    else {
        panic!("Bildschirm fehlt")
    };
    let Some(&Device::Keyboard { code, count, .. }) = devices.iter().find(|d| matches!(d, Device::Keyboard { .. }))
    else {
        panic!("Tastatur fehlt")
    };
    machine.run(200_000).expect("läuft");
    for (index, key) in "rechne 6*7\nrechne 100 / 7\n".chars().enumerate() {
        machine.set_input(code as usize, key as u64);
        machine.set_input(count as usize, index as u64 + 1);
        machine.run(100_000).expect("läuft");
    }
    let cells = machine.mem(mem as usize);
    let line = |row: usize| {
        let from = start as usize + row * 40;
        let text: String = cells[from..from + 40].iter().map(|c| ((c & 0xff) as u8).max(b' ') as char).collect();
        text.trim_end().to_string()
    };
    assert_eq!([line(3), line(4), line(5), line(6)], ["> rechne 6*7", "42", "> rechne 100 / 7", "14"]);
}

#[test]
fn prozessor_und_grafikkarte_malen_dasselbe_muster() {
    let project = read_project(&folder("beispiele/grafikkarte")).expect("lesbar");
    let paint = |button: usize| {
        let (mut machine, devices) = main_machine(&project);
        let buttons: Vec<u32> = devices
            .iter()
            .filter_map(|d| if let Device::Button { input, .. } = d { Some(*input) } else { None })
            .collect();
        machine.set_input(buttons[button] as usize, 1);
        machine.run(400_000).expect("läuft");
        let ticks = *machine.outputs().expect("läuft").last().expect("Stoppuhr");
        let Some(Device::Screen { mem, .. }) = devices.iter().find(|d| matches!(d, Device::Screen { .. })) else {
            panic!("Bildschirm fehlt")
        };
        (machine.mem(*mem as usize), ticks)
    };
    let ((by_cpu, slow), (by_gpu, fast)) = (paint(0), paint(1));
    assert!(by_cpu == by_gpu, "Die Bilder sind verschieden");
    assert!(slow > fast * 8, "Prozessor {slow} Takte, Grafikkarte {fast} Takte");
    println!("Prozessor {slow} Takte, Grafikkarte {fast} Takte");
}
