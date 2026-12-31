mod support;

use std::collections::BTreeSet;

use support::{Closures, Game, at, four_rooms, level_with, read};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::{Location, Noise};
use tickora_core::rng::Rng;
use tickora_objects::{CreatureState, DoorState, Drawn, Hands, HunterState, Kept, Thing};
use tickora_physics::{BodySetup, Channel, Placed, Placement, QueryParams, Shape};
use tickora_play::Act;

const SAME_EIGHT: u64 = 5_381_333_692_126_777_954;
const SAME_HUNT: u64 = 18_035_223_299_200_097_254;
const NOBODY: [i32; 3] = [20_000, 0, 0];

fn door(id: &str, x: i32, set: &str) -> String {
    format!(
        r#"{{"id": "{id}", "kind": "door", "at": [{x}, 0, 0], "set": {{"model": "door.glb"{set}}}}}"#
    )
}

fn creature(id: &str, [x, y]: [i32; 2], set: &str) -> String {
    format!(
        r#"{{"id": "{id}", "kind": "creature", "name": "{id}", "at": [{x}, {y}, 0], "set": {{"ending": "It has you."{set}}}}}"#
    )
}

fn open(objects: &[String]) -> Game<Closures> {
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    Game::new(read(&objects), Closures::default()).among(four_rooms())
}

fn touches_a_leaf(game: &Game<Closures>, feet: Location, radius: i32) -> bool {
    let shape = Shape::Capsule {
        radius: Fx::from_int(radius),
        half_height: Fx::from_int(70),
    };
    let middle = Location::new(feet.x, feet.y, feet.z + Fx::from_int(110));
    let params = QueryParams::on(Channel::Characters);
    let struck = game.physics.overlap(&shape, Placement::at(middle), &params);
    !struck.unwrap().is_empty()
}

fn live(game: &mut Game<Closures>, player: Location, ticks: u32, loudness: i32) {
    for tick in 0..ticks {
        if tick % 60 == 0 && loudness > 0 {
            let loudness = Fx::from_ratio(loudness.into(), 100);
            game.noises.push(Noise::new(player, loudness));
        }
        game.step(player, None);
        for creature in game.objects.creatures(&game.world) {
            assert!(
                !touches_a_leaf(game, creature.at, 30),
                "tick {}: {creature:?}",
                game.tick
            );
        }
        if game.objects.has_ended() {
            return;
        }
    }
}

fn events(game: &Game<Closures>, of: &str) -> Vec<String> {
    let happened = game.happened().into_iter();
    let of_it = happened.filter(|(_, object, _)| object == of);
    of_it.map(|(_, _, event)| event).collect()
}

fn far(x: i32) -> Location {
    at(x, 0, 0)
}

#[test]
fn it_stops_at_a_locked_door_and_at_one_that_stops_it() {
    for set in [
        r#", "locked": true"#,
        r#", "creature": "stops""#,
        r#", "enabled": false"#,
    ] {
        for (start, player, side) in [(-200, 200, -1), (200, -200, 1)] {
            let level = [
                door("door-a", 0, set),
                creature("creature-a", [start, 0], ""),
            ];
            let mut game = open(&level);
            let mut walked = Fx::ZERO;
            for _ in 0..60 {
                let before = game.creature().at;
                live(&mut game, far(player), 60, 100);
                let now = game.creature().at;
                assert!(now.x * Fx::from_int(side) > Fx::from_int(33), "{now:?}");
                walked += (now.x - before.x).abs() + (now.y - before.y).abs();
            }
            assert!(walked > Fx::from_int(500), "{walked:?}");
            assert_eq!(events(&game, "door-a"), [""; 0]);
            assert!(!game.objects.has_ended());
        }
    }
}

#[test]
fn it_reaches_over_a_low_locked_door_but_not_far_beyond_it_or_over_a_high_one() {
    let low = r#", "locked": true, "height": 110"#;
    let high = r#", "locked": true"#;
    for (set, player, is_caught) in [(low, 45, true), (low, 200, false), (high, 45, false)] {
        for start in [-200, -220] {
            let level = [
                door("door-a", 0, set),
                creature("creature-a", [start, 0], ""),
            ];
            let mut game = open(&level);
            game.is_lit = true;
            live(&mut game, far(player), 1_200, 100);
            let it = game.creature();
            assert!(it.at.x < Fx::ZERO, "{set} {start}: {it:?}");
            assert_eq!(
                game.objects.has_ended(),
                is_caught,
                "{set} {start} {player}: {it:?}"
            );
            let door = &game.world.query::<DoorState>()[0].1;
            assert!(door.locked && !door.broken && !door.is_open());
        }
    }
}

