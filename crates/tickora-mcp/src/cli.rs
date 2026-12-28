use std::env;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::doctor;
use crate::hearing::{self, Hearing};
use crate::host::{self, Host};
use crate::registry::Registry;
use crate::saved;
use crate::scenario::{self, Record, Report, Scenario};
use crate::seeds::{self, Tried};
use crate::server::Server;
use crate::session::Session;

const USAGE: &str = "usage: [--host <name>] | [doctor [--json]] | [scenario [--json] [--record | --record-alternative] [--new-hashes] [--seeds <count>] [--wav <path>] [--listen] [--sheet <path>] <file>...]";
const MALFORMED: u8 = 2;

pub fn run(registry: Registry) -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.split_first() {
        None => {
            let name = registry.default_name().unwrap_or_default().to_string();
            serve(registry, &name)
        }
        Some((flag, [name])) if flag == "--host" => serve(registry, name),
        Some((command, rest)) if command == "scenario" => scenarios(&registry, rest),
        Some((command, [])) if command == "doctor" => doctor::run(&registry, false),
        Some((command, [flag])) if command == "doctor" && flag == "--json" => {
            doctor::run(&registry, true)
        }
        Some((command, _)) if command == "doctor" => {
            eprintln!("doctor takes only --json; {USAGE}");
            ExitCode::from(MALFORMED)
        }
        Some((other, _)) => {
            eprintln!("unknown command {other:?}; {USAGE}");
            ExitCode::from(MALFORMED)
        }
    }
}

fn serve(registry: Registry, name: &str) -> ExitCode {
    let session = match Session::start(registry, name, 0) {
        Ok(session) => session,
        Err(e) => {
            eprintln!("tickora-mcp: {e}");
            return ExitCode::from(MALFORMED);
        }
    };
    match Server::new(session).serve(io::stdin().lock(), io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tickora-mcp: {e}");
            ExitCode::FAILURE
        }
    }
}

fn scenarios(registry: &Registry, args: &[String]) -> ExitCode {
    let flags = [
        "--json",
        "--record",
        "--record-alternative",
        "--new-hashes",
        "--listen",
    ];
    let split = || {
        let (wav, rest) = split_value(args, "--wav")?;
        let (sheet, rest) = split_value(&rest, "--sheet")?;
        let (count, rest) = split_value(&rest, "--seeds")?;
        let count = count.map(|count| seeds::count(&count)).transpose()?;
        Ok::<_, String>((wav, sheet, count, rest))
    };
    let (wav, sheet, count, args) = match split() {
        Ok(split) => split,
        Err(message) => {
            eprintln!("{message}; {USAGE}");
            return ExitCode::from(MALFORMED);
        }
    };
    let args = &args[..];
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    let as_json = has("--json");
    let extras = Extras {
        wav,
        sheet,
        listen: has("--listen"),
    };
    let record = match (has("--record"), has("--record-alternative")) {
        (false, false) => Record::Off,
        (true, false) => Record::Replace,
        (false, true) => Record::Alternative,
        (true, true) => {
            eprintln!("--record and --record-alternative cannot be combined; {USAGE}");
            return ExitCode::from(MALFORMED);
        }
    };
    if let Some(unknown) = args
        .iter()
        .find(|arg| arg.starts_with("--") && !flags.contains(&arg.as_str()))
    {
        eprintln!("unknown option {unknown:?}; {USAGE}");
        return ExitCode::from(MALFORMED);
    }
    let files: Vec<&String> = args
        .iter()
        .filter(|arg| !flags.contains(&arg.as_str()))
        .collect();
    if files.is_empty() {
        eprintln!("no scenario files given; {USAGE}");
        return ExitCode::from(MALFORMED);
    }
    if extras.any() && files.len() > 1 {
        eprintln!("--wav, --listen and --sheet take one scenario file; {USAGE}");
        return ExitCode::from(MALFORMED);
    }
    if let Some(count) = count {
        if extras.any() || record != Record::Off {
            eprintln!("--seeds goes with --json and --new-hashes only; {USAGE}");
            return ExitCode::from(MALFORMED);
        }
        return try_seeds(registry, &files, count, as_json, has("--new-hashes"));
    }
    let mut worst = 0;
    let mut reports = Vec::new();
    for file in files {
        let outcome = scenario::load(Path::new(file)).and_then(|scenario| {
            let mut host = registry.create_for(scenario.host.as_deref(), scenario.seed)?;
            let (mut report, heard) = run_file(host.as_mut(), &scenario, record, &extras, file)?;
            if has("--new-hashes") && write_new_hashes(Path::new(file), &mut report)? && !as_json {
                println!("WROTE {file}");
            }
            Ok((report, heard))
        });
        let code = match &outcome {
            Ok((report, _)) if report.passed => 0,
            Ok(_) => 1,
            Err(_) => MALFORMED,
        };
        worst = worst.max(code);
        if as_json {
            reports.push(match outcome {
                Ok((report, heard)) => {
                    let mut entry = json!({ "file": file, "report": report.to_json() });
                    if let Some(path) = &extras.wav {
                        entry["wav"] = json!(path);
                    }
                    if let Some(path) = &extras.sheet {
                        entry["sheet"] = json!(path);
                    }
                    if let Some(heard) = heard {
                        entry["hearing"] = heard.to_json();
                    }
                    entry
                }
                Err(error) => json!({ "file": file, "error": error }),
            });
        } else {
            match outcome {
                Ok((report, heard)) => {
                    for path in [&extras.wav, &extras.sheet].into_iter().flatten() {
                        println!("WROTE {path}");
                    }
                    print_report(file, &report);
                    if let Some(heard) = heard.filter(|_| extras.listen) {
                        println!("{}", heard.text());
                    }
                }
                Err(error) => println!("ERROR {file}: {error}"),
            }
        }
    }
    if as_json {
        println!("{}", Value::Array(reports));
    }
    ExitCode::from(worst)
}

