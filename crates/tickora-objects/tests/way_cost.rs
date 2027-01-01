mod support;

use std::time::{Duration, Instant};

use support::{Closures, Game, at, read, solids};
use tickora_core::noise::Location;
use tickora_objects::way::Person;
use tickora_play::Nodes;

const TIMES: u32 = 20;

fn each(mut work: impl FnMut()) -> Duration {
    work();
    let began = Instant::now();
    for _ in 0..TIMES {
        work();
    }
    began.elapsed() / TIMES
}

fn hall(half: i32) -> Vec<(Location, Location)> {
    let mut blocks = vec![(at(0, 0, -10), at(half, half, 10))];
    for x in (-half + 400..half).step_by(400) {
        let aside = if (x / 400) % 2 == 0 { 100 } else { -100 };
        blocks.push((at(x, aside, 150), at(10, half - 100, 150)));
    }
    blocks
}

#[test]
#[ignore = "a measurement"]
fn what_points_and_a_way_cost() {
    for half in [600, 2_000, 4_000] {
        let floors = solids(&hall(half));
        let start = at(-half + 100, 0, 0);
        let person = Person::default();
        let physics = floors.physics();
        let found = person.walkable(&physics, start);
        let count = found.points.len();
        let finding = each(|| {
            person.walkable(&physics, start);
        });
        let nodes = Nodes::new(person.node_cm, &found.points).unwrap();
        let building = each(|| {
            Nodes::new(person.node_cm, &found.points).unwrap();
        });
        let from = nodes.nearest(start, 200, 150).unwrap();
        let to = nodes.nearest(at(half - 100, 0, 0), 200, 150).unwrap();
        let steps = nodes.route(from, to, usize::MAX).len();
        let first_way = each(|| {
            nodes.clone().route(from, to, usize::MAX);
        });
        let next_way = each(|| {
            nodes.route(from, to, 10);
        });
        let creature = |mind: &str| {
            format!(
                r#"{{"id": "creature-{mind}", "kind": "creature", "at": [{}, 0, 0], "set": {{"mind": "{mind}"}}}}"#,
                -half + 100
            )
        };
        println!(
            "{count} points: found in {finding:?}, built in {building:?}, a first way of {steps} in {first_way:?}, the next 10 of it in {next_way:?}"
        );
        for mind in ["simple", "hunter"] {
            let level = read(&[&creature(mind)]);
            let mut game = Game::new(level, Closures::default()).among(floors.clone());
            let player = at(half - 100, 0, 0);
            game.stay(player, 60);
            let began = Instant::now();
            game.stay(player, 600);
            println!("  a tick with a {mind} one: {:?}", began.elapsed() / 600);
        }
    }
}
