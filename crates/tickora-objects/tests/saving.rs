mod support;

use support::{Closures, Game, at, four_rooms, level_with, read};
use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::{Location, Noise};
use tickora_core::rng::Rng;
use tickora_objects::{
    CheckpointState, CreatureState, DoorState, Hands, Kept, NoteState, Prompt, Room,
    SavePlaceState, Thing, Wanted,
};
use tickora_physics::{BodySetup, Placed, Placement, Shape};
use tickora_play::stalker::Mode;
use tickora_project::{Hundredths, Saving, WhileReading};

const STARTED: &str = r#", "on": [{"when": "started", "run": "begin"}]"#;
const TICKS_COMPARED: u32 = 600;

fn save_place(set: &str) -> String {
    format!(
        r#"{{"id": "save_place-a", "kind": "save_place", "at": [80, 0, 170], "set": {{"sound": "saved.wav"{set}}},
        "on": [{{"when": "saved", "run": "saved"}}]}}"#
    )
}

fn checkpoint(set: &str) -> String {
    format!(
        r#"{{"id": "checkpoint-a", "kind": "checkpoint", "at": [1000, 0, 0], "set": {{"size": [200, 200, 200]{set}}}}}"#
    )
}

fn door(set: &str) -> String {
    format!(
        r#"{{"id": "door-a", "kind": "door", "at": [0, 0, 0], "set": {{"model": "door.glb"{set}}}}}"#
    )
}

fn creature(x: i32, set: &str) -> String {
    format!(
        r#"{{"id": "creature-a", "kind": "creature", "at": [{x}, 0, 0], "set": {{"gives_up_after": 1{set}}}}}"#
    )
}

fn here() -> Location {
    at(0, 0, 0)
}

fn inside() -> Location {
    at(1_000, 0, 0)
}

fn far_away() -> Location {
    at(50_000, 0, 0)
}

fn count_saves(room: &mut Room, _: &Thing, _: Option<&Thing>) -> Result<(), String> {
    let before = match room.get("saves") {
        Some(Kept::Whole(count)) => count,
        _ => 0,
    };
    room.set("saves", Kept::Whole(before + 1))
}

fn game(objects: &[&str]) -> Game<Closures> {
    let functions = Closures::default().with("saved", count_saves);
    Game::new(read(objects), functions)
}

fn times_used(game: &Game<Closures>) -> u32 {
    game.world.query::<SavePlaceState>()[0].1.times_used
}

fn visited(game: &Game<Closures>) -> CheckpointState {
    *game.world.query::<CheckpointState>()[0].1
}

fn saves_by_hand(game: &mut Game<Closures>, presses: u32) -> usize {
    let mut saves = 0;
    for _ in 0..presses {
        game.step(here(), Some("save_place-a"));
        saves += game.objects.wanted_saves().len();
        assert!(
            game.objects
                .wanted_saves()
                .iter()
                .all(|it| *it == Wanted::ByHand)
        );
    }
    saves
}

fn act_on(name: &'static str, action: &'static str) -> impl Fn(&mut Room) -> Result<(), String> {
    move |room| {
        let it = room.object(name)?;
        room.act(&it, action)
    }
}

#[test]
fn a_save_place_without_a_limit_saves_a_thousand_times() {
    let mut game = game(&[&save_place("")]);
    assert_eq!(saves_by_hand(&mut game, 1_000), 1_000);
    assert_eq!(times_used(&game), 1_000);
    assert_eq!(
        game.prompt(here()).unwrap().1,
        Prompt::offer("save the game")
    );
    game.step(here(), None);
    assert_eq!(game.objects.wanted_saves(), []);
    let mut room = Room::with(game.objects);
    room.world = game.world;
    let place = Thing::Object("save_place-a".to_string());
    assert_eq!(room.read(&place, "times_used"), Ok(Kept::Whole(1_000)));
    assert_eq!(room.get("saves"), Some(Kept::Whole(1_000)));
}