#[test]
fn it_opens_an_unlocked_door_from_both_sides_and_catches_who_is_behind() {
    for set in [
        "",
        r#", "creature": "breaks""#,
        r#", "opens_by": "events""#,
        r#", "opens_to": 170"#,
        r#", "leaves": "both", "opens_to": 90"#,
    ] {
        for (start, player) in [(-300, 200), (300, -200), (-60, 200), (60, -200)] {
            let level = [
                door("door-a", 0, set),
                creature(
                    "creature-a",
                    [start, 20],
                    r#", "caught_sound": "caught.wav""#,
                ),
            ];
            let mut game = open(&level);
            game.is_lit = true;
            live(&mut game, far(player), 2_400, 100);
            assert_eq!(events(&game, "door-a"), ["opened"], "{set} {start}");
            let door = &game.world.query::<DoorState>()[0].1;
            let it = game.creature();
            let ending = game.objects.ending();
            let ending = ending.unwrap_or_else(|| panic!("{set} {start} {door:?} {it:?}"));
            assert!(!ending.won && ending.text == "It has you.");
            assert_eq!(game.heard().last(), Some(&"caught.wav"));
            assert_eq!(events(&game, "creature-a"), ["noticed", "caught"]);
        }
    }
}

#[test]
fn it_breaks_a_locked_door_that_is_set_to_break_with_a_blow_a_second() {
    let set =
        r#", "locked": true, "creature": "breaks", "holds_for": 3, "break_sound": "crash.wav""#;
    for (start, player) in [(-300, 200), (300, -200)] {
        let level = [
            door("door-a", 0, set),
            creature("creature-a", [start, 0], ""),
        ];
        let mut game = open(&level);
        game.is_lit = true;
        let mut blows = Vec::new();
        while !game.objects.has_ended() && game.tick < 3_000 {
            live(&mut game, far(player), 1, 100);
            let of_the_door = game.objects.noises().iter();
            let mut of_the_door = of_the_door.filter(|it| it.location == at(0, 0, 0));
            if of_the_door.any(|it| it.loudness == Fx::ONE) {
                blows.push(game.tick);
            }
            if game.heard().contains(&"crash.wav") {
                let broken = game.objects.events().iter().find(|it| it.event == "broken");
                let who = broken.unwrap().who.clone();
                assert_eq!(who, Some(Thing::Object("creature-a".to_string())));
            }
        }
        let first = blows[0];
        assert_eq!(blows, [first, first + 60, first + 120, first + 179]);
        assert_eq!(events(&game, "door-a"), ["broken"]);
        assert!(game.world.query::<DoorState>()[0].1.broken);
        assert!(!game.objects.ending().unwrap().won);
    }
}

