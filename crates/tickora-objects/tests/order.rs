mod support;

use std::collections::BTreeSet;

use support::{Closures, Game, at, level_with, read};
use tickora_core::ecs::World;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_objects::{
    Ending, Functions, Hands, Kept, MOST_WORKING_OBJECTS, Objects, Room, Setup, Thing,
};
use tickora_project::{Hundredths, Items, Kinds, Saving, WhileReading};

const TICKS: u32 = 10_000;
const SAME_SWITCHES: u64 = 11_348_698_555_887_632_559;
const SAME_WALK: u64 = 7_490_012_501_108_636_523;

const FIRST: &str = r#"{"id": "trigger-a", "kind": "trigger", "at": [0, 0, 0],
    "on": [{"when": "entered", "run": "swap"}]}"#;
const SECOND: &str = r#"{"id": "trigger-b", "kind": "trigger", "at": [0, 0, 0], "set": {"enabled": false},
    "on": [{"when": "entered", "run": "swap"}]}"#;
const HALL: [&str; 5] = [
    r#"{"id": "trigger-hall", "kind": "trigger", "at": [0, 0, 0], "turn": [0, 30, 0], "set": {"who": "anyone"},
        "on": [{"when": "entered", "run": "count"}, {"when": "left", "run": "wait"}, {"when": "entered", "run": "first", "once": true}]}"#,
    r#"{"id": "trigger-look", "kind": "trigger", "at": [300, 0, 170], "set": {"look_distance": 250, "look_time": 0.05},
        "on": [{"when": "looked_at", "run": "toggle"}]}"#,
    r#"{"id": "exit-far", "kind": "exit", "at": [200, 200, 0], "set": {"leave_by": "walking_in", "locked": true, "ending": "Out."},
        "on": [{"when": "tried_locked", "run": "roll"}]}"#,
    r#"{"id": "spot_light-a", "kind": "spot_light", "name": "Lamp", "at": [0, 0, 0],
        "on": [{"when": "put_out", "run": "count"}]}"#,
    r#"{"id": "door-a", "kind": "door", "name": "Gate", "at": [0, 0, 0], "set": {"model": "a.glb"}}"#,
];

fn inside() -> Location {
    at(0, 0, 0)
}

fn outside() -> Location {
    at(900, 0, 0)
}

fn swap() -> Closures {
    Closures::default().with("swap", |room, me, _| {
        let other = if *me == room.object("trigger-a")? {
            "trigger-b"
        } else {
            "trigger-a"
        };
        let other = room.object(other)?;
        room.act(&other, "switch_on")?;
        room.act(me, "switch_off")
    })
}

fn hall() -> Closures {
    let number = |room: &Room, name: &str| match room.get(name) {
        Some(Kept::Whole(number)) => number,
        _ => 0,
    };
    Closures::default()
        .with("count", move |room, _, _| {
            let next = number(room, "count") + 1;
            room.set("count", Kept::Whole(next))
        })
        .with("first", |room, _, who| {
            let who = who.cloned().ok_or("nobody came in")?;
            room.set("who", Kept::Thing(who))?;
            room.after(Hundredths::whole(2), "roll")
        })
        .with("wait", |room, _, _| {
            room.after(Hundredths::new(25).unwrap(), "toggle")
        })
        .with("toggle", |room, _, _| {
            let lamp = room.object("Lamp")?;
            room.act(&lamp, "toggle")
        })
        .with("roll", |room, _, _| {
            let rolled = i64::from(room.dice(6));
            room.set("rolled", Kept::Whole(rolled))?;
            room.after(Hundredths::ZERO, "toggle")
        })
}

fn walk<F: FnMut(&mut Game<Closures>)>(objects: &[&str], ticks: u32, mut each: F) -> u64 {
    let mut game = Game::new(read(objects), hall());
    let mut steps = Rng::from_seed(11);
    let mut hashes = StateHasher::new();
    let mut place = [0, 0];
    game.creatures = vec![("creature-x".to_string(), at(-900, 0, 0))];
    for _ in 0..ticks {
        for part in &mut place {
            *part = (*part + steps.below(61) as i32 - 30).clamp(-250, 250);
        }
        game.creatures[0].1 = at(-place[1], place[0], 0);
        game.is_dark = steps.chance(1, 40);
        game.step(at(place[0], place[1], 0), None);
        hashes.write_u64(game.hash());
        each(&mut game);
    }
    assert_eq!(game.mistakes(), [""; 0]);
    hashes.finish()
}

