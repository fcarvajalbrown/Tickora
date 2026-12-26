mod support;

use support::{Closures, Game, at, read};
use tickora_core::ecs::{Component, Entity};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_core::save::Parts;
use tickora_objects::{DoorState, Hands, KeyState, Prompt, Thing};
use tickora_physics::{
    BodySetup, Channel, CharacterInput, CharacterMovement, CharacterTuning, PhysicsWorld, Placed,
    Placement, QueryParams, Shape, turn::sin_cos,
};

const SAME_WANDER: u64 = 11_574_889_235_976_653_506;
const SAME_WALKERS: [u64; 2] = [15_535_645_773_101_526_705, 4_441_399_083_789_685_614];

const KEY: &str = r#"{"id": "key-a", "kind": "key", "name": "cellar key", "at": [100, 40, 0],
    "set": {"model": "key.glb", "sound": "key.wav"}}"#;

fn door(set: &str) -> String {
    turned_door(0, set)
}

fn turned_door(yaw: i32, set: &str) -> String {
    format!(
        r#"{{"id": "door-a", "kind": "door", "name": "Gate", "at": [0, 0, 0], "turn": [0, {yaw}, 0], "set": {{"model": "door.glb"{set}}}}}"#
    )
}

fn game(objects: &[&str]) -> Game<Closures> {
    let functions = Closures::default().with("open", |room, _, _| {
        let door = room.object("Gate")?;
        room.act(&door, "open")
    });
    let mut game = Game::new(read(objects), functions);
    game.gaze = at(-1, 0, 0);
    game
}

fn front() -> Location {
    at(100, 0, 0)
}

fn in_the_way() -> Location {
    at(-60, 0, 0)
}

fn state(game: &Game<Closures>) -> DoorState {
    game.world.query::<DoorState>()[0].1.clone()
}

fn prompt(game: &Game<Closures>) -> Option<Prompt> {
    game.prompt(front()).map(|(_, prompt)| prompt)
}

fn event(tick: u64, object: &str, event: &str) -> (u64, String, String) {
    (tick, object.to_string(), event.to_string())
}

fn body(feet: Location, radius: i32) -> (Shape, Placement) {
    let shape = Shape::Capsule {
        radius: Fx::from_int(radius),
        half_height: Fx::from_int(95),
    };
    let middle = Location::new(feet.x, feet.y, feet.z + Fx::from_int(95));
    (shape, Placement::at(middle))
}

fn touches_a_door(game: &Game<Closures>, feet: Location, radius: i32) -> bool {
    let (shape, place) = body(feet, radius);
    let params = QueryParams::on(Channel::Characters);
    let struck = game.physics.overlap(&shape, place, &params).unwrap();
    !struck.is_empty()
}

#[test]
fn locked_tried_key_taken_unlocked_and_opened_come_in_that_order() {
    let door = door(
        r#", "locked": true, "key": "key-a", "open_sound": "open.wav", "unlock_sound": "unlock.wav", "shut_sound": "shut.wav""#,
    );
    let mut game = game(&[&door, KEY]);
    assert_eq!(prompt(&game), Some(Prompt::notice("locked")));
    assert_eq!(game.press(front()).as_deref(), Some("door-a"));
    assert_eq!(game.objects.said(), Some("It is locked."));
    assert!(!state(&game).is_open());
    game.step(front(), Some("key-a"));
    assert_eq!(game.objects.said(), Some("You have the cellar key"));
    assert_eq!(game.heard(), ["key.wav"]);
    assert_eq!(game.objects.sounds()[0].at, at(100, 40, 0));
    assert_eq!(game.objects.noises().len(), 1);
    assert_eq!(prompt(&game), Some(Prompt::offer("unlock the door")));
    assert_eq!(game.press(front()).as_deref(), Some("door-a"));
    assert_eq!(game.heard(), ["unlock.wav", "open.wav"]);
    let noise = game.objects.noises()[0];
    assert_eq!(noise.location, at(0, 0, 0));
    assert_eq!(noise.loudness, Fx::from_int(80) / Fx::from_int(100));
    game.stay(front(), 39);
    assert_eq!(state(&game).swing, 40);
    game.step(front(), Some("door-a"));
    game.stay(front(), 38);
    assert!(state(&game).is_open());
    game.step(front(), None);
    assert!(!state(&game).is_open());
    assert_eq!(game.heard(), ["shut.wav"]);
    assert_eq!(prompt(&game), Some(Prompt::offer("open the door")));
    let wanted = [
        event(0, "door-a", "tried_locked"),
        event(1, "key-a", "taken"),
        event(2, "key-a", "used"),
        event(2, "door-a", "unlocked"),
        event(2, "door-a", "opened"),
        event(81, "door-a", "shut"),
    ];
    assert_eq!(game.happened(), wanted);
}

