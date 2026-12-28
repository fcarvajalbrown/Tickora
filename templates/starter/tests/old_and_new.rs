mod letters;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use letters::the_old_cellar;
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::look;
use starter_game::parts::Outcome;
use tickora_app::Place;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_mcp::game::from_json;
use tickora_mcp::scenario::{self, Check};

const SEED: u64 = 1;

fn shown(place: Place) -> BTreeMap<String, usize> {
    let cellar = Cellar::at(SEED, place).unwrap();
    let scene = look::scene(&cellar, 0, look::eye(&cellar));
    let mut shown = BTreeMap::new();
    for piece in &scene.instances {
        let [x, y, z] = piece.location.map(|part| (part * 10.0).round() as i64);
        let turn = piece.rotation;
        let turns = [turn.pitch, turn.yaw, turn.roll];
        let turns = turns.map(|turn| (turn * 10.0).round().rem_euclid(3_600.0) as i64);
        *shown.entry(format!("{x} {y} {z} {turns:?}")).or_default() += 1;
    }
    shown
}

#[test]
fn the_cellar_has_a_piece_wherever_the_letters_showed_one_and_nowhere_else() {
    let (old, new) = (shown(the_old_cellar()), shown(Place::named("cellar")));
    let only_in = |one: &BTreeMap<String, usize>, other: &BTreeMap<String, usize>| {
        let differs = one
            .iter()
            .filter(|(piece, count)| other.get(*piece) != Some(count));
        differs
            .map(|(piece, _)| piece.clone())
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(only_in(&old, &new), only_in(&new, &old));
}

fn played(name: &str) -> (Runner<Cellar>, Vec<Check>) {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/letters/{name}.json"));
    let scenario = scenario::load(&file).unwrap();
    let mut log = InputLog::new();
    for batch in &scenario.inputs {
        for input in &batch.inputs {
            log.push(batch.at, from_json::<Command>(input).unwrap());
        }
    }
    let cellar = Cellar::at(scenario.seed, the_old_cellar()).unwrap();
    let mut runner = Runner::new(cellar, scenario.seed);
    runner.run(&log, scenario.run_to);
    let last = scenario
        .expect
        .into_iter()
        .filter(|it| it.at == scenario.run_to);
    (runner, last.map(|it| it.check).collect())
}

#[test]
fn the_old_cellar_is_won_and_lost_with_its_old_hashes() {
    for (name, outcome) in [("win", Outcome::Escaped), ("lose", Outcome::Caught)] {
        let (runner, wanted) = played(name);
        assert_eq!(runner.sim().outcome(), outcome, "{name}");
        let ends = [
            Check::StateHash(runner.state_hash()),
            Check::ReplayHash(runner.replay_hash().hash),
        ];
        assert!(
            ends.iter().all(|end| wanted.contains(end)),
            "{name}: {ends:?}"
        );
    }
}
