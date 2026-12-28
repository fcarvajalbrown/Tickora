mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as Process;

use serde_json::{Value, json};
use support::{Client, Era};
use tickora_core::hash::StateHasher;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_mcp::Registry;
use tickora_mcp::demo::{Arena, ArenaHost, Command};
use tickora_mcp::every::{self, Part};
use tickora_mcp::scenario;

const AWAITING_GOLDENS: &str = ".pending.json";

fn scenarios_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios")
}

fn arena_file() -> PathBuf {
    scenarios_dir().join("arena.json")
}

fn scenario_files() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(scenarios_dir())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .filter(|path| !path.to_string_lossy().ends_with(AWAITING_GOLDENS))
        .collect();
    files.sort();
    files
}

fn cli(args: &[&Path]) -> (i32, String) {
    let output = Process::new(env!("CARGO_BIN_EXE_tickora-mcp"))
        .arg("scenario")
        .args(args)
        .output()
        .unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
    )
}

#[test]
fn play_ends_as_it_should_in_every_scenario_in_the_repo() {
    let seen = every::run(&Registry::builtin(), &scenario_files(), Part::Play);
    assert!(seen.wrong.is_empty(), "{}", seen.wrong.join("\n"));
    assert!(seen.scenarios >= 4, "{seen:?}");
}

#[test]
fn every_picture_in_the_repo_is_like_its_stored_one() {
    let seen = every::run(&Registry::builtin(), &scenario_files(), Part::Pictures);
    assert!(seen.wrong.is_empty(), "{}", seen.wrong.join("\n"));
    assert!(seen.scenarios >= 2 && seen.checks >= 36, "{seen:?}");
}

