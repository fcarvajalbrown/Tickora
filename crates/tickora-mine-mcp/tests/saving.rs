use std::collections::BTreeSet;
use std::path::Path;

use tickora_core::input::InputLog;
use tickora_core::save::Save;
use tickora_core::sim::{Origin, Runner};
use tickora_mcp::scenario::{self, Scenario};
use tickora_mine::dream::mare::Stage;
use tickora_mine::{Command, DREAM_AFTER_TICKS, Mine, Outcome, Start};

const SCENARIOS: [&str; 10] = [
    "mine-crank",
    "mine-dream",
    "mine-hide",
    "mine-light",
    "mine-light-beam",
    "mine-lose",
    "mine-prop",
    "mine-prop-drop",
    "mine-shut-out",
    "mine-weak-roof",
];
const SAVES: u64 = 24;

fn saved_and_loaded(
    runner: &Runner<Mine>,
    log: &InputLog<Command>,
    seed: u64,
    start: Start,
) -> (Runner<Mine>, InputLog<Command>) {
    let origin = Origin {
        game: "mine",
        start: Some(start.name()),
        seed,
    };
    let bytes = runner.save(origin, log).unwrap().to_bytes().unwrap();
    let save = Save::from_bytes(&bytes).unwrap();
    Runner::load(Mine::starting(seed, start), &save).unwrap()
}

fn played(name: &str) -> (Scenario, Start, InputLog<Command>) {
    let file = format!("../../scenarios/{name}.json");
    let parsed = scenario::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap();
    let start = Start::from_name(parsed.start.as_deref().unwrap()).unwrap();
    let mut log = InputLog::new();
    for batch in &parsed.inputs {
        for input in &batch.inputs {
            log.push(batch.at, tickora_mine_mcp::command(input).unwrap());
        }
    }
    (parsed, start, log)
}

fn difference_after_a_save(name: &str) -> Option<String> {
    let (parsed, start, log) = played(name);
    let fresh = || Runner::new(Mine::starting(parsed.seed, start), parsed.seed);
    let (mut straight, mut again) = (fresh(), fresh());
    for part in 1..=SAVES {
        let ticks = parsed.run_to * part / SAVES - straight.tick();
        straight.run(&log, ticks);
        again.run(&log, ticks);
        let tick = straight.tick();
        if again.state_hash() != straight.state_hash() {
            return Some(format!("{name} at {tick}: state"));
        }
        if again.replay_hash() != straight.replay_hash() {
            return Some(format!("{name} at {tick}: replay"));
        }
        again = saved_and_loaded(&again, &log, parsed.seed, start).0;
        if again.state_hash() != straight.state_hash() {
            return Some(format!("{name} at {tick}: state, just loaded"));
        }
    }
    None
}

#[test]
fn every_tool_and_creature_goes_on_the_same_from_a_saved_game() {
    let wrong: Vec<String> = SCENARIOS
        .into_iter()
        .filter_map(difference_after_a_save)
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Moment {
    Awake,
    FallingAsleep,
    Arriving,
    MareSleeps,
    MareWalks,
    MareRears,
    MareHunts,
    MareFell,
    GateIsOpen,
    Woke,
}

fn moment(mine: &Mine) -> Moment {
    let Some(dream) = mine.dream() else {
        return if mine.outcome() == Outcome::Escaped {
            Moment::FallingAsleep
        } else {
            Moment::Awake
        };
    };
    let mare = dream.mare().expect("she is always in the dream");
    if dream.outcome() == Outcome::Escaped {
        Moment::Woke
    } else if dream.is_arriving() {
        Moment::Arriving
    } else if dream.gate_is_open() {
        Moment::GateIsOpen
    } else if mare.stage == Stage::Fallen {
        Moment::MareFell
    } else if mare.rears > 0 {
        Moment::MareRears
    } else if mare.hunts() {
        Moment::MareHunts
    } else if mare.stage == Stage::Awake {
        Moment::MareWalks
    } else {
        Moment::MareSleeps
    }
}

fn saved_at_each_change(name: &str, longer: u64) -> BTreeSet<Moment> {
    let (parsed, start, log) = played(name);
    let fresh = || Runner::new(Mine::starting(parsed.seed, start), parsed.seed);
    let (mut straight, mut again) = (fresh(), fresh());
    let mut seen = BTreeSet::new();
    let mut last = None;
    let mut since = 0;
    while straight.tick() < parsed.run_to + longer {
        straight.step(&log);
        again.step(&log);
        let now = moment(straight.sim());
        since = if last == Some(now) { since + 1 } else { 0 };
        last = Some(now);
        if since == 0 || since == 20 {
            let tick = straight.tick();
            again = saved_and_loaded(&again, &log, parsed.seed, start).0;
            assert_eq!(moment(again.sim()), now, "{name} {tick}");
            assert_eq!(again.state_hash(), straight.state_hash(), "{name} {tick}");
            seen.insert(now);
        }
        assert_eq!(
            again.state_hash(),
            straight.state_hash(),
            "{name} {now:?} {}",
            straight.tick()
        );
    }
    assert_eq!(again.replay_hash(), straight.replay_hash(), "{name}");
    seen
}

#[test]
fn the_dream_goes_on_the_same_when_saved_while_she_hunts_and_after_she_falls() {
    let seen = saved_at_each_change("mine-dream", 60);
    for moment in [
        Moment::Arriving,
        Moment::MareSleeps,
        Moment::MareWalks,
        Moment::MareRears,
        Moment::MareHunts,
        Moment::MareFell,
        Moment::GateIsOpen,
        Moment::Woke,
    ] {
        assert!(seen.contains(&moment), "{moment:?} was not saved: {seen:?}");
    }
}

#[test]
fn a_game_saved_while_he_falls_asleep_dreams_the_same_dream() {
    let seen = saved_at_each_change("mine-win", DREAM_AFTER_TICKS + 600);
    for moment in [Moment::Awake, Moment::FallingAsleep, Moment::Arriving] {
        assert!(seen.contains(&moment), "{moment:?} was not saved: {seen:?}");
    }
}