#[test]
fn two_triggers_that_switch_each_other_take_turns_for_ten_thousand_ticks() {
    let mut game = Game::new(read(&[FIRST, SECOND]), swap());
    let mut hashes = StateHasher::new();
    for tick in 0..TICKS {
        let (turn, step) = (tick as usize / 4, tick % 4);
        game.step(if step == 0 { inside() } else { outside() }, None);
        let wanted = match step {
            0 => Some(("entered", turn % 2)),
            1 if turn > 0 => Some(("left", (turn + 1) % 2)),
            _ => None,
        };
        let wanted: Vec<_> = wanted
            .map(|(event, id)| {
                (
                    event.to_string(),
                    ["trigger-a", "trigger-b"][id].to_string(),
                )
            })
            .into_iter()
            .collect();
        let events = game.objects.events().iter();
        let happened: Vec<_> = events
            .filter(|it| it.event != "started")
            .map(|it| match &it.object {
                Thing::Object(id) => (it.event.clone(), id.clone()),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(happened, wanted, "tick {tick}");
        hashes.write_u64(game.hash());
    }
    assert_eq!(game.mistakes(), [""; 0]);
    assert_eq!(hashes.finish(), SAME_SWITCHES);
}

#[test]
fn a_walk_gives_one_hash_in_every_order_of_the_file() {
    let straight = walk(&HALL, TICKS, |_| {});
    let mut turned = HALL;
    turned.reverse();
    assert_eq!(walk(&turned, TICKS, |_| {}), straight);
    turned.swap(0, 3);
    assert_eq!(walk(&turned, TICKS, |_| {}), straight);
    assert_eq!(straight, SAME_WALK);
}

#[test]
fn saving_and_loading_on_every_tick_changes_nothing() {
    let ticks = 2_000;
    let mut waited = 0;
    let loaded = walk(&HALL, ticks, |game| {
        waited += game.objects.waiting().len();
        let before = game.hash();
        game.load(game.save()).unwrap();
        assert_eq!(game.hash(), before);
    });
    assert!(waited > 0);
    assert_eq!(loaded, walk(&HALL, ticks, |_| {}));
}

#[test]
fn a_save_with_other_objects_is_refused_and_names_one() {
    let saved = |objects: &[&str]| Game::new(read(objects), hall()).save();
    let refused = |objects: &[&str], parts| {
        let mut game = Game::new(read(objects), hall());
        game.load(parts).unwrap_err().to_string()
    };
    let gone = refused(&HALL[1..], saved(&HALL));
    assert!(
        gone.contains("trigger-hall is not in this level any more"),
        "{gone}"
    );
    let new = refused(&HALL, saved(&HALL[1..]));
    assert!(new.contains("trigger-hall is new in this level"), "{new}");
    let mesh = r#"{"id": "mesh-a", "kind": "mesh", "at": [0, 0, 0], "set": {"mesh": "a.glb"}}"#;
    let mut with_mesh = HALL.to_vec();
    with_mesh.push(mesh);
    let mut game = Game::new(read(&with_mesh), hall());
    assert_eq!(game.load(saved(&HALL)), Ok(()));
    let door = HALL[3].replace("spot_light\"", "point_light\"");
    let mut other = HALL;
    other[3] = &door;
    let changed = refused(&other, saved(&HALL));
    assert!(
        changed.contains("spot_light-a was a spot_light and is a point_light now"),
        "{changed}"
    );
}

#[test]
fn the_level_starts_once_and_never_after_a_load() {
    let level = || level_with(r#", "on": [{"when": "started", "run": "count"}]"#, &[]);
    let mut game = Game::new(level(), hall());
    game.stay(outside(), 3);
    assert_eq!(game.ran(), [(0, "count".to_string())]);
    let parts = game.save();
    let mut other = Game::new(level(), hall());
    other.load(parts).unwrap();
    other.stay(outside(), 3);
    assert_eq!(other.ran(), []);
}

#[test]
fn a_trigger_tells_who_comes_first_and_who_leaves_last() {
    let trigger = r#"{"id": "trigger-a", "kind": "trigger", "at": [0, 0, 0], "set": {"who": "anyone", "message": "Cold here."}}"#;
    let mut game = Game::new(read(&[trigger]), hall());
    let creature = Thing::Object("creature-x".to_string());
    let mut events = Vec::new();
    for (player, other) in [
        (outside(), outside()),
        (outside(), inside()),
        (inside(), inside()),
        (inside(), outside()),
        (outside(), outside()),
    ] {
        game.creatures = vec![("creature-x".to_string(), other)];
        game.step(player, None);
        assert_eq!(
            game.objects.said().is_some(),
            player == inside() && other == inside()
        );
        let told = game.objects.events().iter();
        events.extend(told.map(|it| (game.tick, it.event.clone(), it.who.clone())));
    }
    events.retain(|(_, event, _)| event != "started");
    assert_eq!(
        events,
        [
            (2, "entered".to_string(), Some(creature)),
            (5, "left".to_string(), Some(Thing::Player)),
        ]
    );
}

#[test]
fn a_look_is_told_once_after_its_time_and_not_through_a_wall() {
    let mut game = Game::new(read(&HALL[1..2]), hall());
    let looks = |game: &Game<Closures>| game.happened().len();
    game.is_dark = true;
    game.stay(inside(), 10);
    assert_eq!(looks(&game), 0);
    game.is_dark = false;
    game.stay(inside(), 2);
    assert_eq!(looks(&game), 0);
    game.stay(inside(), 50);
    assert_eq!(looks(&game), 1);
    game.gaze = at(-1, 0, 0);
    game.stay(inside(), 1);
    game.gaze = at(1, 0, 0);
    game.stay(inside(), 3);
    assert_eq!(looks(&game), 2);
    game.gaze = at(-1, 0, 0);
    game.stay(inside(), 1);
    game.gaze = at(1, 0, 0);
    game.stay(at(-100, 0, 0), 50);
    assert_eq!(looks(&game), 2, "too far away");
}

#[test]
fn an_exit_is_tried_locked_then_wins_and_the_first_ending_stands() {
    let exit = |set: &str| {
        format!(
            r#"{{"id": "exit-a", "kind": "exit", "at": [0, 0, 0], "set": {{"locked": true, "ending": "Air.", "sound": "a.wav"{set}}},
            "on": [{{"when": "tried_locked", "run": "open_up"}}]}}"#
        )
    };
    let functions = || {
        Closures::default()
            .with("open_up", |room, me, _| {
                room.act(me, "unlock")?;
                room.after(Hundredths::whole(1), "lose")
            })
            .with("lose", |room, _, _| room.act(&Thing::Level, "lose"))
    };
    let won = Some(Ending {
        won: true,
        text: "Air.".to_string(),
    });
    let by_hand = exit("");
    let mut game = Game::new(read(&[&by_hand]), functions());
    game.stay(inside(), 5);
    assert_eq!(game.happened(), []);
    game.step(inside(), Some("exit-a"));
    assert_eq!(game.objects.said(), Some("It will not open."));
    assert_eq!(game.objects.ending(), None);
    game.step(inside(), None);
    game.step(inside(), Some("exit-a"));
    assert_eq!(game.objects.ending(), won.as_ref());
    assert_eq!(game.heard(), ["a.wav"]);
    game.stay(inside(), 100);
    assert_eq!(game.objects.ending(), won.as_ref());

    let on_foot = exit(r#", "leave_by": "walking_in""#);
    let mut game = Game::new(read(&[&on_foot]), functions());
    game.stay(outside(), 3);
    game.step(inside(), Some("exit-a"));
    assert_eq!(game.objects.said(), Some("It will not open."));
    game.stay(inside(), 1);
    assert_eq!(game.objects.ending(), won.as_ref());
    let events: Vec<(u64, String)> = game.happened().into_iter().map(|it| (it.0, it.2)).collect();
    let tried = [(3, "tried_locked".to_string()), (4, "used".to_string())];
    assert_eq!(events, tried);
}

#[test]
fn an_object_that_is_off_does_nothing_until_it_is_switched_on() {
    let trigger = r#"{"id": "trigger-a", "kind": "trigger", "at": [0, 0, 0], "set": {"enabled": false, "prompt": "pull"}}"#;
    let mut game = Game::new(
        level_with(
            r#", "on": [{"when": "started", "run": "later"}]"#,
            &[trigger],
        ),
        Closures::default()
            .with("later", |room, _, _| room.after(Hundredths::whole(1), "on"))
            .with("on", |room, _, _| {
                let trigger = room.object("trigger-a")?;
                room.act(&trigger, "switch_on")
            }),
    );
    game.step(inside(), Some("trigger-a"));
    game.stay(inside(), 59);
    assert_eq!(game.happened(), []);
    game.step(inside(), Some("trigger-a"));
    let entered = |tick| (tick, "trigger-a".to_string(), "entered".to_string());
    assert_eq!(game.happened(), [entered(60)]);
    game.step(inside(), Some("trigger-a"));
    let used = (61, "trigger-a".to_string(), "used".to_string());
    assert_eq!(game.happened(), [entered(60), used]);
}

#[test]
fn a_level_with_too_many_working_objects_does_not_play() {
    let open = |count: usize| {
        let objects: Vec<String> = (0..count)
            .map(|at| format!(r#"{{"id": "trigger-{at}", "kind": "trigger", "at": [0, 0, 0]}}"#))
            .collect();
        let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
        let setup = Setup {
            level: &read(&objects),
            kinds: &Kinds::engine(),
            reading: WhileReading::default(),
            saving: Saving::default(),
            sound_ticks: &support::sound_ticks,
            animation_ticks: &support::animation_ticks,
            tree_text: &support::tree_text,
            machines: &Default::default(),
            nowhere: &BTreeSet::new(),
            file: "",
            items: &Items::default(),
        };
        Objects::open(&setup, &mut World::new()).map(drop)
    };
    assert_eq!(open(MOST_WORKING_OBJECTS), Ok(()));
    let said = open(MOST_WORKING_OBJECTS + 1).unwrap_err();
    assert!(said.contains("holds 1001 working objects"), "{said}");
}

struct NoRoom;

impl Functions for NoRoom {
    fn has_room_in_tick(&self) -> bool {
        false
    }

    fn knows(&self, _: &str, _: bool) -> bool {
        true
    }

    fn run(&mut self, _: &str, _: &mut Room, _: &Thing, _: Option<&Thing>) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn events_pile_up_to_a_limit_and_the_trace_says_what_is_dropped() {
    let lines: Vec<String> = (0..32)
        .map(|at| {
            format!(r#"{{"when": "entered", "run": "f{at}"}}, {{"when": "left", "run": "g{at}"}}"#)
        })
        .collect();
    let lines = lines.join(",");
    let objects: Vec<String> = (10..70)
        .map(|at| {
            format!(
                r#"{{"id": "trigger-{at}", "kind": "trigger", "at": [0, 0, 0], "on": [{lines}]}}"#
            )
        })
        .collect();
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    let mut game = Game::new(read(&objects), NoRoom);
    let mut most = 0;
    for tick in 0..20 {
        game.step(if tick % 2 == 0 { inside() } else { outside() }, None);
        most = most.max(game.objects.put_off().len());
    }
    assert_eq!(most, 4_096);
    let first = game.objects.put_off().next().unwrap();
    assert_eq!(first.function, "f0");
    let mistakes = game.mistakes();
    assert_eq!(
        mistakes.last().unwrap(),
        "is dropped and will not run, 1920 in all: 4096 functions of events wait already"
    );
}
