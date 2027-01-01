#[path = "../tests/support/mod.rs"]
mod support;

use std::time::{Duration, Instant};

use support::{Closures, Game, at, read, solids};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_objects::{CartState, RopeState, Walk};
use tickora_physics::{CharacterMovement, CharacterTuning, Eye, Passenger};

const TICKS: u32 = 2_400;
const SETTLED_AFTER: u32 = 1_200;
const STIRRED_EVERY: u32 = 120;

fn chain(number: i32) -> String {
    let (x, y) = (number * 150, 600);
    format!(
        r#"{{"id": "rope-{number:04}", "kind": "rope", "at": [{x}, {y}, 300], "set": {{"look": "chain", "length": 200}}}}"#
    )
}

fn track(number: i32) -> [String; 3] {
    let y = -200 * number;
    [
        format!(
            r#"{{"id": "rail-{number}a", "kind": "rail", "at": [-800, {y}, 0], "set": {{"next": "rail-{number}b"}}}}"#
        ),
        format!(r#"{{"id": "rail-{number}b", "kind": "rail", "at": [800, {y}, 0]}}"#),
        format!(r#"{{"id": "cart-{number}", "kind": "cart", "at": [0, {y}, 0]}}"#),
    ]
}

fn stir(game: &mut Game<Closures>, ahead: bool) {
    let carts = game.world.query::<CartState>().into_iter();
    let carts: Vec<_> = carts.map(|(entity, _)| entity).collect();
    for cart in carts {
        if let Some(cart) = game.world.get_mut::<CartState>(cart) {
            cart.speed = Fx::from_int(if ahead { 200 } else { -200 });
        }
    }
    let ropes = game.world.query::<RopeState>().into_iter();
    let ropes: Vec<_> = ropes.map(|(entity, _)| entity).collect();
    for rope in ropes {
        if let Some(rope) = game.world.get_mut::<RopeState>(rope) {
            rope.rope.wake();
        }
    }
}

fn measured(name: &str, things: &[String], is_stirred: bool) {
    let things: Vec<&str> = things.iter().map(String::as_str).collect();
    let ground = [(at(0, 0, -10), at(3_000, 3_000, 10))];
    let mut game = Game::new(read(&things), Closures::default()).among(solids(&ground));
    let body = CharacterTuning::default();
    let feet = at(1_500, 1_500, 0);
    let movement = CharacterMovement::standing(&body, feet);
    let eye = Eye {
        at: Location::new(feet.x, feet.y, Fx::from_int(165)),
        pitch: Fx::ZERO,
        yaw: Fx::ZERO,
    };
    let mut ticks: Vec<Duration> = Vec::new();
    for tick in 0..TICKS {
        if is_stirred && tick % STIRRED_EVERY == 0 {
            stir(&mut game, (tick / STIRRED_EVERY).is_multiple_of(2));
        }
        let started = Instant::now();
        let (world, physics) = (&mut game.world, &mut game.physics);
        let objects = &mut game.objects;
        objects.begin_tick(tick.into());
        objects.move_things(world, physics, &[]).unwrap();
        objects.hold_on(world, physics, &eye, &Walk::default());
        let him = Passenger {
            tuning: &body,
            movement: &movement,
            feet,
        };
        objects.drive_lifts(world, physics, Some(him)).unwrap();
        physics.step();
        objects.after_physics(world, physics, &body, feet).unwrap();
        if tick >= SETTLED_AFTER {
            ticks.push(started.elapsed());
        }
    }
    ticks.sort_unstable();
    let shown = |place: usize| ticks[place.min(ticks.len() - 1)].as_secs_f64() * 1_000.0;
    println!(
        "| {name} | {} | {:.3} | {:.3} |",
        if is_stirred { "awake" } else { "asleep" },
        shown(ticks.len() / 2),
        shown(ticks.len() * 99 / 100),
    );
}

fn main() {
    let chains: Vec<String> = (0..10).map(chain).collect();
    let carts: Vec<String> = (1..=5).flat_map(track).collect();
    let both: Vec<String> = chains.iter().chain(&carts).cloned().collect();
    println!("| Things | | Median ms | 99th percentile ms |\n| --- | --- | --- | --- |");
    for (name, things) in [
        ("Ten chains of 200 cm", &chains),
        ("Five carts", &carts),
        ("Both", &both),
    ] {
        for is_stirred in [false, true] {
            measured(name, things, is_stirred);
        }
    }
}