fn try_seeds(
    registry: &Registry,
    files: &[&String],
    count: u64,
    as_json: bool,
    writes: bool,
) -> ExitCode {
    let mut worst = 0;
    let mut reports = Vec::new();
    for file in files {
        let path = Path::new(file);
        let outcome = scenario::load(path).and_then(|scenario| {
            let mut host = registry.create_for(scenario.host.as_deref(), scenario.seed)?;
            let tried = Tried::new(host.as_mut(), &scenario, count)?;
            let written = if writes { tried.write(path)? } else { None };
            Ok((tried, written))
        });
        worst = worst.max(match &outcome {
            Ok((tried, _)) if tried.found() => 0,
            Ok(_) => 1,
            Err(_) => MALFORMED,
        });
        match outcome {
            Ok((tried, written)) if as_json => reports.push(json!({
                "file": file, "seeds": tried.to_json(), "written": written,
            })),
            Err(error) if as_json => reports.push(json!({ "file": file, "error": error })),
            Ok((tried, written)) => {
                println!("SEEDS {file}: {}", tried.text());
                if let Some(seed) = written {
                    println!("WROTE {file}: seed {seed}");
                }
            }
            Err(error) => println!("ERROR {file}: {error}"),
        }
    }
    if as_json {
        println!("{}", Value::Array(reports));
    }
    ExitCode::from(worst)
}

fn run_file(
    host: &mut dyn Host,
    scenario: &Scenario,
    record: Record,
    extras: &Extras,
    file: &str,
) -> Result<(Report, Option<Hearing>), String> {
    let report = scenario::run_recording(host, scenario, record)?;
    let heard = extras.finish(host, file)?;
    Ok((report, heard))
}

fn write_new_hashes(file: &Path, report: &mut Report) -> Result<bool, String> {
    if report.passed || !seeds::only_hashes_differ(report) {
        return Ok(false);
    }
    let cannot =
        |does: &str, error: std::io::Error| format!("cannot {does} {}: {error}", file.display());
    let text = fs::read_to_string(file).map_err(|error| cannot("read", error))?;
    fs::write(file, seeds::with_new_hashes(text, report))
        .map_err(|error| cannot("write", error))?;
    for outcome in &mut report.outcomes {
        outcome.passed = true;
    }
    report.passed = true;
    Ok(true)
}

fn split_value(args: &[String], flag: &str) -> Result<(Option<String>, Vec<String>), String> {
    let mut value = None;
    let mut rest = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg != flag {
            rest.push(arg.clone());
            continue;
        }
        let path = args
            .next()
            .filter(|path| !path.starts_with("--"))
            .ok_or(format!("{flag} needs a value"))?;
        if value.replace(path.clone()).is_some() {
            return Err(format!("{flag} is given twice"));
        }
    }
    Ok((value, rest))
}

struct Extras {
    wav: Option<String>,
    sheet: Option<String>,
    listen: bool,
}

impl Extras {
    fn any(&self) -> bool {
        self.wav.is_some() || self.sheet.is_some() || self.listen
    }

    fn finish(&self, host: &dyn Host, file: &str) -> Result<Option<Hearing>, String> {
        let mut wav = match &self.wav {
            Some(path) => Some(BufWriter::new(saved::create(Path::new(path))?)),
            None => None,
        };
        let heard = if self.listen || self.sheet.is_some() {
            let out = wav.as_mut().map(|out| out as &mut dyn Write);
            Some(hearing::hear(host, 0, host.tick(), file, out)?)
        } else {
            if let Some(out) = wav.as_mut() {
                host::write_wav(host, 0, host.tick(), out)?;
            }
            None
        };
        if let (Some(out), Some(path)) = (wav.as_mut(), &self.wav) {
            out.flush()
                .map_err(|e| format!("cannot write {path}: {e}"))?;
        }
        if let (Some(path), Some(heard)) = (&self.sheet, &heard) {
            let image = heard.sheet.as_ref().ok_or_else(|| heard.reading.clone())?;
            saved::create(Path::new(path))?
                .write_all(&image.to_png()?)
                .map_err(|e| format!("cannot write {path}: {e}"))?;
        }
        Ok(heard)
    }
}

fn print_report(file: &str, report: &Report) {
    for outcome in &report.outcomes {
        if let Some(path) = outcome.actual.get("recorded").and_then(Value::as_str) {
            println!("RECORDED {path}");
        }
    }
    let total = report.outcomes.len();
    let failed = report.failures().count();
    if failed == 0 {
        println!(
            "PASS {file}: {total} assertions, tick {}, state hash {}",
            report.ticks_run, report.state_hash
        );
        return;
    }
    println!("FAIL {file}: {failed} of {total} assertions failed");
    for outcome in report.failures() {
        let detail = match &outcome.message {
            Some(message) => message.clone(),
            None => format!("got {} for {}", outcome.actual, outcome.check),
        };
        println!("  expect[{}] at {}: {detail}", outcome.index, outcome.at);
    }
}