#[test]
fn one_that_stops_lets_it_pass_while_the_player_holds_it_open() {
    let level = [
        door("door-a", 0, r#", "creature": "stops""#),
        creature("creature-a", [-300, 0], ""),
    ];
    let mut game = open(&level);
    live(&mut game, far(300), 300, 100);
    assert!(game.creature().at.x < Fx::ZERO);
    game.step(far(300), Some("door-a"));
    live(&mut game, far(300), 1_200, 100);
    assert!(!game.objects.ending().unwrap().won);
}

#[test]
fn it_gives_up_on_a_door_that_something_holds() {
    let level = [
        door("door-a", 0, ""),
        creature("creature-a", [-300, 0], r#", "gives_up_after": 1"#),
    ];
    let mut game = open(&level);
    let half = Fx::from_int(20);
    let shape = Shape::Box {
        half: Location::new(half, half, half),
    };
    let setup = BodySetup::loose(vec![Placed::from(shape)], Fx::from_int(10));
    let entity = game.world.spawn();
    let place = Placement::at(at(-60, 0, 20));
    game.physics.spawn_body(entity, setup, place).unwrap();
    live(&mut game, far(200), 60, 100);
    let held_up = game.creature().at;
    let door = game.world.query::<DoorState>()[0].1.clone();
    assert!(door.waits, "{door:?} {:?}", game.creature());
    let went_away = (0..10).any(|_| {
        live(&mut game, far(1_500), 60, 0);
        game.load(game.save()).unwrap();
        let away = held_up.x - game.creature().at.x;
        away > Fx::from_int(50)
    });
    assert!(went_away);
    assert!(game.creature().at.x < Fx::ZERO);
}

#[test]
fn it_walks_to_a_sound_object_and_prowls_on_when_that_stops() {
    let song = r#"{"id": "sound-a", "kind": "sound", "name": "Song", "at": [600, 200, 60],
        "set": {"sound": "600_ticks.wav", "loudness": 100, "starts_playing": true}}"#;
    let level = [
        door("door-a", 0, ""),
        door("door-b", 400, ""),
        creature("creature-a", [-200, 0], ""),
        song.to_string(),
    ];
    let mut game = open(&level);
    let nobody = at(1_500, 350, 0);
    live(&mut game, nobody, 599, 0);
    let there = game.creature().at;
    let away = (there.x - Fx::from_int(600)).abs() + (there.y - Fx::from_int(200)).abs();
    assert!(away < Fx::from_int(60), "{there:?}");
    assert_eq!(events(&game, "creature-a"), [""; 0]);
    live(&mut game, nobody, 1_000, 0);
    assert_ne!(game.creature().at, there);
}

#[test]
fn a_door_opened_by_a_creature_calls_no_other_and_one_opened_by_the_player_does() {
    for by_the_player in [false, true] {
        let level = [
            door("door-a", 0, r#", "loudness": 100"#),
            creature("creature-a", [-200, 0], ""),
            creature("creature-b", [600, 300], r#", "prowl_speed": 0"#),
        ];
        let mut game = open(&level);
        let other = |game: &Game<Closures>| {
            let mut creatures = game.objects.creatures(&game.world);
            let at = creatures.nth(1).unwrap().at;
            [at.x, at.y]
        };
        let start = other(&game);
        for tick in 0..600 {
            if !by_the_player && tick < 300 {
                let faint = Noise::new(at(150, 0, 0), Fx::from_ratio(1, 4));
                game.noises.push(faint);
            }
            let used = (by_the_player && tick == 5).then_some("door-a");
            game.step(at(1_500, 350, 0), used);
        }
        assert_eq!(events(&game, "door-a"), ["opened"]);
        assert_eq!(other(&game) != start, by_the_player);
    }
}

#[test]
fn a_function_wakes_it_and_sends_it_to_sleep_and_one_that_is_off_is_not_there() {
    let started = r#", "on": [{"when": "started", "run": "begin"}]"#;
    let act = |action: &'static str| {
        move |room: &mut tickora_objects::Room, _: &Thing, _: Option<&Thing>| {
            let it = room.object("creature-a")?;
            room.act(&it, action)?;
            let hunts = room.read(&it, "is_hunting")?;
            let awake = room.read(&it, "is_awake")?;
            room.set(action, Kept::Text(format!("{awake:?} {hunts:?}")))
        }
    };
    let functions = Closures::default()
        .with("begin", |room, _, _| {
            for (seconds, function) in [(1, "wake"), (2, "sleep"), (3, "off")] {
                room.after(tickora_project::Hundredths::whole(seconds), function)?;
            }
            Ok(())
        })
        .with("wake", act("wake"))
        .with("sleep", act("sleep"))
        .with("off", act("switch_off"));
    let it = creature(
        "creature-a",
        [-300, 0],
        r#", "asleep": true, "hunt_speed": 10"#,
    );
    let mut game = Game::new(level_with(started, &[&it]), functions).among(four_rooms());
    game.is_lit = true;
    let start = game.creature().at;
    live(&mut game, far(-100), 60, 100);
    assert_eq!(game.creature().at, start);
    assert!(!game.creature().is_awake);
    live(&mut game, far(-100), 60, 100);
    assert!(game.creature().is_awake && game.creature().is_hunting);
    live(&mut game, far(-100), 30, 100);
    let asleep = game.creature().at;
    assert!(!game.creature().is_awake && !game.creature().is_hunting);
    live(&mut game, far(-100), 40, 100);
    assert_eq!(game.objects.creatures(&game.world).count(), 0);
    assert_eq!(game.world.query::<CreatureState>()[0].1.at, asleep);
    assert_eq!(events(&game, "creature-a"), ["woke", "noticed", "lost"]);
    assert_eq!(game.mistakes(), [""; 0]);
}

#[test]
fn eight_creatures_give_the_same_hash_twice_and_with_a_load_on_every_tick() {
    let mut level = vec![
        door("door-a", 0, ""),
        door("door-b", 400, r#", "leaves": "both""#),
        door("door-c", 800, r#", "creature": "stops""#),
    ];
    for index in 0..8 {
        let place = [
            [-300, -200, 100, 200, 300, 500, 600, 700][index],
            90 * (index as i32 % 3) - 90,
        ];
        let set = format!(r#", "prowl_speed": {}"#, 120 + 20 * index);
        level.push(creature(&format!("creature-{index}"), place, &set));
    }
    let play = |ticks: u32, with_loads: bool| {
        let mut game = open(&level);
        let mut hashes = StateHasher::new();
        for tick in 0..ticks {
            let loudness = if tick % 900 < 300 { 100 } else { 0 };
            live(&mut game, at(1_200, 0, 0), 1, loudness);
            hashes.write_u64(game.hash());
            if with_loads {
                game.load(game.save()).unwrap();
            }
        }
        assert!(!game.objects.has_ended());
        assert_eq!(game.objects.creatures(&game.world).count(), 8);
        let doors = game.world.query::<DoorState>();
        assert!(ticks < 1_000 || doors[0].1.is_open() && doors[1].1.is_open());
        hashes.finish()
    };
    assert_eq!(play(150, true), play(150, false));
    let once = play(1_200, false);
    assert_eq!(once, play(1_200, false));
    assert_eq!(once, SAME_EIGHT);
}

#[test]
fn doors_moved_at_random_never_meet_a_creature_and_none_goes_through_a_shut_one() {
    let level = [
        door("door-a", 0, r#", "swing_time": 0.2"#),
        door("door-b", 400, r#", "leaves": "both", "creature": "stops""#),
        door("door-c", 800, r#", "opens_to": 140, "leaves": "right""#),
        creature("creature-a", [-200, 0], r#", "prowl_speed": 300"#),
        creature("creature-b", [600, 100], r#", "prowl_speed": 200"#),
    ];
    let mut game = open(&level);
    let mut chance = Rng::from_seed(31);
    let nobody = at(20_000, 0, 0);
    let mut crossed = [0; 3];
    for tick in 0..8_000 {
        if chance.chance(1, 90) {
            let place = at(chance.below(1_500) as i32 - 200, 100, 0);
            game.noises.push(Noise::new(place, Fx::ONE));
        }
        let used = ["door-a", "door-b", "door-c"][chance.below(3) as usize];
        let before: Vec<Location> = game
            .objects
            .creatures(&game.world)
            .map(|it| it.at)
            .collect();
        game.step(nobody, chance.chance(1, 60).then_some(used));
        for (creature, before) in game.objects.creatures(&game.world).zip(before) {
            let now = creature.at;
            assert!(!touches_a_leaf(&game, now, 30), "tick {tick}: {creature:?}");
            for (index, x) in [0, 400, 800].into_iter().enumerate() {
                if (now.x < Fx::from_int(x)) != (before.x < Fx::from_int(x)) {
                    crossed[index] += 1;
                    let door = game.world.query::<DoorState>()[index].1.clone();
                    assert!(door.is_open(), "tick {tick}: {creature:?} {door:?}");
                }
            }
        }
    }
    assert!(crossed.iter().all(|times| *times > 5), "{crossed:?}");
}

#[test]
#[ignore = "a measurement, not a check"]
fn what_eight_creatures_cost_in_a_tick() {
    for mind in ["simple", "hunter"] {
        let set = format!(r#", "mind": "{mind}""#);
        let mut level = vec![door("door-a", 0, ""), door("door-b", 400, "")];
        level.extend((0..8).map(|index| {
            let place = [[-300, 200, 600, 1_000][index % 4], 150 * (index as i32 / 4)];
            creature(&format!("creature-{index}"), place, &set)
        }));
        let mut game = open(&level);
        let started = std::time::Instant::now();
        for tick in 0..2_000 {
            if tick % 300 == 0 {
                game.noises.push(Noise::new(at(1_200, 0, 0), Fx::ONE));
            }
            game.step(at(20_000, 0, 0), None);
        }
        println!("{mind}: {:?} a tick", started.elapsed() / 2_000);
    }
}

fn hunter(id: &str, place: [i32; 2], set: &str) -> String {
    creature(id, place, &format!(r#", "mind": "hunter"{set}"#))
}

fn act_of(game: &Game<Closures>) -> Act {
    game.world.query::<HunterState>()[0].1.hunter.act
}

fn nobody() -> Location {
    let [x, y, z] = NOBODY;
    at(x, y, z)
}

fn hunt_until_it_is_seen(game: &mut Game<Closures>, player: Location) {
    game.is_lit = true;
    let mut ticks = 0;
    while !game.creature().is_hunting {
        live(game, player, 1, 100);
        ticks += 1;
        let ended = game.objects.has_ended();
        assert!(ticks < 2_400 && !ended, "{:?}", game.creature());
    }
    game.is_lit = false;
}

struct Hunt {
    acts: Vec<Act>,
    combed: Fx,
    events: Vec<String>,
}

fn hunt_and_lose(set: &str) -> Hunt {
    let it = hunter("creature-a", [-300, 0], set);
    let mut game = open(&[door("door-a", 0, ""), it]);
    hunt_until_it_is_seen(&mut game, far(200));
    let mut acts = vec![act_of(&game)];
    let mut combed = Fx::ZERO;
    for _ in 0..6_000 {
        let before = game.creature().at;
        live(&mut game, nobody(), 1, 0);
        let (now, act) = (game.creature().at, act_of(&game));
        if act == Act::Comb {
            combed += (now.x - before.x).abs() + (now.y - before.y).abs();
        }
        if acts.last() != Some(&act) {
            acts.push(act);
        }
        if matches!(act, Act::Prowl | Act::Leave) {
            break;
        }
    }
    assert!(!game.objects.has_ended());
    Hunt {
        acts,
        combed,
        events: events(&game, "creature-a"),
    }
}

#[test]
fn a_hunter_hunts_loses_the_player_combs_the_room_and_gives_up() {
    let hunt = hunt_and_lose(r#", "combs_within": 600"#);
    assert_eq!(hunt.acts.first(), Some(&Act::Chase), "{:?}", hunt.acts);
    assert!(hunt.acts.contains(&Act::Comb), "{:?}", hunt.acts);
    let gave_up = matches!(hunt.acts.last(), Some(Act::Prowl | Act::Leave));
    assert!(gave_up, "{:?}", hunt.acts);
    assert!(hunt.combed > Fx::from_int(100), "{:?}", hunt.combed);
    assert_eq!(hunt.events, ["noticed", "lost"]);
}

#[test]
fn what_a_hunter_does_when_it_loses_the_player_is_a_setting() {
    let looks = hunt_and_lose(r#", "when_lost": "looks_around""#);
    assert!(looks.acts.contains(&Act::Comb), "{:?}", looks.acts);
    assert_eq!(looks.acts.last(), Some(&Act::Prowl), "{:?}", looks.acts);
    assert_eq!(looks.combed, Fx::ZERO);
    let leaves = hunt_and_lose(r#", "when_lost": "leaves""#);
    assert_eq!(leaves.acts.last(), Some(&Act::Leave), "{:?}", leaves.acts);
    assert_eq!(leaves.combed, Fx::ZERO);
    let none = hunt_and_lose(r#", "combs_places": 0"#);
    assert!(none.combed < Fx::from_int(10), "{:?}", none.acts);
}

#[test]
fn a_tree_from_a_file_is_followed_and_a_mistake_in_it_is_told_by_line() {
    let ready_made = hunt_and_lose("");
    let copied = hunt_and_lose(r#", "tree": "trees/copy.tree""#);
    assert_eq!(copied.acts, ready_made.acts);
    assert!(ready_made.acts.contains(&Act::Comb));
    let changed = hunt_and_lose(r#", "tree": "trees/never_combs.tree""#);
    assert!(!changed.acts.contains(&Act::Comb), "{:?}", changed.acts);
    assert_eq!(changed.acts.last(), Some(&Act::Prowl));
    assert_eq!(changed.events, ["noticed", "lost"]);
    let acts = "prowl, sweep, lurk, withdraw, leave, answer, comb, track, chase";
    let unknown = format!("line 17: no act is called \"search\"; the acts are {acts}");
    for (file, reason) in [
        ("trees/mistaken.tree", unknown.as_str()),
        ("trees/nowhere.tree", "is not there, or is not text"),
    ] {
        let set = format!(r#", "tree": "{file}""#);
        let level = hunter("creature-a", [-300, 0], &set);
        let mut game = Game::new(read(&[level.as_str()]), Closures::default());
        let solids = four_rooms();
        let placed = game.objects.place_creatures(&mut game.world, &solids, 7);
        let warnings = placed.unwrap();
        let wanted = format!("its tree {file}, {reason}; it uses the ready-made tree meanwhile");
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert_eq!(warnings[0].object.as_deref(), Some("creature-a"));
        assert_eq!(warnings[0].reason, wanted);
    }
}

#[test]
fn a_hunt_saved_on_every_tick_goes_on_the_same_and_gives_one_hash() {
    let level = [
        door("door-a", 0, ""),
        door("door-b", 400, r#", "leaves": "both""#),
        hunter("creature-a", [-300, 0], r#", "tree": "trees/copy.tree""#),
        hunter("creature-b", [600, 100], r#", "when_lost": "leaves""#),
        creature("creature-c", [1_200, -100], ""),
    ];
    let play = |ticks: u32, with_loads: bool| {
        let mut game = open(&level);
        let mut hashes = StateHasher::new();
        let mut near = true;
        let mut hunted = 0;
        for _ in 0..ticks {
            game.is_lit = near;
            let player = if near { far(200) } else { nobody() };
            live(&mut game, player, 1, if near { 100 } else { 0 });
            let hunts = game.objects.creatures(&game.world).any(|it| it.is_hunting);
            near = near && !hunts;
            hunted += u32::from(hunts && !near);
            hashes.write_u64(game.hash());
            if with_loads {
                game.load(game.save()).unwrap();
            }
        }
        assert!(!game.objects.has_ended());
        assert!(hunted > 10, "{hunted}");
        hashes.finish()
    };
    assert_eq!(play(900, true), play(900, false));
    let once = play(3_000, false);
    assert_eq!(once, play(3_000, false));
    assert_eq!(once, SAME_HUNT);
}

#[test]
fn a_model_is_drawn_where_the_creature_is_with_the_animation_of_what_it_does() {
    let plain = hunter("creature-a", [-300, 0], "");
    let game = Game::new(read(&[plain.as_str()]), Closures::default()).among(four_rooms());
    assert!(!game.creature().has_model);
    assert_eq!(game.objects.drawn(&game.world).count(), 0);
    let look = concat!(
        r#", "model": "beast.glb", "scale": 1.5, "still_animation": "90_ticks""#,
        r#", "prowl_animation": "60_ticks", "hunt_animation": "30_ticks""#,
    );
    for mind in ["simple", "hunter"] {
        let set = format!(r#", "mind": "{mind}"{look}"#);
        let level = creature("creature-a", [-300, 0], &set);
        let mut game = Game::new(read(&[level.as_str()]), Closures::default()).among(four_rooms());
        game.is_lit = true;
        let mut seen = BTreeSet::new();
        for tick in 0..3_000 {
            let (player, loudness) = if tick < 900 {
                (nobody(), 0)
            } else {
                (far(300), 100)
            };
            live(&mut game, player, 1, loudness);
            let creature = game.creature();
            assert!(creature.has_model);
            let drawn: Vec<Drawn> = game.objects.drawn(&game.world).collect();
            let [it] = drawn.as_slice() else {
                panic!("{drawn:?}");
            };
            assert_eq!((it.file.as_str(), it.at), ("beast.glb", creature.at));
            assert_eq!(it.scale, Fx::from_ratio(3, 2));
            let [pose] = it.poses.as_slice() else {
                panic!("{it:?}");
            };
            let length = support::animation_ticks("", &pose.animation).unwrap();
            let length = Fx::from_int(length as i32);
            assert!(pose.ticks >= Fx::ZERO && pose.ticks <= length, "{pose:?}");
            assert_eq!(pose.share, Fx::ONE);
            if creature.is_hunting {
                assert_eq!(pose.animation, "30_ticks", "{mind} {tick}");
            }
            seen.insert(pose.animation.clone());
            if game.objects.has_ended() {
                break;
            }
        }
        let all = ["30_ticks", "60_ticks", "90_ticks"].map(str::to_string);
        assert_eq!(seen, BTreeSet::from(all), "{mind}");
    }
}

#[test]
fn a_catch_that_does_not_end_the_game_is_only_told() {
    let set = r#", "catch_ends": false, "caught_sound": "caught.wav""#;
    let mut game = open(&[creature("creature-a", [-300, 20], set)]);
    game.is_lit = true;
    live(&mut game, far(0), 600, 100);
    assert!(!game.objects.has_ended());
    assert!(events(&game, "creature-a").iter().any(|it| it == "caught"));
}