#[test]
fn a_key_that_is_used_up_opens_one_door() {
    let first = door(r#", "locked": true, "key": "key-a""#);
    let second = first.replace("door-a", "door-b").replace("Gate", "Other");
    let key = KEY.replace("\"sound\"", "\"used_up\": true, \"sound\"");
    let mut game = game(&[&first, &second, &key]);
    game.step(front(), Some("key-a"));
    game.step(front(), Some("door-a"));
    assert_eq!(*game.world.query::<KeyState>()[0].1, KeyState::Gone);
    game.step(front(), Some("door-b"));
    let last = game.happened().pop();
    assert_eq!(last, Some(event(2, "door-b", "tried_locked")));
    game.step(front(), Some("key-a"));
    assert_eq!(game.happened().len(), 5);
}

#[test]
fn a_locked_door_rattles_at_most_twice_a_second() {
    let door = door(r#", "locked": true, "locked_sound": "rattle.wav""#);
    let mut game = game(&[&door]);
    let mut rattles = 0;
    for _ in 0..60 {
        game.step(front(), Some("door-a"));
        rattles += game.heard().len();
    }
    assert_eq!(rattles, 2);
    assert_eq!(game.happened().len(), 60);
}

#[test]
fn a_door_with_events_ignores_use_and_opens_by_a_function() {
    let door = door(r#", "opens_by": "events""#);
    let lever = r#"{"id": "trigger-lever", "kind": "trigger", "at": [500, 0, 0],
        "on": [{"when": "entered", "run": "open"}]}"#;
    let mut game = game(&[&door, lever]);
    assert_eq!(prompt(&game), None);
    assert_eq!(game.press(front()), None);
    game.step(front(), Some("door-a"));
    assert_eq!(game.happened(), []);
    game.step(at(500, 0, 0), None);
    game.step(at(500, 0, 0), None);
    let wanted = [
        event(2, "trigger-lever", "entered"),
        event(3, "door-a", "opened"),
    ];
    assert_eq!(game.happened(), wanted);
    assert_eq!(state(&game).swing, 1);
}

#[test]
fn a_function_cannot_open_a_locked_door_but_can_lock_one_that_is_open() {
    let started = r#", "on": [{"when": "started", "run": "f"}]"#;
    let after = |set: &str, actions: &'static [&'static str]| {
        let functions = Closures::default().with("f", move |room, _, _| {
            let door = room.object("Gate")?;
            actions.iter().try_for_each(|it| room.act(&door, it))
        });
        let level = support::level_with(started, &[&door(set)]);
        let mut game = Game::new(level, functions);
        game.stay(front(), 100);
        assert_eq!(game.mistakes(), [""; 0]);
        let state = state(&game);
        (state.is_open(), state.locked)
    };
    let locked = r#", "locked": true"#;
    assert_eq!(after(locked, &["open"]), (false, true));
    assert_eq!(after(locked, &["unlock", "open"]), (true, false));
    assert_eq!(after("", &["open", "lock"]), (true, true));
    let open = r#", "starts_open": true"#;
    assert_eq!(after(open, &["lock", "shut"]), (false, true));
    assert_eq!(after(open, &["toggle", "toggle"]), (true, false));
}

#[test]
fn a_door_waits_for_whoever_is_in_the_way_and_then_goes_on() {
    let mut game = game(&[&door("")]);
    game.step(in_the_way(), Some("door-a"));
    game.stay(in_the_way(), 100);
    let stuck = state(&game);
    assert!(stuck.waits && stuck.swing < 40, "{stuck:?}");
    assert!(!touches_a_door(&game, in_the_way(), 34));
    game.gaze = at(1, 0, 0);
    let turns_back = Prompt::offer("shut the door");
    let offered = game.prompt(in_the_way()).map(|(_, prompt)| prompt);
    assert_eq!(offered, Some(turns_back));
    game.stay(front(), 40);
    let free = state(&game);
    assert!(!free.waits && free.swing == 40, "{free:?}");
}

#[test]
fn use_turns_a_waiting_door_back_so_nobody_is_shut_in() {
    let mut game = game(&[&door("")]);
    game.step(in_the_way(), Some("door-a"));
    game.stay(in_the_way(), 100);
    assert!(state(&game).waits);
    game.gaze = at(1, 0, 0);
    assert_eq!(game.press(in_the_way()).as_deref(), Some("door-a"));
    game.stay(in_the_way(), 40);
    let shut = state(&game);
    assert!(!shut.is_open() && !shut.waits, "{shut:?}");
}

#[test]
fn the_event_of_a_shut_door_says_who_shut_it() {
    let started = r#", "on": [{"when": "started", "run": "shut"}]"#;
    let functions = Closures::default().with("shut", |room, _, _| {
        let door = room.object("Gate")?;
        room.act(&door, "shut")
    });
    let open = door(r#", "starts_open": true"#);
    let by_a_function = Game::new(support::level_with(started, &[&open]), functions);
    let by_use = game(&[&open]);
    for (mut game, used, wanted) in [
        (by_a_function, None, None),
        (by_use, Some("door-a"), Some(Thing::Player)),
    ] {
        game.step(front(), used);
        game.stay(front(), 20);
        game.load(game.save()).unwrap();
        game.stay(front(), 19);
        let shut = game.objects.events().iter().find(|it| it.event == "shut");
        assert_eq!(shut.unwrap().who, wanted);
    }
}

#[test]
fn a_door_told_to_open_and_shut_at_once_is_heard_twice() {
    let started = r#", "on": [{"when": "started", "run": "slam"}]"#;
    let functions = Closures::default().with("slam", |room, _, _| {
        let door = room.object("Gate")?;
        room.act(&door, "open")?;
        room.act(&door, "shut")
    });
    let door = door(r#", "open_sound": "open.wav", "shut_sound": "shut.wav""#);
    let mut game = Game::new(support::level_with(started, &[&door]), functions);
    game.step(front(), None);
    let wanted = [event(0, "door-a", "opened"), event(0, "door-a", "shut")];
    assert_eq!(game.happened(), wanted);
    assert_eq!(game.heard(), ["open.wav", "shut.wav"]);
    assert_eq!(game.objects.noises().len(), 2);
}

#[test]
fn a_wide_leaf_does_not_jump_over_a_small_loose_thing_at_its_tip() {
    let door = door(r#", "width": 400, "opens_to": 170, "swing_time": 0.05"#);
    let shape = Shape::Sphere {
        radius: Fx::from_int(3),
    };
    let held = (0..24).all(|step| {
        let mut game = game(&[&door]);
        let (sine, cosine) = sin_cos(Fx::from_ratio(60 * 10 + step, 10));
        let far = Fx::from_int(385);
        let place = Location::new(
            -(far * sine),
            Fx::from_int(200) - far * cosine,
            Fx::from_int(3),
        );
        let setup = BodySetup::loose(vec![Placed::from(shape.clone())], Fx::from_int(1));
        let bottle = game.world.spawn();
        let place = Placement::at(place);
        game.physics.spawn_body(bottle, setup, place).unwrap();
        game.step(at(500, 0, 0), Some("door-a"));
        game.stay(at(500, 0, 0), 20);
        state(&game).waits
    });
    assert!(held);
}

#[test]
fn a_fast_wide_door_does_not_jump_over_anybody() {
    let door = door(r#", "width": 400, "opens_to": 170, "swing_time": 0.05"#);
    let mut game = game(&[&door]);
    let far_in = at(-150, 100, 0);
    game.step(far_in, Some("door-a"));
    game.stay(far_in, 20);
    let stuck = state(&game);
    assert!(stuck.waits && stuck.swing < 3, "{stuck:?}");
}

#[test]
fn a_loose_crate_holds_a_door_and_a_fixed_one_does_not() {
    let half = Fx::from_int(20);
    let shape = Shape::Box {
        half: Location::new(half, half, half),
    };
    let crates = [
        BodySetup::loose(vec![Placed::from(shape.clone())], Fx::from_int(10)),
        BodySetup::fixed(vec![Placed::from(shape)]),
    ];
    let waits = crates.map(|setup| {
        let mut game = game(&[&door("")]);
        let entity = game.world.spawn();
        let place = Placement::at(at(-60, 0, 20));
        game.physics.spawn_body(entity, setup, place).unwrap();
        game.step(front(), Some("door-a"));
        game.stay(front(), 60);
        state(&game).waits
    });
    assert_eq!(waits, [true, false]);
}

#[test]
fn physics_saved_and_loaded_while_a_door_swings_stays_the_same() {
    let play = |with_loads: bool| {
        let mut game = game(&[&door("")]);
        let mut hashes = Vec::new();
        for tick in 0..50 {
            game.step(front(), (tick == 0).then_some("door-a"));
            hashes.push(game.physics.state_hash());
            if with_loads {
                let mut parts = Parts::default();
                game.physics.save(&mut parts).unwrap();
                game.physics = PhysicsWorld::new();
                game.physics.load(&mut parts).unwrap();
            }
        }
        hashes
    };
    assert_eq!(play(true), play(false));
}

#[test]
fn a_broken_door_is_gone() {
    let mut game = game(&[&door("")]);
    game.step(front(), None);
    assert!(touches_a_door(&game, at(0, 0, 0), 35));
    game.world.query_mut::<DoorState>()[0].1.broken = true;
    game.step(front(), Some("door-a"));
    assert!(!touches_a_door(&game, at(0, 0, 0), 35));
    assert_eq!(prompt(&game), None);
    assert_eq!(game.happened(), []);
}

fn whole_hash(game: &Game<Closures>) -> u64 {
    let mut hasher = StateHasher::new();
    hasher.write_u64(game.hash());
    hasher.write_u64(game.physics.state_hash());
    hasher.finish()
}

fn wander(door: &str, ticks: u32, room: i32, with_loads: bool) -> (Game<Closures>, u32, u32) {
    let mut game = game(&[door, KEY]);
    let mut steps = Rng::from_seed(23);
    let mut feet = at(120, 120, 0);
    let (mut opened, mut waited) = (0, 0);
    for tick in 0..ticks {
        let [x, y] = [0; 2].map(|_| Fx::from_int(steps.below(19) as i32 - 9));
        let most = Fx::from_int(room);
        let next = Location::new(
            (feet.x + x).clamp(-most, most),
            (feet.y + y).clamp(-most, most),
            feet.z,
        );
        if !touches_a_door(&game, next, 35) {
            feet = next;
        }
        let used = steps.chance(1, 25).then_some("door-a");
        game.step(feet, used);
        assert!(!touches_a_door(&game, feet, 34), "tick {tick}, {feet:?}");
        let events = game.objects.events().iter();
        opened += events.filter(|it| it.event == "opened").count() as u32;
        waited += u32::from(state(&game).waits);
        if with_loads {
            let before = game.hash();
            game.load(game.save()).unwrap();
            assert_eq!(game.hash(), before);
        }
    }
    (game, opened, waited)
}

#[test]
fn a_door_never_overlaps_the_player_in_a_hundred_thousand_random_ticks() {
    for (yaw, leaves, ticks, room) in [
        (0, "left", 100_000, 140),
        (37, "right", 20_000, 140),
        (-120, "both", 20_000, 100),
    ] {
        let door = turned_door(yaw, &format!(r#", "leaves": "{leaves}""#));
        let (_, opened, waited) = wander(&door, ticks, room, false);
        assert!(opened > ticks / 200, "{leaves}: opened {opened} times");
        assert!(waited > ticks / 200, "{leaves}: waited {waited} ticks");
    }
}

#[test]
fn saving_and_loading_a_door_on_every_tick_changes_nothing() {
    let door = door("");
    let (plain, opened, waited) = wander(&door, 2_000, 140, false);
    let (loaded, again, waited_again) = wander(&door, 2_000, 140, true);
    assert!(opened > 0 && waited > 0);
    assert_eq!((opened, waited), (again, waited_again));
    assert_eq!(plain.hash(), loaded.hash());
    assert_eq!(whole_hash(&plain), SAME_WANDER);
}

struct Walker {
    game: Game<Closures>,
    tuning: CharacterTuning,
    movement: CharacterMovement,
    feet: Location,
}

impl Walker {
    fn before(door: &str, feet: Location) -> Walker {
        let mut game = game(&[door, KEY]);
        for (middle, half) in [
            (at(0, 0, -10), at(600, 600, 10)),
            (at(0, 332, 150), at(5, 267, 150)),
            (at(0, -332, 150), at(5, 267, 150)),
            (at(605, 0, 150), at(5, 600, 150)),
            (at(-605, 0, 150), at(5, 600, 150)),
            (at(0, 605, 150), at(600, 5, 150)),
            (at(0, -605, 150), at(600, 5, 150)),
        ] {
            let entity = game.world.spawn();
            let setup = BodySetup::fixed(vec![Placed::from(Shape::Box { half })]);
            let place = Placement::at(middle);
            game.physics.spawn_body(entity, setup, place).unwrap();
        }
        let tuning = CharacterTuning::default();
        Walker {
            game,
            tuning,
            movement: CharacterMovement::standing(&tuning, feet),
            feet,
        }
    }

    fn step(&mut self, input: &CharacterInput, used: Option<&str>) {
        self.game.step(self.feet, used);
        let params = QueryParams::on(Channel::Characters);
        let physics = &self.game.physics;
        self.movement
            .step(physics, &self.tuning, &mut self.feet, input, &params);
    }

    fn walk(&mut self, yaw: i32, ticks: u32) {
        let input = CharacterInput {
            forward: 1,
            yaw: Fx::from_int(yaw),
            ..CharacterInput::default()
        };
        for _ in 0..ticks {
            self.step(&input, None);
        }
    }
}

#[test]
fn a_walking_player_is_stopped_by_a_shut_door_and_goes_through_an_open_one() {
    let mut walker = Walker::before(&door(""), at(150, 0, 0));
    walker.walk(180, 120);
    let stopped_at = walker.feet.x;
    assert!(stopped_at >= Fx::from_int(37) && stopped_at < Fx::from_int(40));
    walker.step(&CharacterInput::default(), Some("door-a"));
    walker.walk(180, 180);
    assert_eq!(state(&walker.game).swing, 40);
    assert!(walker.feet.x < Fx::from_int(-200), "{:?}", walker.feet);
}

#[test]
fn a_slow_door_waits_for_a_player_who_stands_still_and_never_pushes_him() {
    let mut held = 0;
    for (swing_time, turns) in [("2", 140), ("10", 700), ("60", 3_700)] {
        let door = door(&format!(r#", "swing_time": {swing_time}"#));
        for (x, y) in (0..5).flat_map(|x| (0..5).map(move |y| (x, y))) {
            let mut walker = Walker::before(&door, at(-40 - 17 * x, 23 * y - 46, 0));
            let stands = CharacterInput::default();
            for _ in 0..20 {
                walker.step(&stands, None);
            }
            let before = walker.feet;
            walker.step(&stands, Some("door-a"));
            for _ in 0..turns {
                walker.step(&stands, None);
            }
            held += u32::from(state(&walker.game).waits);
            assert_eq!(walker.feet, before, "{swing_time} s, {before:?}");
        }
    }
    assert!(held > 40, "{held}");
}

#[test]
fn a_slow_door_opens_before_a_player_who_leans_on_it() {
    let mut stuck = Vec::new();
    for (leaves, swing_time) in [
        ("left", 12),
        ("left", 20),
        ("left", 30),
        ("left", 60),
        ("right", 30),
        ("both", 30),
    ] {
        let set = format!(r#", "leaves": "{leaves}", "swing_time": {swing_time}"#);
        let door = door(&set);
        for y in (-15..=15).step_by(3) {
            let mut walker = Walker::before(&door, at(60, y, 0));
            walker.walk(180, 60);
            walker.step(&CharacterInput::default(), Some("door-a"));
            walker.walk(180, 60 * swing_time + 60);
            let door = state(&walker.game);
            if door.swing < 60 * swing_time {
                stuck.push((leaves, swing_time, y, door.swing, walker.feet));
            }
        }
    }
    assert!(stuck.is_empty(), "{stuck:?}");
}

#[test]
fn a_slow_door_goes_on_when_a_player_stops_leaning_on_it() {
    let mut held = Vec::new();
    for (leaves, swing_time) in [("left", 30), ("right", 30), ("left", 60)] {
        let door = door(&format!(
            r#", "leaves": "{leaves}", "swing_time": {swing_time}"#
        ));
        for (y, leans) in (-15..=15).flat_map(|y| [(y, 10), (y, 60), (y, 200)]) {
            let mut walker = Walker::before(&door, at(60, y, 0));
            walker.walk(180, 60);
            walker.step(&CharacterInput::default(), Some("door-a"));
            walker.walk(180, leans);
            let (stopped_at, before) = (walker.feet, state(&walker.game).swing);
            for _ in 0..120 {
                walker.step(&CharacterInput::default(), None);
            }
            let moved = walker.feet.x - stopped_at.x;
            assert!(moved.abs() < Fx::ONE, "{stopped_at:?} {:?}", walker.feet);
            if state(&walker.game).swing != before + 120 {
                held.push((leaves, swing_time, y, leans));
            }
        }
    }
    assert!(held.is_empty(), "{held:?}");
}

#[test]
fn a_door_held_from_both_sides_goes_on_once_either_side_is_clear() {
    for (leaves, swing_time) in [("left", 1), ("left", 30), ("both", 30)] {
        let set = format!(r#", "leaves": "{leaves}", "swing_time": {swing_time}"#);
        for the_player_leaves in [false, true] {
            let mut walker = Walker::before(&door(&set), at(60, 0, 0));
            walker.game.creatures = vec![("other".to_string(), in_the_way())];
            walker.walk(180, 60);
            let hold = |walker: &mut Walker, used: Option<&str>| {
                walker.step(&CharacterInput::default(), used);
                for _ in 0..60 * swing_time {
                    let before = walker.feet.x;
                    walker.walk(180, 1);
                    assert!(walker.feet.x <= before + Fx::ONE / Fx::from_int(2));
                    for feet in [walker.feet, in_the_way()] {
                        assert!(!touches_a_door(&walker.game, up(feet), 34));
                    }
                }
                let door = state(&walker.game);
                assert!(
                    door.waits && door.swing > 0,
                    "{leaves} {swing_time}: {door:?}"
                );
            };
            hold(&mut walker, Some("door-a"));
            hold(&mut walker, Some("door-a"));
            let wanted = if the_player_leaves {
                walker.walk(0, 60 * swing_time as u32);
                0
            } else {
                walker.game.creatures.clear();
                walker.step(&CharacterInput::default(), Some("door-a"));
                walker.walk(180, 60 * swing_time as u32 + 120);
                60 * swing_time as u32
            };
            let door = state(&walker.game);
            assert_eq!(door.swing, wanted, "{leaves} {swing_time}: {door:?}");
        }
    }
}

fn with_a_loose_crate(swing_time: i32, middle: Location, half: i32) -> (Walker, Entity) {
    let door = door(&format!(r#", "swing_time": {swing_time}"#));
    let mut walker = Walker::before(&door, at(300, 300, 0));
    let shape = Shape::Box {
        half: at(half, half, half),
    };
    let entity = walker.game.world.spawn();
    let setup = BodySetup::loose(vec![Placed::from(shape)], Fx::from_int(10));
    let place = Placement::at(middle);
    walker
        .game
        .physics
        .spawn_body(entity, setup, place)
        .unwrap();
    (walker, entity)
}

#[test]
fn a_slow_door_opens_before_a_loose_thing_that_presses_on_it() {
    for (swing_time, speed) in [12, 30, 60]
        .into_iter()
        .flat_map(|it| [(it, 60), (it, 200)])
    {
        for y in [-30, 0, 30] {
            let (mut walker, loose) = with_a_loose_crate(swing_time, at(24, y, 20), 20);
            for tick in 0..60 * swing_time + 300 {
                let physics = &mut walker.game.physics;
                let presses = at(-speed, 0, 0);
                physics.set_speeds(loose, presses, at(0, 0, 0)).unwrap();
                physics.step();
                let used = (tick == 60).then_some("door-a");
                walker.game.step(walker.feet, used);
            }
            let door = state(&walker.game);
            let wanted = 60 * swing_time as u32;
            assert_eq!(door.swing, wanted, "{swing_time} s, {speed}, y {y}");
        }
    }
}

#[test]
fn a_slow_door_never_presses_a_loose_thing_through_a_wall_and_goes_on_without_it() {
    for swing_time in [2, 12, 60] {
        for (half, wall) in [(20, -50), (5, -30), (2, -14)] {
            let middle = at(-5 - half, 0, half);
            let (mut walker, loose) = with_a_loose_crate(swing_time, middle, half);
            let game = &mut walker.game;
            let shape = Shape::Box {
                half: at(5, 60, 100),
            };
            let entity = game.world.spawn();
            let setup = BodySetup::fixed(vec![Placed::from(shape)]);
            let place = Placement::at(at(wall, 0, 100));
            game.physics.spawn_body(entity, setup, place).unwrap();
            for tick in 0..60 * swing_time + 300 {
                game.physics.step();
                game.step(walker.feet, (tick == 0).then_some("door-a"));
                let at = game.physics.body(loose).unwrap().place.at;
                let nearest = Fx::from_int(wall + 5 + half - 1);
                assert!(at.x > nearest && at.x < Fx::ZERO, "tick {tick}: {at:?}");
            }
            let held = state(game);
            assert!(held.waits, "{swing_time} s, half {half}: {held:?}");
            game.physics.remove_body(loose);
            game.stay(walker.feet, 60 * swing_time as u32);
            assert_eq!(state(game).swing, 60 * swing_time as u32);
        }
    }
}

#[test]
fn a_door_that_waits_for_a_walking_player_lets_him_walk_away_from_it() {
    let mut walker = Walker::before(&door(""), at(-60, 0, 0));
    walker.step(&CharacterInput::default(), Some("door-a"));
    walker.walk(0, 60);
    assert!(state(&walker.game).waits);
    assert!(!touches_a_door(&walker.game, up(walker.feet), 34));
    walker.walk(180, 90);
    let free = state(&walker.game);
    assert!(!free.waits && free.swing == 40, "{free:?}");
    assert!(walker.feet.x < Fx::from_int(-200), "{:?}", walker.feet);
}

#[test]
fn a_player_who_walks_at_random_never_ends_up_in_a_door_nor_beyond_a_shut_one() {
    let walkers = [("left", 3), ("both", 4)].map(|(leaves, seed)| {
        let door = door(&format!(r#", "leaves": "{leaves}""#));
        let mut walker = Walker::before(&door, at(150, 0, 0));
        let mut chance = Rng::from_seed(seed);
        let mut input = CharacterInput::default();
        let (mut waited, mut crossed) = (0, 0);
        for tick in 0..20_000 {
            if chance.chance(1, 20) {
                let goal = at(
                    chance.below(361) as i32 - 180,
                    chance.below(81) as i32 - 40,
                    0,
                );
                let [x, y] = [goal.x - walker.feet.x, goal.y - walker.feet.y];
                let far = (x * x + y * y).sqrt().max(Fx::ONE);
                input = CharacterInput {
                    lean: Some([x / far, y / far]),
                    running: chance.chance(1, 3),
                    crouching: chance.chance(1, 5),
                    ..CharacterInput::default()
                };
            }
            let was_beyond = walker.feet.x < Fx::ZERO;
            let used = chance.chance(1, 40).then_some("door-a");
            walker.step(&input, used);
            let door = state(&walker.game);
            let is_beyond = walker.feet.x < Fx::ZERO;
            assert!(
                was_beyond == is_beyond || door.is_open(),
                "{leaves}, tick {tick}: went through a shut door, {:?}",
                walker.feet
            );
            crossed += u32::from(was_beyond != is_beyond);
            waited += u32::from(door.waits);
            assert!(
                !touches_a_door(&walker.game, up(walker.feet), 34),
                "{leaves}, tick {tick}, {:?}, {door:?}",
                walker.feet
            );
        }
        assert!(crossed > 10 && waited > 10, "{crossed} {waited}");
        let mut hasher = StateHasher::new();
        hasher.write_u64(whole_hash(&walker.game));
        walker.movement.hash_into(&mut hasher);
        Component::hash_into(&walker.feet, &mut hasher);
        hasher.finish()
    });
    assert_eq!(walkers, SAME_WALKERS);
}

fn up(feet: Location) -> Location {
    Location::new(feet.x, feet.y, feet.z + Fx::ONE)
}