#[test]
fn a_run_over_many_files_goes_on_after_the_first_failure_and_names_each_kind() {
    let folder = std::env::temp_dir().join(format!("tickora-every-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let write = |name: &str, text: Value| {
        let file = folder.join(name);
        fs::write(&file, text.to_string()).unwrap();
        file
    };
    let picture = json!({ "at": 0, "screenshot": "nowhere" });
    let run_of = |expect: Value| json!({ "seed": 1, "run_to": 2, "expect": expect });
    let several = run_of(json!([
        { "at": 1, "state_hash": "1" },
        { "at": 2, "entities": { "eq": 99 } },
        { "at": 2, "entities": { "min": 0 } },
        picture,
    ]));
    let replay = run_of(json!([{ "at": 2, "replay_hash": "1" }]));
    let held = run_of(json!([{ "at": 2, "entities": { "min": 0 } }]));
    let files = [
        write("a.json", several),
        write("b.json", json!({ "seed": 1 })),
        write("c.json", replay),
        write("d.json", run_of(json!([picture]))),
        write("e.fail.json", held),
    ];
    let seen = every::run(&Registry::builtin(), &files, Part::Play);
    fs::remove_dir_all(&folder).unwrap();
    assert_eq!((seen.scenarios, seen.checks), (4, 5));
    let [a, b, c, e] = &seen.wrong[..] else {
        panic!("{seen:?}");
    };
    assert!(a.starts_with("a.json: 2 of 3 checks failed"), "{a}");
    assert!(a.contains("\n  state at 1: ") && a.contains("\n  event at 2: "));
    assert!(b.starts_with("b.json: ") && b.contains("run_to"), "{b}");
    assert!(c.contains("\n  replay at 2: "), "{c}");
    assert!(e.starts_with("e.fail.json: every check held"), "{e}");
}

#[test]
fn a_scenario_replays_to_the_hashes_of_a_runner_fed_the_same_input_log() {
    let parsed = scenario::load(&arena_file()).unwrap();
    let mut log = InputLog::new();
    for batch in &parsed.inputs {
        for input in &batch.inputs {
            log.push(batch.at, Command::from_json(input).unwrap());
        }
    }
    let mut runner = Runner::new(Arena::new(parsed.seed), parsed.seed);
    let replay = runner.run(&log, parsed.run_to);
    let report = scenario::run(&mut ArenaHost::new(0), &parsed).unwrap();
    assert_eq!(report.replay_hash, replay.hash);
    assert_eq!(report.state_hash, runner.state_hash());
    assert_eq!(report.ticks_run, 600);
}

#[test]
fn cli_exit_codes_separate_pass_fail_and_malformed() {
    let failing = scenarios_dir().join("arena-wrong-expectations.fail.json");
    let malformed =
        std::env::temp_dir().join(format!("tickora-malformed-{}.json", std::process::id()));
    fs::write(&malformed, r#"{ "seed": 1 }"#).unwrap();

    let (code, out) = cli(&[&arena_file()]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("PASS "));
    let (code, out) = cli(&[&arena_file(), &failing]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("FAIL ") && out.contains("expect[2] at 10"));
    let (code, out) = cli(&[&failing, &malformed]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("missing key \"run_to\""));
    let (code, _) = cli(&[]);
    assert_eq!(code, 2);
    fs::remove_file(&malformed).unwrap();

    let (code, out) = cli(&[Path::new("--json"), &arena_file(), &failing]);
    assert_eq!(code, 1);
    let reports: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(reports[0]["report"]["passed"], true);
    assert_eq!(reports[1]["report"]["failed"], 2);
}

#[test]
fn wav_writes_the_whole_run_and_replays_to_the_pinned_audio_hash() {
    let wav = std::env::temp_dir().join(format!("tickora-arena-{}.wav", std::process::id()));
    let (code, out) = cli(&[Path::new("--wav"), &wav, &arena_file()]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("WROTE "), "{out}");
    let bytes = fs::read(&wav).unwrap();
    fs::remove_file(&wav).unwrap();
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(bytes.len(), 44 + 600 * 800 * 6);
    let mut chain = StateHasher::new();
    for block in bytes[44..].chunks(800 * 6) {
        let mut hasher = StateHasher::new();
        hasher.write_bytes(block);
        chain.write_u64(hasher.finish());
    }
    let pinned = scenario::load(&arena_file())
        .unwrap()
        .expect
        .iter()
        .find_map(|assertion| match assertion.check {
            scenario::Check::Audio {
                from: 0,
                to: 600,
                check: scenario::AudioCheck::Hash(hash),
            } => Some(hash),
            _ => None,
        })
        .unwrap();
    assert_eq!(chain.finish(), pinned);

    let failing = scenarios_dir().join("arena-wrong-expectations.fail.json");
    let (code, out) = cli(&[Path::new("--wav"), &wav, &arena_file(), &failing]);
    assert_eq!(code, 2, "{out}");
    let (code, _) = cli(&[&arena_file(), Path::new("--wav")]);
    assert_eq!(code, 2);
    assert!(!wav.exists());
}

#[test]
fn listen_and_sheet_hear_the_whole_run_in_the_same_pass_as_the_wav() {
    let id = std::process::id();
    let wav = std::env::temp_dir().join(format!("tickora-hear-{id}.wav"));
    let sheet = std::env::temp_dir().join(format!("tickora-hear-{id}.png"));
    let (code, out) = cli(&[Path::new("--listen"), &arena_file()]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(
        ": 10.0 s (600 ticks from tick 0), 48000 Hz, 2 ch, PCM_24
"
    ));
    assert!(out.contains(
        "  sounds: 16 events
    tick      0  spawn take 0 starts: "
    ));

    let (code, out) = cli(&[
        Path::new("--json"),
        Path::new("--wav"),
        &wav,
        Path::new("--sheet"),
        &sheet,
        &arena_file(),
    ]);
    assert_eq!(code, 0, "{out}");
    let reports: Value = serde_json::from_str(&out).unwrap();
    let hearing = &reports[0]["hearing"];
    assert_eq!(hearing["analysis"]["ticks"], 600);
    assert_eq!(hearing["sounds"].as_array().unwrap().len(), 16);
    assert!(hearing["reading"].as_str().unwrap().contains("  timeline:"));
    assert_eq!(reports[0]["sheet"], sheet.to_str().unwrap());
    let png = fs::read(&sheet).unwrap();
    let bytes = fs::read(&wav).unwrap();
    fs::remove_file(&sheet).unwrap();
    fs::remove_file(&wav).unwrap();
    assert_eq!(&png[1..4], b"PNG");
    assert_eq!(bytes.len(), 44 + 600 * 800 * 6);

    let failing = scenarios_dir().join("arena-wrong-expectations.fail.json");
    let (code, _) = cli(&[Path::new("--listen"), &arena_file(), &failing]);
    assert_eq!(code, 2);
    let (code, _) = cli(&[&arena_file(), Path::new("--sheet")]);
    assert_eq!(code, 2);
}

#[test]
fn the_mcp_tool_runs_a_scenario_file_by_path() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut client = Client::start(env!("CARGO_BIN_EXE_tickora-mcp"), &[], &root);
    let reply = client.call(
        Era::Modern,
        "tickora_run_scenario",
        json!({ "path": "scenarios/arena.json" }),
    );
    assert_eq!(reply["isError"], false, "{reply}");
    let report = &reply["structuredContent"];
    assert_eq!(report["passed"], true);
    assert_eq!(report["state_hash"], "8903675243730010471");
    assert_eq!(report["results"].as_array().unwrap().len(), 42);
    let live = client.call(Era::Modern, "tickora_state_hash", json!({}));
    assert_eq!(live["structuredContent"]["tick"], 0);
}

#[test]
fn new_hashes_are_written_only_when_nothing_else_failed() {
    let file = std::env::temp_dir().join(format!("tickora-hashes-{}.json", std::process::id()));
    let flag = Path::new("--new-hashes");
    let write = |entities: u32| {
        let scenario = json!({
            "seed": 1, "run_to": 5, "expect": [
                { "at": 5, "entities": { "eq": entities } },
                { "at": 5, "state_hash": "12" }, { "at": 5, "replay_hash": "34" },
            ],
        });
        fs::write(&file, scenario.to_string()).unwrap();
        fs::read_to_string(&file).unwrap()
    };
    let before = write(7_000);
    let (code, said) = cli(&[flag, &file]);
    assert_eq!(
        (code, fs::read_to_string(&file).unwrap()),
        (1, before),
        "{said}"
    );
    write(1);
    assert_eq!(cli(&[&file]).0, 1);
    let (code, said) = cli(&[flag, &file]);
    assert!(code == 0 && said.contains("WROTE"), "{said}");
    assert_eq!(cli(&[&file]).0, 0);
    fs::remove_file(&file).unwrap();
}
