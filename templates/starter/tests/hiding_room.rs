use std::collections::BTreeSet;
use std::process::Command as Process;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::parts::Outcome;
use tickora_app::Place;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::save::Save;
use tickora_core::sim::{Origin, Runner};
use tickora_objects::{RoundState, SeekerState};

const LEVEL: &str = "hiding_room";
const SEED: u64 = 1;
const ROUND: [&str; 4] = [
    "path_node-hd01",
    "path_node-hd02",
    "path_node-hd03",
    "path_node-hd04",
];

fn room(seed: u64) -> Runner<Cellar> {
    let cellar = Cellar::at(seed, Place::named(LEVEL)).unwrap_or_else(|error| panic!("{error}"));
    Runner::new(cellar, seed)
}

fn at(commands: &[(u64, Command)]) -> InputLog<Command> {
    let mut log = InputLog::new();
    for (tick, command) in commands {
        log.push(*tick, *command);
    }
    log
}

fn walker(cellar: &Cellar) -> (Location, bool) {
    let creatures = cellar.things().objects();
    let mut creatures = creatures.creatures(cellar.what_there_is());
    let walker = creatures.next().unwrap();
    (walker.at, walker.is_hunting)
}

fn is_in_the_passage(at: Location) -> bool {
    at.x.to_f64() >= 800.0
}

const AHEAD: Command = Command::Move {
    forward: 1,
    right: 0,
};

#[test]
fn it_walks_its_round_and_never_finds_who_it_did_not_see_hide() {
    for seed in 1..=4 {
        let mut runner = room(seed);
        let log = at(&[(4, Command::Lamp), (5, Command::Use)]);
        let mut nodes = BTreeSet::new();
        for tick in 0..7_200 {
            runner.step(&log);
            let cellar = runner.sim();
            let (at, is_hunting) = walker(cellar);
            assert!(!is_in_the_passage(at), "seed {seed}, tick {tick}: {at:?}");
            assert!(!is_hunting, "seed {seed}, tick {tick}: {at:?}");
            assert_eq!(cellar.outcome(), Outcome::Playing);
            let rounds = cellar.what_there_is().query::<RoundState>();
            nodes.insert(rounds[0].1.goes_to.clone());
        }
        nodes.remove("");
        assert_eq!(nodes, ROUND.map(str::to_string).into());
        assert_eq!(
            runner.sim().things().objects().hides_in(),
            Some("hiding_spot-hd01")
        );
    }
}

#[test]
fn it_pulls_out_who_it_saw_hide() {
    let mut runner = room(SEED);
    let nothing = InputLog::new();
    let mut waited = 0;
    while !walker(runner.sim()).1 {
        runner.step(&nothing);
        waited += 1;
        assert!(waited < 3_000, "it never sees him");
    }
    let now = runner.tick();
    let log = at(&[(now, Command::Lamp), (now, Command::Use)]);
    let mut knew = false;
    for _ in 0..900 {
        runner.step(&log);
        let seekers = runner.sim().what_there_is().query::<SeekerState>();
        knew |= seekers[0].1.knows_where_he_hides;
        if runner.sim().outcome() != Outcome::Playing {
            break;
        }
    }
    assert!(knew, "he was caught before he was in");
    assert_eq!(runner.sim().outcome(), Outcome::Caught);
}

#[test]
fn he_is_safe_in_the_passage_while_it_hunts_him() {
    let mut runner = room(SEED);
    let turns = Command::Look {
        yaw: 10_210,
        pitch: 0,
    };
    let log = at(&[(1, turns), (2, Command::Run(true)), (2, AHEAD)]);
    let mut hunted = false;
    for tick in 0..3_600 {
        runner.step(&log);
        let (at, is_hunting) = walker(runner.sim());
        hunted |= is_hunting;
        assert!(!is_in_the_passage(at), "tick {tick}: {at:?}");
    }
    assert!(hunted, "it never hunted him");
    let feet: Location = *runner.sim().player();
    assert!(is_in_the_passage(feet), "{feet:?}");
}

#[test]
fn he_looks_out_of_the_niche_and_walks_out_again() {
    let mut runner = room(SEED);
    let stops = Command::Move {
        forward: 0,
        right: 0,
    };
    let log = at(&[
        (4, AHEAD),
        (5, Command::Use),
        (60, stops),
        (70, AHEAD),
        (71, stops),
    ]);
    let standing = runner.sim().eye();
    while runner.tick() < 60 {
        runner.step(&log);
    }
    let cellar = runner.sim();
    let eye = cellar.eye();
    assert!((eye.y.to_f64() - 30.0).abs() < 0.1, "{eye:?}");
    assert!(cellar.things().objects().is_out_of_sight());
    let prompt = cellar.prompt().map(|prompt| prompt.text);
    assert_eq!(prompt.as_deref(), Some("come out"));
    while runner.tick() < 110 {
        runner.step(&log);
    }
    assert_eq!(runner.sim().things().objects().hides_in(), None);
    let away = runner.sim().eye().y - standing.y;
    assert!(away.abs().to_f64() < 5.0, "{away:?}");
}

#[test]
fn a_save_made_while_he_hides_goes_on_the_same() {
    let mut runner = room(SEED);
    let log = at(&[(5, Command::Use), (900, Command::Use)]);
    runner.run(&log, 700);
    let origin = Origin {
        game: "starter",
        start: Some(LEVEL),
        seed: SEED,
    };
    let bytes = runner.save(origin, &log).unwrap().to_bytes().unwrap();
    let save = Save::from_bytes(&bytes).unwrap();
    let fresh = Cellar::at(SEED, Place::named(LEVEL)).unwrap();
    let (mut loaded, _) = Runner::load(fresh, &save).unwrap();
    for _ in 0..600 {
        assert_eq!(loaded.state_hash(), runner.state_hash());
        loaded.step(&log);
        runner.step(&log);
    }
}

#[test]
fn the_scenario_of_the_hiding_room_passes() {
    let run = Process::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["scenario", "scenarios/hiding_room.json"])
        .output()
        .expect("the scenario runner starts");
    let report = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success(), "{report}");
}
