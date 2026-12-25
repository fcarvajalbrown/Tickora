use std::path::Path;

use tickora_core::input::InputLog;
use tickora_core::save::Save;
use tickora_core::sim::{Origin, Runner};
use tickora_mcp::scenario;
use tickora_mine::{Command, Mine, Start};

const SCENARIOS: [&str; 8] = [
    "mine-crank",
    "mine-hide",
    "mine-light",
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

#[test]
fn every_tool_and_creature_goes_on_the_same_from_a_saved_game() {
    for name in SCENARIOS {
        let file = format!("../../scenarios/{name}.json");
        let parsed = scenario::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap();
        let start = Start::from_name(parsed.start.as_deref().unwrap()).unwrap();
        let mut log = InputLog::new();
        for batch in &parsed.inputs {
            for input in &batch.inputs {
                log.push(batch.at, tickora_mine_mcp::command(input).unwrap());
            }
        }
        let fresh = || Runner::new(Mine::starting(parsed.seed, start), parsed.seed);
        let (mut straight, mut again) = (fresh(), fresh());
        for part in 1..=SAVES {
            let ticks = parsed.run_to * part / SAVES - straight.tick();
            straight.run(&log, ticks);
            again.run(&log, ticks);
            let tick = straight.tick();
            assert_eq!(again.state_hash(), straight.state_hash(), "{name} {tick}");
            assert_eq!(again.replay_hash(), straight.replay_hash(), "{name} {tick}");
            again = saved_and_loaded(&again, &log, parsed.seed, start).0;
            assert_eq!(again.state_hash(), straight.state_hash(), "{name} {tick}");
        }
    }
}
