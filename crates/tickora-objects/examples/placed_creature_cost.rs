#[path = "../tests/support/mod.rs"]
mod support;

use std::time::{Duration, Instant};

use support::{Closures, Game, at, read, solids};
use tickora_core::fx::Fx;
use tickora_core::noise::Noise;
use tickora_objects::DoorState;

const CREATURES: i32 = 8;
const PROWLING_TICKS: u64 = 700;
const CHASING_TICKS: u64 = 300;
const TICKS_BETWEEN_LOCKS: u64 = 60;
const TICKS_BETWEEN_TILES: u64 = 10;

fn spread(count: i32, side: i32, index: i32) -> [i32; 2] {
    let across = (1..).find(|across| across * across >= count).unwrap();
    let step = side / across;
    let place = |index: i32| index * step + step / 2 - side / 2;
    [place(index / across), place(index % across)]
}

fn hall(metres: i32, doors: i32) -> Game<Closures> {
    let half = metres * 50;
    let mut objects: Vec<String> = (0..doors)
        .map(|index| {
            let [x, y] = spread(doors, metres * 100, index);
            format!(
                r#"{{"id": "door-{index}", "kind": "door", "at": [{x}, {y}, 0], "set": {{"model": "door.glb"}}}}"#
            )
        })
        .collect();
    objects.extend((0..CREATURES).map(|index| {
        let [x, y] = spread(CREATURES, metres * 100, index).map(|part| part + 70);
        format!(r#"{{"id": "creature-{index}", "kind": "creature", "at": [{x}, {y}, 0]}}"#)
    }));
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    let floor = solids(&[(at(0, 0, -10), at(half, half, 10))]);
    Game::new(read(&objects), Closures::default()).among(floor)
}

fn main() {
    println!("| Hall | Doors | Locked in turn | Opening | Median | p99 | Worst | Hash |");
    println!("| --- | --- | --- | --- | --- | --- | --- | --- |");
    for metres in [20, 50, 96] {
        for (doors, is_locked_in_turn) in [(0, false), (50, false), (50, true)] {
            let started = Instant::now();
            let mut game = hall(metres, doors);
            let opening = started.elapsed();
            let mut ticks: Vec<Duration> = Vec::new();
            for tick in 0..PROWLING_TICKS + CHASING_TICKS {
                if tick >= PROWLING_TICKS && tick % TICKS_BETWEEN_TILES == 0 {
                    let along = ((tick - PROWLING_TICKS) / TICKS_BETWEEN_TILES) as i32;
                    let place = at(along * 40 - 600, 300, 0);
                    game.noises.push(Noise::new(place, Fx::from_int(4)));
                }
                if is_locked_in_turn && tick % TICKS_BETWEEN_LOCKS == 0 {
                    let index = (tick / TICKS_BETWEEN_LOCKS) as usize % doors as usize;
                    let door = &mut game.world.query_mut::<DoorState>()[index].1;
                    door.locked = !door.locked;
                }
                let started = Instant::now();
                game.step(at(50_000, 0, 0), None);
                ticks.push(started.elapsed());
            }
            ticks.sort_unstable();
            let ms = |time: Duration| time.as_secs_f64() * 1_000.0;
            let share = |percent: usize| ms(ticks[(ticks.len() * percent).div_ceil(100) - 1]);
            println!(
                "| {metres} m | {doors} | {} | {:.1} s | {:.2} ms | {:.2} ms | {:.2} ms | {:016x} |",
                if is_locked_in_turn { "yes" } else { "no" },
                opening.as_secs_f64(),
                share(50),
                share(99),
                share(100),
                game.hash()
            );
        }
    }
}
