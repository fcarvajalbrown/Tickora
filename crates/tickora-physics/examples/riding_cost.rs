#[path = "../tests/common/mod.rs"]
mod common;

use std::time::{Duration, Instant};

use common::walking::{REST, Walker, platform};
use common::{at, cm, crate_of, on_floor, put, steps};
use tickora_core::fx::Fx;
use tickora_core::rng::Rng;
use tickora_physics::{CharacterInput, CharacterTuning, Lift};

const LIFT: u32 = 90;
const TICKS: u32 = 1_800;
const SETTLED_AFTER: u32 = 400;

fn crowd(count: i32, tuning: CharacterTuning) -> Walker {
    let mut world = on_floor();
    put(&mut world, LIFT, platform(at(60, 60, 10)), at(300, 300, 10));
    for index in 0..count {
        let (x, y) = (index % 7 * 80 - 280, index / 7 % 7 * 80 - 280);
        let half = 16 + index % 3 * 4;
        let setup = crate_of(half, 6 + index % 5 * 8);
        put(
            &mut world,
            1 + index as u32,
            setup,
            at(x, y, half + index / 49 * 60),
        );
    }
    steps(&mut world, 60);
    let mut walker = Walker::new(world, at(-40, -240, 0));
    walker.tuning = tuning;
    let lift = Lift::between(at(300, 300, 10), at(300, 300, 160));
    walker.lift = Some((LIFT, lift));
    walker
}

fn wander(rng: &mut Rng) -> CharacterInput {
    CharacterInput {
        forward: 1,
        yaw: cm(rng.below(360) as i32),
        running: rng.below(3) == 0,
        jumping: rng.below(3) == 0,
        ..REST
    }
}

fn main() {
    let plain = CharacterTuning::default();
    println!("| Loose things | Player | Median ms | p99 ms | Worst ms | Hash |");
    println!("| --- | --- | --- | --- | --- | --- |");
    for count in [10, 50] {
        for (name, tuning) in [
            ("walks around them", plain),
            ("pushes and stands on them", plain.among_loose_things()),
        ] {
            let mut walker = crowd(count, tuning);
            let mut rng = Rng::from_seed(7);
            let mut input = REST;
            let mut ticks: Vec<Duration> = Vec::new();
            for tick in 0..TICKS {
                if tick % 40 == 0 {
                    input = wander(&mut rng);
                }
                if tick % 400 == 0
                    && let Some((_, lift)) = &mut walker.lift
                {
                    lift.goes_up = !lift.goes_up;
                }
                let far = |at: Fx| at.abs() > cm(360);
                if far(walker.feet.x) || far(walker.feet.y) {
                    walker.feet = at(-40, -240, 0);
                }
                let started = Instant::now();
                walker.step(input);
                if tick >= SETTLED_AFTER {
                    ticks.push(started.elapsed());
                }
            }
            ticks.sort_unstable();
            let shown = |place: usize| ticks[place.min(ticks.len() - 1)].as_secs_f64() * 1_000.0;
            println!(
                "| {count} | {name} | {:.3} | {:.3} | {:.3} | {:016x} |",
                shown(ticks.len() / 2),
                shown(ticks.len() * 99 / 100),
                shown(ticks.len() - 1),
                walker.hash()
            );
        }
    }
}
