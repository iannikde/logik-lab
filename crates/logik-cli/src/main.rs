//! Logik-Lab auf der Kommandozeile.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, bail};
use logik_core::bench::run_tests;
use logik_core::compile::{Compiled, compile};
use logik_core::design::Device;
use logik_core::diag::{Diagnostic, Severity, position};
use logik_core::elab::{default_params, elaborate};
use logik_core::project::{ChipRef, Project};
use logik_run::Machine;
use logik_run::folder::read_project;

const HELP: &str = "\
Logik-Lab auf der Kommandozeile

  logiklab pruefen   <ordner>                 sucht Fehler in allen Chips
  logiklab testen    <ordner>                 rechnet alle Wahrheitstabellen nach
  logiklab ausfuehren <ordner> [--chip Name] [--takte Zahl] [--tasten Text]
                                              lässt den Hauptchip laufen und zeigt das Ergebnis
  logiklab messen    <ordner> [--chip Name]   misst das Tempo mit und ohne Optimierer
  logiklab bauen     <ordner> <datei.wasm> [--chip Name]
                                              schreibt das fertige WebAssembly-Modul";

/// So lange misst eine Messung.
const MEASURE: Duration = Duration::from_millis(1500);
/// So viele Takte hat ein Programm Zeit, eine Taste zu verarbeiten.
const TICKS_PER_KEY: u32 = 200_000;

struct Options {
    folder: PathBuf,
    rest: Vec<String>,
    chip: Option<String>,
    ticks: u32,
    keys: String,
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let result = match options(args) {
        _ if command.is_empty() || command == "hilfe" || command == "--help" => {
            println!("{HELP}");
            Ok(true)
        }
        Err(error) => Err(error),
        Ok(options) => match command.as_str() {
            "pruefen" => check(&options),
            "testen" => test(&options),
            "ausfuehren" => run(&options),
            "messen" => measure(&options),
            "bauen" => build(&options),
            _ => Err(anyhow!("„{command}“ kenne ich nicht.\n\n{HELP}")),
        },
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

fn options(args: impl Iterator<Item = String>) -> Result<Options> {
    let mut options =
        Options { folder: PathBuf::from("."), rest: Vec::new(), chip: None, ticks: 1_000_000, keys: String::new() };
    let mut plain = Vec::new();
    let mut args = args;
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| anyhow!("Nach „{arg}“ fehlt die Angabe."));
        match arg.as_str() {
            "--chip" => options.chip = Some(value()?),
            "--tasten" => options.keys = value()?.replace("\\n", "\n"),
            "--takte" => {
                let text = value()?;
                options.ticks = text.replace('_', "").parse().map_err(|_| anyhow!("„{text}“ ist keine Zahl."))?;
            }
            _ => plain.push(arg),
        }
    }
    let mut plain = plain.into_iter();
    if let Some(folder) = plain.next() {
        options.folder = PathBuf::from(folder);
    }
    options.rest = plain.collect();
    Ok(options)
}

// -------------------------------------------------------------------- Befehle

fn check(options: &Options) -> Result<bool> {
    let project = read_project(&options.folder)?;
    let mut diags = project.diags.clone();
    for (chip, _) in project.chips() {
        for diag in elaborate(&project, chip, &default_params(&project, chip)).diags {
            if !diags.contains(&diag) {
                diags.push(diag);
            }
        }
    }
    diags.iter().for_each(|d| print_diagnostic(&project, d));
    let errors = diags.iter().filter(|d| d.is_error()).count();
    println!("{} Chips geprüft, {errors} Fehler, {} Hinweise", project.chips().count(), diags.len() - errors);
    Ok(errors == 0)
}

fn test(options: &Options) -> Result<bool> {
    let project = read_project(&options.folder)?;
    if project.diags.iter().any(Diagnostic::is_error) {
        project.diags.iter().for_each(|d| print_diagnostic(&project, d));
        return Ok(false);
    }
    let results = run_tests(&project, None);
    for result in &results {
        let good = result.rows.iter().filter(|r| r.ok).count();
        let mark = if result.passed() { "ok    " } else { "FALSCH" };
        println!("{mark} {:<20} {good} von {} Zeilen", result.chip, result.rows.len());
        if let Some(problem) = &result.problem {
            print_diagnostic(&project, problem);
        }
        for row in result.rows.iter().filter(|r| !r.ok) {
            let (line, _) = position(&project.files[row.span.file as usize].text, row.span.start);
            println!("       Zeile {line}: {:?} ergibt {:?}, erwartet {:?}", row.inputs, row.got, row.expected);
        }
    }
    let passed = results.iter().filter(|r| r.passed()).count();
    println!("{passed} von {} Tabellen stimmen", results.len());
    Ok(passed == results.len())
}

