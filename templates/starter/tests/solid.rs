use std::sync::Arc;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::level::Plan;
use starter_game::parts::Outcome;
use starter_game::tuning;
use tickora_audio::Occluder;
use tickora_audio::component::audio_rng;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::sim::Runner;
use tickora_objects::way::{Around, Muffling};
use tickora_physics::{Channel, CharacterMovement, CharacterTuning, QueryParams};
use tickora_play::{Mode, Mover, Place, Stalker};

const AHEAD: Command = Command::Move {
    forward: 1,
    right: 0,
};
const HALL: [&str; 7] = [
    "##########",
    "#S......M#",
    "#........#",
    "#........#",
    "#........#",
    "########D#",
    "#######E.#",
];

fn mesh(id: &str, model: &str, at: [i32; 3], yaw: i32, more: &str) -> String {
    format!(
        r#"{{"id": "mesh-{id}", "kind": "mesh", "at": {at:?}, "turn": [0, {yaw}, 0], "set": {{"mesh": "meshes/{model}.glb"{more}}}}}"#
    )
}

fn letters(rows: &[&str]) -> String {
    format!(r#"{{"id": "tiles-a", "kind": "tiles", "at": [0, 0, 0], "set": {{"rows": {rows:?}}}}}"#)
}

fn open_ground(more: &[String]) -> Vec<String> {
    let mut objects: Vec<String> = (0..6)
        .flat_map(|x| (0..3).map(move |y| (x, y)))
        .map(|(x, y)| {
            let at = [100 + x * 200, 100 + y * 200, 0];
            mesh(&format!("floor{x}{y}"), "floor", at, 0, "")
        })
        .collect();
    objects.push(r#"{"id": "start-a", "kind": "start", "at": [150, 300, 0]}"#.to_string());
    objects.extend_from_slice(more);
    objects
}

fn plan(objects: &[String]) -> Result<Plan, String> {
    let objects = objects.join(",");
    let text =
        format!(r#"{{"format": "tickora-level 0", "name": "Test", "objects": [{objects}]}}"#);
    Plan::read(text.as_bytes())
}

struct Play {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
}

impl Play {
    fn new(objects: &[String]) -> Play {
        Play::seeded(objects, 1)
    }

    fn seeded(objects: &[String], seed: u64) -> Play {
        let plan = Arc::new(plan(objects).unwrap_or_else(|error| panic!("{error}")));
        Play {
            runner: Runner::new(Cellar::new(plan, audio_rng(seed)), seed),
            log: InputLog::new(),
        }
    }

    fn say(&mut self, command: Command) {
        self.log.push(self.runner.tick(), command);
    }

    fn wait(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.runner.step(&self.log);
        }
    }

    fn walk(&mut self, ticks: u32) -> [f64; 3] {
        self.say(AHEAD);
        self.wait(ticks);
        self.place()
    }

    fn cellar(&self) -> &Cellar {
        self.runner.sim()
    }

    fn place(&self) -> [f64; 3] {
        let at: &Location = self.cellar().player();
        [at.x, at.y, at.z].map(Fx::to_f64)
    }

    fn creature_fits(&self) -> bool {
        let at: Location = *self.cellar().creature().unwrap();
        let body = tuning::body();
        let slim = CharacterTuning {
            radius: body.radius - Fx::from_int(2),
            ..body
        };
        let characters = QueryParams::on(Channel::Characters);
        let physics = self.cellar().physics().unwrap();
        slim.stand(physics, at, body.max_step_height, &characters)
            .is_some()
    }
}

#[test]
fn a_placed_thing_stops_the_player_unless_its_collision_is_switched_off() {
    let reached = |model: &str, more: &str| {
        let thing = mesh("thing", model, [500, 300, 0], 180, more);
        Play::new(&open_ground(&[thing])).walk(150)[0]
    };
    for way in ["auto", "triangles", "convex", "box"] {
        let x = reached("wall_a", &format!(r#", "collision": "{way}""#));
        assert!((461.0..471.0).contains(&x), "{way}: {x}");
    }
    let x = reached("crates", "");
    assert!((380.0..500.0).contains(&x), "{x}");
    let x = reached("wall_a", r#", "collision": "none""#);
    assert!((x - 750.0).abs() < 1.0, "{x}");
}

#[test]
fn the_player_slides_along_a_thing_he_walks_into_at_a_slant() {
    let walls = [300, 500].map(|y| mesh(&format!("wall{y}"), "wall_a", [500, y, 0], 180, ""));
    let mut play = Play::new(&open_ground(&walls));
    play.say(Command::Look {
        yaw: 3_000,
        pitch: 0,
    });
    let before = play.walk(95);
    let after = play.walk(20);
    assert!((after[0] - before[0]).abs() < 8.0, "{before:?} {after:?}");
    assert!(after[1] - before[1] > 25.0, "{before:?} {after:?}");
}

#[test]
fn the_player_steps_onto_a_low_thing_and_down_again_and_not_onto_a_high_one() {
    let slab = |height: i32| mesh("slab", "floor", [500, 300, height], 0, "");
    let mut play = Play::new(&open_ground(&[slab(25)]));
    let on_top = play.walk(80);
    assert!((on_top[2] - 25.0).abs() < 1.0, "{on_top:?}");
    let feet: Location = *play.cellar().player();
    let eye = play.cellar().eye().z - feet.z;
    assert!((eye.to_f64() - 165.0).abs() < 3.0, "{eye:?}");
    let beyond = play.walk(70);
    assert!(beyond[0] > 700.0 && beyond[2].abs() < 1.0, "{beyond:?}");
    let stopped = Play::new(&open_ground(&[slab(45)])).walk(150);
    assert!(stopped[0] < 385.0 && stopped[2].abs() < 1.0, "{stopped:?}");
}

#[test]
fn who_falls_off_the_edge_of_everything_starts_again_at_the_start() {
    let mut play = Play::new(&open_ground(&[]));
    play.say(Command::Look {
        yaw: 18_000,
        pitch: 0,
    });
    play.walk(80);
    assert!(play.place()[2] < -10.0, "{:?}", play.place());
    let back = (0..400).any(|_| {
        play.wait(1);
        play.place() == [150.0, 300.0, 0.0]
    });
    assert!(back);
    assert!(play.cellar().player::<CharacterMovement>().velocity.z >= Fx::ZERO);
}

#[test]
fn a_level_whose_floor_is_no_floor_of_the_starter_can_be_walked() {
    let floor = |index: i32| {
        let at = [100 + index * 200, 100, 60];
        mesh(&format!("floor{index}"), "floor", at, 0, "")
    };
    let mut objects: Vec<String> = (0..4).map(floor).collect();
    let start = |z: i32| format!(r#"{{"id": "start-a", "kind": "start", "at": [100, 100, {z}]}}"#);
    objects.push(start(80));
    let end = Play::new(&objects).walk(100);
    assert!(
        (end[0] - 500.0).abs() < 1.0 && (end[2] - 60.0).abs() < 1.0,
        "{end:?}"
    );
    for (z, extra) in [(0, None), (80, Some([100, 100, 60]))] {
        objects[4] = start(z);
        let mut objects = objects.clone();
        objects.extend(extra.map(|at| mesh("crates", "crates", at, 0, "")));
        let error = plan(&objects).err().expect("the start is refused");
        assert!(error.contains("inside something solid"), "{error}");
    }
}

fn hall(more: &[String]) -> Vec<String> {
    let mut objects = vec![letters(&HALL)];
    objects.extend_from_slice(more);
    objects
}

fn wall_across(more: &str) -> Vec<String> {
    [1100, 900]
        .iter()
        .map(|x| mesh(&format!("wall{x}"), "wall_a", [*x, 1000, 0], 90, more))
        .collect()
}

#[test]
fn the_creature_goes_round_a_placed_wall_and_catches_the_player() {
    let mut play = Play::new(&hall(&wall_across("")));
    let from: Location = *play.cellar().creature().unwrap();
    assert_eq!(from.y, Fx::from_int(1_700));
    let mut lowest = from.x;
    for tick in 0..3_000 {
        if tick % 60 == 0 {
            play.say(Command::Lamp);
        }
        if tick % 300 == 0 {
            play.say(Command::Run(true));
            play.say(AHEAD);
        }
        play.wait(1);
        let at: Location = *play.cellar().creature().unwrap();
        lowest = lowest.min(at.x);
        assert!(play.creature_fits(), "tick {tick}: {at:?}");
        if play.cellar().outcome() == Outcome::Caught {
            break;
        }
    }
    assert_eq!(play.cellar().outcome(), Outcome::Caught);
    assert!(lowest < Fx::from_int(790), "{lowest:?}");
}

#[test]
fn a_placed_wall_hides_the_player_and_one_that_can_be_seen_through_does_not() {
    let seen = |more: &str| {
        let mut objects = hall(&wall_across(more));
        objects.extend(
            [1_300, 700, 500].map(|x| mesh(&format!("wall{x}"), "wall_a", [x, 1000, 0], 90, more)),
        );
        let mut play = Play::new(&objects);
        (0..400).any(|_| {
            play.wait(1);
            play.cellar().creature::<Stalker>().unwrap().sees_quarry
        })
    };
    assert!(!seen(""));
    assert!(seen(r#", "collision_profile": "see_through""#));
    assert!(seen(r#", "collision": "none""#));
}

#[test]
fn a_placed_wall_muffles_what_is_behind_it_and_a_crate_does_not() {
    let behind = |objects: &[String]| {
        let play = Play::new(objects);
        let cellar = play.cellar();
        let solids = cellar.plan().solids.as_ref().unwrap();
        let muffling = Muffling::new(
            cellar.physics().unwrap(),
            solids.nodes(true),
            tuning::person(),
            tuning::WALLS_MUFFLE,
        );
        let at = |y: i32| Location::new(Fx::from_int(1_100), Fx::from_int(y), Fx::ZERO);
        let ears = Location {
            z: Fx::from_int(165),
            ..at(700)
        };
        muffling.occlusion(ears, at(1_300))
    };
    let low = mesh("crates", "barrels", [1_100, 1_000, 0], 0, "");
    assert_eq!(behind(&hall(&[low])), 0);
    let least = tuning::WALLS_MUFFLE.blocked_at_least;
    let full = tickora_audio::mixer::UNITY;
    let round = behind(&hall(&wall_across("")));
    assert!((least..full).contains(&round), "{round}");
}

#[test]
fn the_shut_door_and_the_walls_of_the_letters_hold_among_placed_things() {
    let rows = ["#####", "#S.D#", "###.#", "#M#E#", "#####"];
    let mut objects = vec![letters(&rows)];
    objects.push(mesh("bit", "flask", [300, 300, 0], 0, ""));
    let mut play = Play::new(&objects);
    play.say(Command::Look {
        yaw: 9_000 - play.cellar().player::<Mover>().yaw,
        pitch: 0,
    });
    let stopped = play.walk(120);
    assert!((stopped[1] - 570.0).abs() < 1.0, "{stopped:?}");
    play.say(Command::Use);
    let through = play.walk(60);
    assert!(
        (stopped[1] + 100.0..=771.0).contains(&through[1]),
        "{through:?}"
    );
}

#[test]
fn a_creature_among_many_things_never_stands_in_one_and_never_stops_for_good() {
    let mut rng = tickora_core::rng::Rng::from_seed(7);
    for seed in 0..12 {
        let things: Vec<String> = (0..12)
            .map(|index| {
                let model = ["crates", "barrels", "wall_a"][index % 3];
                let at = [
                    600 + rng.below(700) as i32,
                    450 + rng.below(1_000) as i32,
                    0,
                ];
                mesh(
                    &format!("thing{index}"),
                    model,
                    at,
                    rng.below(360) as i32,
                    "",
                )
            })
            .collect();
        let mut play = Play::seeded(&hall(&things), seed);
        play.say(Command::Lamp);
        let mut still = 0;
        let mut travelled = 0.0;
        for tick in 0..4_000 {
            let before: Location = *play.cellar().creature().unwrap();
            play.wait(1);
            let after: Location = *play.cellar().creature().unwrap();
            let stalker: &Stalker = play.cellar().creature().unwrap();
            let waits = stalker.timer > 0 || stalker.mode == Mode::Search;
            let moved = tickora_play::mover::distance(before, after).to_f64();
            travelled += moved;
            still = if moved > 0.0 || waits { 0 } else { still + 1 };
            assert!(
                still < 30,
                "seed {seed} tick {tick}: stuck at {after:?} {stalker:?}"
            );
            assert!(play.creature_fits(), "seed {seed} tick {tick}: {after:?}");
            if play.cellar().outcome() != Outcome::Playing {
                break;
            }
        }
        assert!(travelled > 300.0, "seed {seed}: {travelled}");
    }
}

#[test]
fn the_creature_climbs_a_low_step_and_comes_down_again() {
    let slabs: Vec<String> = [500, 700, 900, 1_100]
        .into_iter()
        .flat_map(|x| [900, 1_100].map(|y| (x, y)))
        .map(|(x, y)| mesh(&format!("slab{x}{y}"), "floor", [x, y, 25], 0, ""))
        .collect();
    let mut play = Play::new(&hall(&slabs));
    let (mut on_top, mut beyond) = (0, false);
    for tick in 0..3_000 {
        if tick % 60 == 0 {
            play.say(Command::Lamp);
        }
        play.wait(1);
        let at: Location = *play.cellar().creature().unwrap();
        let (y, z) = (at.y.to_f64(), at.z.to_f64());
        if (830.0..1_170.0).contains(&y) {
            assert!((z - 25.0).abs() < 1.0, "tick {tick}: {at:?}");
            on_top += 1;
        } else if !(750.0..1_250.0).contains(&y) {
            assert!(z.abs() < 1.0, "tick {tick}: {at:?}");
            beyond |= y < 750.0;
        }
        if play.cellar().outcome() == Outcome::Caught {
            break;
        }
    }
    assert!(on_top > 30 && beyond, "{on_top} {beyond}");
}

#[test]
fn the_creature_does_not_catch_a_player_who_stands_well_above_it() {
    let play = Play::new(&hall(&[mesh("bit", "flask", [500, 1_700, 0], 0, "")]));
    let cellar = play.cellar();
    let creature: Location = *cellar.creature().unwrap();
    let solids = cellar.plan().solids.as_ref();
    let caught = |height: i32| {
        let player = Location {
            y: creature.y - Fx::from_int(60),
            z: creature.z + Fx::from_int(height),
            ..creature
        };
        let around = Around {
            physics: cellar.physics().unwrap(),
            nodes: solids.unwrap().nodes(true).unwrap(),
            creature,
            player,
            person: tuning::person(),
        };
        assert!(around.clear(&creature, &player), "{height}");
        around.within_arms(&creature, &player)
    };
    let arms = tuning::CREATURE_ARMS_CM;
    assert!(caught(0) && caught(arms) && caught(-arms));
    assert!(!caught(arms + 1) && !caught(arms + 40));
}
