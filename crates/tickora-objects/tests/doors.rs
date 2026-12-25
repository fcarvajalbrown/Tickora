mod support;

use support::{Closures, Game, at, read};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_core::save::Parts;
use tickora_objects::{DoorState, Hands, KeyState, Prompt};
use tickora_physics::{
    BodySetup, Channel, PhysicsWorld, Placed, Placement, QueryParams, Shape,
};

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
    *game.world.query::<DoorState>()[0].1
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
    assert_eq!(game.objects.sounds(), ["key.wav"]);
    assert_eq!(game.objects.noises().len(), 1);
    assert_eq!(prompt(&game), Some(Prompt::offer("unlock the door")));
    assert_eq!(game.press(front()).as_deref(), Some("door-a"));
    assert_eq!(game.objects.sounds(), ["unlock.wav", "open.wav"]);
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
    assert_eq!(game.objects.sounds(), ["shut.wav"]);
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
        rattles += game.objects.sounds().len();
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
    let notice = Prompt::notice("something is in the doorway");
    let offered = game.prompt(in_the_way()).map(|(_, prompt)| prompt);
    assert_eq!(offered, Some(notice));
    game.stay(front(), 40);
    let free = state(&game);
    assert!(!free.waits && free.swing == 40, "{free:?}");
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

fn wander(door: &str, ticks: u32, with_loads: bool) -> (Game<Closures>, u32, u32) {
    let mut game = game(&[door, KEY]);
    let mut steps = Rng::from_seed(23);
    let mut feet = at(120, 120, 0);
    let (mut opened, mut waited) = (0, 0);
    for tick in 0..ticks {
        let [x, y] = [0; 2].map(|_| Fx::from_int(steps.below(19) as i32 - 9));
        let most = Fx::from_int(140);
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
    for (yaw, leaves, ticks) in [
        (0, "left", 100_000),
        (37, "right", 20_000),
        (-120, "both", 20_000),
    ] {
        let door = turned_door(yaw, &format!(r#", "leaves": "{leaves}""#));
        let (_, opened, waited) = wander(&door, ticks, false);
        assert!(opened > ticks / 200, "{leaves}: opened {opened} times");
        assert!(waited > ticks / 200, "{leaves}: waited {waited} ticks");
    }
}

#[test]
fn saving_and_loading_a_door_on_every_tick_changes_nothing() {
    let door = door("");
    let (plain, opened, waited) = wander(&door, 2_000, false);
    let (loaded, again, waited_again) = wander(&door, 2_000, true);
    assert!(opened > 0 && waited > 0);
    assert_eq!((opened, waited), (again, waited_again));
    assert_eq!(plain.hash(), loaded.hash());
}