#[test]
fn a_save_place_for_two_times_saves_twice_also_after_a_load() {
    let place = save_place(r#", "times": 2"#);
    let mut plain = game(&[&place]);
    assert_eq!(saves_by_hand(&mut plain, 5), 2);
    assert_eq!(times_used(&plain), 2);

    let mut game = game(&[&place]);
    assert_eq!(saves_by_hand(&mut game, 1), 1);
    assert_eq!(game.heard(), ["saved.wav"]);
    game.load(game.save()).unwrap();
    assert_eq!(game.objects.wanted_saves(), []);
    assert_eq!(saves_by_hand(&mut game, 5), 1);
    assert_eq!(game.heard(), [""; 0]);
    game.load(game.save()).unwrap();
    assert_eq!(saves_by_hand(&mut game, 5), 0);
    let burned_out = Prompt::notice("it has burned out");
    assert_eq!(game.prompt(here()).unwrap().1, burned_out);
    assert_eq!(times_used(&game), 2);
}

#[test]
fn a_save_place_that_is_off_or_that_the_project_does_not_use_does_nothing() {
    let mut off = game(&[&save_place(r#", "enabled": false"#)]);
    assert_eq!(saves_by_hand(&mut off, 3), 0);
    for saving in [Saving::Menu, Saving::Automatic] {
        let level = read(&[&save_place(""), &checkpoint("")]);
        let functions = Closures::default().with("saved", count_saves);
        let mut game = Game::saving(level, saving, functions);
        assert_eq!(game.prompt(here()), None);
        assert_eq!(saves_by_hand(&mut game, 3), 0);
        assert_eq!(times_used(&game), 0);
        game.step(inside(), None);
        assert_eq!(game.objects.wanted_saves(), [Wanted::Checkpoint]);
    }
}

#[test]
fn a_checkpoint_saves_at_the_first_visit_or_at_every_one() {
    for (once, expected) in [(true, [1, 1]), (false, [2, 3])] {
        let mut game = game(&[&checkpoint(&format!(r#", "once": {once}"#))]);
        let mut saves = 0;
        let mut visit = |game: &mut Game<Closures>| {
            for feet in [here(), inside(), inside(), at(1_099, 0, 0), at(1_101, 0, 0)] {
                game.step(feet, None);
                saves += game.objects.wanted_saves().len();
            }
            saves
        };
        assert!(!visited(&game).reached);
        visit(&mut game);
        assert!(visited(&game).reached);
        assert_eq!(visit(&mut game), expected[0]);
        game.load(game.save()).unwrap();
        assert_eq!(visit(&mut game), expected[1]);
        let reached = game.happened();
        assert_eq!(reached.len(), expected[1] - expected[0]);
    }
}

#[test]
fn a_function_saves_through_a_checkpoint_wherever_the_player_is() {
    let level = level_with(STARTED, &[&checkpoint("")]);
    let functions = Closures::default().with("begin", |room, _, _| {
        act_on("checkpoint-a", "save_now")(room)?;
        act_on("checkpoint-a", "save_now")(room)
    });
    let mut game = Game::new(level, functions);
    game.step(here(), None);
    assert_eq!(game.objects.wanted_saves(), [Wanted::Checkpoint]);
    assert!(!visited(&game).reached);
    game.step(here(), None);
    assert_eq!(game.objects.wanted_saves(), []);
    assert_eq!(game.mistakes(), [""; 0]);
}

#[test]
fn nothing_is_saved_in_the_tick_in_which_the_game_ends() {
    let level = level_with(STARTED, &[&checkpoint(""), &save_place("")]);
    let functions = Closures::default()
        .with("saved", count_saves)
        .with("begin", |room, _, _| room.act(&Thing::Level, "lose"));
    let mut game = Game::new(level, functions);
    game.step(inside(), Some("save_place-a"));
    assert!(game.objects.has_ended());
    assert_eq!(game.objects.wanted_saves(), []);
}

fn hunted() -> Game<Closures> {
    let place = save_place("").replace("[80, 0, 170]", "[100, 0, 170]");
    let checkpoint = checkpoint("").replace("[1000, 0, 0]", "[200, 0, 0]");
    let objects = [
        &creature(-300, r#", "hunt_speed": 10"#),
        &checkpoint,
        &place,
    ];
    let objects = objects.map(String::as_str);
    let functions = Closures::default().with("saved", count_saves);
    let mut game = Game::new(read(&objects), functions).among(four_rooms());
    game.is_lit = true;
    game
}

#[test]
fn a_checkpoint_waits_until_nobody_hunts_and_the_player_may_save_meanwhile() {
    for with_a_load in [false, true] {
        let mut game = hunted();
        let seen = at(-100, 0, 0);
        game.stay(seen, 30);
        assert!(game.creature().is_hunting);
        game.stay(at(200, 0, 0), 1);
        assert!(game.creature().is_hunting);
        assert!(visited(&game).reached && visited(&game).waits);
        assert_eq!(game.objects.wanted_saves(), []);
        game.step(seen, Some("save_place-a"));
        assert_eq!(game.objects.wanted_saves(), [Wanted::ByHand]);
        if with_a_load {
            game.load(game.save()).unwrap();
        }
        game.is_lit = false;
        let mut saves = Vec::new();
        for _ in 0..1_200 {
            game.step(far_away(), None);
            let hunts = game.creature().is_hunting;
            let wanted = game.objects.wanted_saves();
            assert!(!hunts || wanted.is_empty());
            saves.extend_from_slice(wanted);
        }
        assert_eq!(saves, [Wanted::Checkpoint]);
        assert!(!visited(&game).waits);
    }
}

struct Scene {
    game: Game<Closures>,
    play: fn(&mut Game<Closures>),
}

fn hashes(game: &Game<Closures>) -> [u64; 2] {
    [game.hash(), game.physics.state_hash()]
}

fn is_the_same_after_a_load(
    make: impl Fn() -> Scene,
    most: u32,
    is_the_moment: impl Fn(&Game<Closures>) -> bool,
) -> Game<Closures> {
    let Scene { mut game, play } = make();
    let found = (0..most).any(|_| {
        play(&mut game);
        is_the_moment(&game)
    });
    assert!(found, "{:?}", game.world.query::<CreatureState>());
    let mut loaded = make().game;
    loaded.load(game.save()).unwrap();
    loaded.rng = game.rng.clone();
    loaded.tick = game.tick;
    let saved = hashes(&game);
    assert_eq!(hashes(&loaded), saved);
    let mut has_changed = false;
    for tick in 0..TICKS_COMPARED {
        play(&mut game);
        play(&mut loaded);
        assert_eq!(
            hashes(&game),
            hashes(&loaded),
            "{tick} ticks after the load"
        );
        assert_eq!(game.objects.sounds(), loaded.objects.sounds());
        has_changed |= hashes(&game) != saved;
    }
    assert!(has_changed);
    loaded
}

fn calls(game: &mut Game<Closures>, to: Location) {
    if game.tick.is_multiple_of(60) {
        game.noises.push(Noise::new(to, Fx::ONE));
    }
    game.step(far_away(), None);
}

#[test]
fn a_call_waiting_a_door_half_open_and_a_note_read_go_on_the_same_after_a_load() {
    let note = r#"{"id": "note-a", "kind": "note", "at": [80, 60, 170], "set": {"model": "page.glb", "text": ["Run."]}}"#;
    let door = door("").replace("[0, 0, 0]", "[0, -400, 0]");
    for reading in WhileReading::ALL {
        for with_the_note_open in [false, true] {
            let make = || {
                let level = level_with(STARTED, &[note, &door, &save_place("")]);
                let functions = Closures::default()
                    .with("saved", count_saves)
                    .with("begin", |room, _, _| {
                        room.after(Hundredths::whole(5), "later")
                    })
                    .with("later", act_door("shut"));
                Scene {
                    game: Game::reading(level, reading, functions),
                    play: |game| {
                        let used = match game.tick {
                            10 | 12 | 40 | 60 => Some("note-a"),
                            20 => Some("door-a"),
                            35 => Some("save_place-a"),
                            _ => None,
                        };
                        game.step(here(), used);
                    },
                }
            };
            let loaded = is_the_same_after_a_load(make, 100, |game| {
                let door = game.world.query::<DoorState>()[0].1;
                let is_half_open = door.opening && (1..40).contains(&door.swing);
                let note = game.world.query::<NoteState>()[0].1;
                let is_saved = game.objects.wanted_saves() == [Wanted::ByHand];
                let is_the_moment = if with_the_note_open {
                    game.objects.is_reading() && game.tick > 20
                } else {
                    is_saved
                };
                is_the_moment && is_half_open && note.read && game.objects.waiting().len() == 1
            });
            assert!(!loaded.world.query::<DoorState>()[0].1.opening);
            assert_eq!(loaded.objects.waiting().len(), 0);
            let room = Room::with(loaded.objects);
            assert_eq!(room.get("saves"), Some(Kept::Whole(1)));
        }
    }
}

fn act_door(
    action: &'static str,
) -> impl FnMut(&mut Room, &Thing, Option<&Thing>) -> Result<(), String> {
    move |room, _, _| act_on("door-a", action)(room)
}

#[test]
fn a_creature_on_its_way_goes_on_the_same_after_a_load() {
    for ticks in [40, 95, 150, 230] {
        let make = || {
            let level = read(&[&door(""), &creature(-300, "")]);
            Scene {
                game: Game::new(level, Closures::default()).among(four_rooms()),
                play: |game| calls(game, at(600, 200, 0)),
            }
        };
        let loaded = is_the_same_after_a_load(make, 1_000, |game| {
            let creature = game.world.query::<CreatureState>()[0].1;
            game.tick >= ticks && creature.stalker.mode != Mode::Patrol
        });
        assert!(loaded.creature().at.x > Fx::from_int(400));
    }
}

fn hold_the_door(game: &mut Game<Closures>) -> Entity {
    let half = Fx::from_int(20);
    let shape = Shape::Box {
        half: Location::new(half, half, half),
    };
    let setup = BodySetup::loose(vec![Placed::from(shape)], Fx::from_int(10));
    let entity = game.world.spawn();
    let place = Placement::at(at(-60, 0, 20));
    game.physics.spawn_body(entity, setup, place).unwrap();
    entity
}

#[test]
fn a_creature_that_gave_up_on_a_door_leaves_it_alone_after_a_load_too() {
    let make = || {
        let level = read(&[&door(""), &creature(-300, "")]);
        let mut game = Game::new(level, Closures::default()).among(four_rooms());
        hold_the_door(&mut game);
        Scene {
            game,
            play: |game| calls(game, at(200, 0, 0)),
        }
    };
    for ticks_left in [598, 300, 1] {
        let loaded = is_the_same_after_a_load(make, 3_000, |game| {
            let creature = game.world.query::<CreatureState>()[0].1;
            let gave_up = creature.gave_up_on.as_ref();
            gave_up.is_some_and(|it| it.doors.contains("door-a") && it.ticks_left <= ticks_left)
        });
        assert!(loaded.creature().at.x < Fx::ZERO);
    }
}

#[test]
fn a_door_locked_in_the_last_tick_stays_shut_for_a_creature_after_a_load() {
    for (key, first, last) in [(false, "lock", "unlock"), (true, "unlock", "lock")] {
        let make = || {
            let level = level_with(
                STARTED,
                &[
                    &door(&format!(r#", "locked": {key}"#)),
                    &creature(-300, r#", "prowl_speed": 30, "search_speed": 30"#),
                ],
            );
            let functions = Closures::default()
                .with("begin", |room, _, _| {
                    room.after(Hundredths::whole(1), "first")?;
                    room.after(Hundredths::whole(4), "last")
                })
                .with("first", act_door(first))
                .with("last", act_door(last));
            Scene {
                game: Game::new(level, functions).among(four_rooms()),
                play: |game| calls(game, at(600, 0, 0)),
            }
        };
        for ticks in [60, 61, 62, 240, 241, 242] {
            let loaded = is_the_same_after_a_load(make, 300, |game| game.tick == ticks);
            assert_eq!(
                loaded.world.query::<DoorState>()[0].1.locked,
                last == "lock"
            );
        }
    }
}

#[test]
fn saving_and_loading_on_every_tick_changes_nothing() {
    let level = || {
        read(&[
            &save_place(r#", "times": 40"#),
            &checkpoint(r#", "once": false"#).replace("[1000, 0, 0]", "[200, 0, 0]"),
            &door(""),
            &creature(-300, r#", "hunt_speed": 40"#),
        ])
    };
    let play = |with_loads: bool| {
        let functions = Closures::default().with("saved", count_saves);
        let mut game = Game::new(level(), functions).among(four_rooms());
        let mut steps = Rng::from_seed(11);
        let mut hashes = Vec::new();
        let mut saves = [0, 0];
        for _ in 0..900 {
            game.is_lit = steps.chance(1, 2);
            let feet = [at(200, 0, 0), at(200, 150, 0), at(-150, 90, 0), far_away()];
            let feet = feet[steps.below(4) as usize];
            let used = [None, None, Some("save_place-a"), Some("door-a")];
            let used = used[steps.below(4) as usize];
            game.step(feet, used);
            for wanted in game.objects.wanted_saves() {
                saves[usize::from(*wanted == Wanted::Checkpoint)] += 1;
            }
            hashes.push(self::hashes(&game));
            if with_loads {
                game.load(game.save()).unwrap();
            }
            if game.objects.has_ended() {
                break;
            }
        }
        (saves, hashes)
    };
    let plain = play(false);
    assert!(plain.0.iter().all(|saves| *saves > 0), "{:?}", plain.0);
    assert_eq!(play(true), plain);
}

#[test]
fn a_save_from_a_level_without_the_checkpoint_is_refused_with_its_name() {
    let before = game(&[&save_place("")]);
    let mut now = game(&[&save_place(""), &checkpoint("")]);
    let said = now.load(before.save()).unwrap_err().to_string();
    assert!(said.contains("checkpoint"), "{said}");
}

#[test]
fn a_function_that_saves_and_shows_a_note_saves_with_the_note_open() {
    const NOTE: &str = r#"{"id": "note-a", "kind": "note", "at": [80, 0, 150], "set": {"model": "page.glb", "text": ["Run."]}}"#;
    for actions in [[0, 1], [1, 0]] {
        let functions = || {
            Closures::default().with(
                "begin",
                move |room: &mut Room, _: &Thing, _: Option<&Thing>| {
                    for action in actions {
                        let (name, action) =
                            [("checkpoint-a", "save_now"), ("note-a", "show")][action];
                        act_on(name, action)(room)?;
                    }
                    Ok(())
                },
            )
        };
        let level = || level_with(STARTED, &[&checkpoint(""), NOTE]);
        let mut game = Game::reading(level(), WhileReading::Stops, functions());
        game.step(here(), None);
        assert!(game.objects.stands_still());
        assert_eq!(game.objects.wanted_saves(), [Wanted::Checkpoint]);
        let save = game.save();
        game.step(here(), None);
        assert_eq!(game.objects.wanted_saves(), []);
        let mut loaded = Game::reading(level(), WhileReading::Stops, functions());
        loaded.load(save).unwrap();
        assert_eq!(loaded.objects.page().unwrap().text, ["Run."]);
        loaded.step(here(), Some("note-a"));
        assert!(!loaded.objects.is_reading());
        loaded.step(here(), None);
        assert_eq!(loaded.objects.wanted_saves(), []);
    }
}

#[test]
fn a_use_that_was_given_back_can_be_made_again() {
    let mut game = game(&[&checkpoint(""), &save_place(r#", "times": 1"#)]);
    assert_eq!(saves_by_hand(&mut game, 1), 1);
    let [place] = *game.objects.used_places() else {
        panic!("one place was used");
    };
    assert_eq!(saves_by_hand(&mut game, 2), 0);
    assert!(game.objects.used_places().is_empty());
    game.objects.give_back_a_use(&mut game.world, place);
    assert_eq!(times_used(&game), 0);
    for nothing_happens in [place, place - 1, place + 1] {
        game.objects
            .give_back_a_use(&mut game.world, nothing_happens);
    }
    assert_eq!(times_used(&game), 0);
    assert_eq!(saves_by_hand(&mut game, 2), 1);
}
