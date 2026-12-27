#[path = "../tests/support/mod.rs"]
mod support;

use std::time::{Duration, Instant};

use support::{Closures, Game, at, read, solids};
use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::rng::Rng;
use tickora_objects::{LooseState, Walk};
use tickora_physics::{CharacterTuning, Eye};

#[derive(Clone, Copy)]
enum Stirs {
    Nothing,
    One,
    All,
}

const TICKS: u32 = 1_200;
const SETTLED_AFTER: u32 = 400;

fn heap(count: i32) -> Game<Closures> {
    let objects: Vec<String> = (0..count)
        .map(|index| {
            let (x, y, z) = (index % 5 * 45 - 90, index / 5 % 5 * 45 - 90, index / 25 * 45 + 5);
            let shape = ["box", "barrel", "box", "ball", "box"][index as usize % 5];
            format!(
                r#"{{"id": "thing-{index:03}", "kind": "loose_thing", "at": [{x}, {y}, {z}], "set": {{"model": "crate.glb", "shape": "{shape}", "weight": 6}}}}"#
            )
        })
        .collect();
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    let room = solids(&[
        (at(0, 0, -10), at(500, 500, 10)),
        (at(0, 260, 100), at(300, 10, 100)),
        (at(0, -260, 100), at(300, 10, 100)),
        (at(260, 0, 100), at(10, 300, 100)),
        (at(-260, 0, 100), at(10, 300, 100)),
    ]);
    Game::new(read(&objects), Closures::default()).among(room)
}

fn main() {
    println!("| Loose things | Moving | Median ms | p99 ms | Worst ms | Hash |");
    println!("| --- | --- | --- | --- | --- | --- |");
    for (count, stirs) in [
        (10, Stirs::One),
        (50, Stirs::Nothing),
        (50, Stirs::One),
        (50, Stirs::All),
        (100, Stirs::All),
    ] {
        let mut game = heap(count);
        let mut rng = Rng::from_seed(5);
        let body = CharacterTuning::default();
        let eye = Eye {
            at: at(0, 0, 165),
            pitch: Fx::ZERO,
            yaw: Fx::ZERO,
        };
        let mut ticks: Vec<Duration> = Vec::new();
        for tick in 0..TICKS {
            let started = Instant::now();
            let (world, physics) = (&mut game.world, &mut game.physics);
            game.objects.begin_tick(tick.into());
            game.objects.move_things(world, physics, &[]).unwrap();
            game.objects.hold_on(world, physics, &eye, &Walk::default());
            physics.step();
            game.objects
                .after_physics(world, physics, &body, at(400, 400, 0))
                .unwrap();
            if tick >= SETTLED_AFTER {
                ticks.push(started.elapsed());
            }
            let things = world.query::<LooseState>().into_iter();
            let things: Vec<Entity> = things.map(|(thing, _)| thing).collect();
            let stirred = match stirs {
                Stirs::One => vec![things[rng.below(count as u32) as usize]],
                Stirs::All if tick % 60 == 0 => things,
                Stirs::All | Stirs::Nothing => Vec::new(),
            };
            for one in stirred {
                let push = at(
                    rng.below(400) as i32 - 200,
                    rng.below(400) as i32 - 200,
                    250,
                );
                physics.set_speeds(one, push, at(1, 2, 0)).unwrap();
            }
        }
        ticks.sort_unstable();
        let shown = |place: usize| ticks[place.min(ticks.len() - 1)].as_secs_f64() * 1_000.0;
        println!(
            "| {count} | {} | {:.3} | {:.3} | {:.3} | {:016x} |",
            match stirs {
                Stirs::Nothing => "at rest",
                Stirs::One => "one thrown up every tick",
                Stirs::All => "all thrown up every second",
            },
            shown(ticks.len() / 2),
            shown(ticks.len() * 99 / 100),
            shown(ticks.len() - 1),
            game.physics.state_hash()
        );
    }
}