fn run(options: &Options) -> Result<bool> {
    let (project, chip) = open_main(options)?;
    let compiled = compile_or_print(&project, chip, true)?;
    let devices = compiled.devices.clone();
    let mut machine = Machine::new(&compiled.bytes, compiled.layout)?;
    machine.run(options.ticks)?;
    for (index, key) in options.keys.chars().enumerate() {
        for device in &devices {
            if let Device::Keyboard { code, count, .. } = device {
                machine.set_input(*code as usize, if key == '\n' { 10 } else { key as u64 });
                machine.set_input(*count as usize, index as u64 + 1);
            }
        }
        machine.run(TICKS_PER_KEY)?;
    }
    let outputs = machine.outputs()?;
    for (slot, value) in machine.layout().outputs.iter().zip(&outputs) {
        println!("{} = {value}", slot.name);
    }
    for device in &devices {
        if let Device::TextScreen { mem, columns, rows, start } = device {
            let cells = machine.mem(*mem as usize);
            println!("+{}+", "-".repeat(*columns as usize));
            for row in 0..*rows {
                let from = (start + row * columns) as usize;
                let line = cells.iter().skip(from).take(*columns as usize).map(|c| visible(*c));
                println!("|{}|", line.collect::<String>());
            }
            println!("+{}+", "-".repeat(*columns as usize));
        }
    }
    Ok(true)
}

fn visible(cell: u64) -> char {
    match (cell & 0xff) as u8 as char {
        c if c.is_control() => ' ',
        c => c,
    }
}

fn measure(options: &Options) -> Result<bool> {
    let (project, chip) = open_main(options)?;
    for optimized in [false, true] {
        let start = Instant::now();
        let compiled = compile_or_print(&project, chip, optimized)?;
        let translated = start.elapsed();
        let report = compiled.report.clone();
        let size = compiled.bytes.len();
        let mut machine = Machine::new(&compiled.bytes, compiled.layout)?;
        let ready = start.elapsed();
        let speed = speed(&mut machine)?;
        let title = if optimized { "mit Optimierer" } else { "ohne Optimierer" };
        println!(
            "{title:<16} {:>10} Takte/s  {:>6} Bauteile  {:>7} Bytes  übersetzt in {:.0} ms, bereit nach {:.0} ms",
            readable(speed),
            report.gates_after,
            size,
            translated.as_secs_f64() * 1e3,
            ready.as_secs_f64() * 1e3
        );
        if optimized && !report.proven.is_empty() {
            let names: Vec<String> = report.proven.iter().map(|(name, count)| format!("{count}× {name}")).collect();
            println!("  bewiesen und ersetzt: {}", names.join(", "));
        }
    }
    Ok(true)
}

/// Takte je Sekunde, gemessen nach einer Aufwärmzeit.
fn speed(machine: &mut Machine) -> Result<f64> {
    let mut batch = 1u32;
    loop {
        let start = Instant::now();
        machine.run(batch)?;
        if start.elapsed() > Duration::from_millis(20) || batch > u32::MAX / 4 {
            break;
        }
        batch *= 2;
    }
    let start = Instant::now();
    let mut ticks = 0u64;
    while start.elapsed() < MEASURE {
        machine.run(batch)?;
        ticks += u64::from(batch);
    }
    Ok(ticks as f64 / start.elapsed().as_secs_f64())
}

fn readable(value: f64) -> String {
    match value {
        v if v >= 1e6 => format!("{:.1} Mio.", v / 1e6),
        v if v >= 1e3 => format!("{:.1} Tsd.", v / 1e3),
        v => format!("{v:.0}"),
    }
}

fn build(options: &Options) -> Result<bool> {
    let Some(target) = options.rest.first() else {
        bail!("Es fehlt der Name der Zieldatei, zum Beispiel rechner.wasm")
    };
    let (project, chip) = open_main(options)?;
    let compiled = compile_or_print(&project, chip, true)?;
    std::fs::write(target, &compiled.bytes)?;
    println!("{target}: {} Bytes", compiled.bytes.len());
    Ok(true)
}

// -------------------------------------------------------------------- Gemeinsames

fn open_main(options: &Options) -> Result<(Project, ChipRef)> {
    let project = read_project(&options.folder)?;
    if project.diags.iter().any(Diagnostic::is_error) {
        project.diags.iter().for_each(|d| print_diagnostic(&project, d));
        bail!("Das Projekt hat noch Fehler.");
    }
    let found = match &options.chip {
        Some(name) => project.chips().find(|(_, c)| c.name.name == *name).map(|(r, _)| r),
        None => project.chips().find(|(_, c)| c.is_main).map(|(r, _)| r),
    };
    match found {
        Some(chip) => Ok((project, chip)),
        None => bail!("Diesen Chip gibt es nicht. Ein Hauptchip beginnt mit „main chip“."),
    }
}

fn compile_or_print(project: &Project, chip: ChipRef, optimized: bool) -> Result<Compiled> {
    compile(project, chip, optimized).map_err(|diag| {
        print_diagnostic(project, &diag);
        anyhow!("Der Chip lässt sich noch nicht starten.")
    })
}

fn print_diagnostic(project: &Project, diag: &Diagnostic) {
    let Some(file) = project.files.get(diag.span.file as usize) else {
        return println!("{}", diag.message);
    };
    let (line, column) = position(&file.text, diag.span.start);
    let kind = if diag.severity == Severity::Error { "Fehler" } else { "Hinweis" };
    println!("{}:{line}:{column}: {kind}: {}", file.path, diag.message);
    if let Some(hint) = &diag.hint {
        println!("    {hint}");
    }
}
