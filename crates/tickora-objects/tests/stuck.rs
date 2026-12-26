mod support;

use support::{Closures, Game, at, level_with, read, solids};
use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::{Location, Noise};
use tickora_core::rng::Rng;
use tickora_objects::way::Solids;
use tickora_objects::{CreatureState, DoorState, Hands, Room, Thing};
use tickora_physics::{BodySetup, Placed, Placement, Shape};
use tickora_project::Hundredths;

type Block = (Location, Location);

fn block([x, y]: [i32; 2], [half_x, half_y]: [i32; 2]) -> Block {
    (at(x, y, 150), at(half_x, half_y, 150))
}

fn walls(x: i32, half: i32, openings: &[(i32, i32)]) -> Vec<Block> {
    let mut edges = vec![-half];
    for (middle, width) in openings {
        edges.extend([middle - width / 2, middle + width / 2]);
    }
    edges.push(half);
    let pieces = edges.chunks(2).filter(|piece| piece[1] > piece[0]);
    let piece = |piece: &[i32]| {
        let [low, high] = [piece[0], piece[1]];
        block([x, (low + high) / 2], [5, (high - low) / 2])
    };
    pieces.map(piece).collect()
}

fn two_rooms([back, front]: [i32; 2], half: i32, openings: &[(i32, i32)]) -> Solids {
    let middle = (back + front) / 2;
    let long = (front - back) / 2;
    let mut blocks = vec![(at(middle, 0, -10), at(long, half, 10))];
    blocks.extend(walls(0, half, openings));
    blocks.extend([-half - 5, half + 5].map(|y| block([middle, y], [long, 5])));
    blocks.extend([back - 5, front + 5].map(|x| block([x, 0], [5, half])));
    solids(&blocks)
}

fn door(id: &str, [x, y]: [i32; 2], set: &str) -> String {
    format!(
        r#"{{"id": "{id}", "kind": "door", "at": [{x}, {y}, 0], "set": {{"model": "door.glb"{set}}}}}"#
    )
}

fn creature([x, y]: [i32; 2], set: &str) -> String {
    format!(
        r#"{{"id": "creature-a", "kind": "creature", "at": [{x}, {y}, 0], "set": {{"gives_up_after": 1{set}}}}}"#
    )
}

fn open(objects: &[String], solids: Solids) -> Game<Closures> {
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    Game::new(read(&objects), Closures::default()).among(solids)
}

fn put_a_crate(game: &mut Game<Closures>, [x, y]: [i32; 2], half: [i32; 3]) -> Entity {
    let [half_x, half_y, half_z] = half;
    let shape = Shape::Box {
        half: at(half_x, half_y, half_z),
    };
    let setup = BodySetup::loose(vec![Placed::from(shape)], Fx::from_int(10));
    let entity = game.world.spawn();
    let place = Placement::at(at(x, y, half_z));
    game.physics.spawn_body(entity, setup, place).unwrap();
    entity
}

fn far_away() -> Location {
    at(50_000, 0, 0)
}

fn call(game: &mut Game<Closures>, to: Location) {
    if game.tick.is_multiple_of(60) {
        game.noises.push(Noise::new(to, Fx::ONE));
    }
}

fn ticks_until(
    game: &mut Game<Closures>,
    most: u32,
    called_to: Option<Location>,
    is_there: impl Fn(Location) -> bool,
) -> Option<u32> {
    (0..most).find(|_| {
        if let Some(to) = called_to {
            call(game, to);
        }
        game.step(far_away(), None);
        is_there(game.creature().at)
    })
}

fn is_beyond(x: i32) -> impl Fn(Location) -> bool {
    move |feet| {
        if x < 0 {
            feet.x < Fx::from_int(x)
        } else {
            feet.x > Fx::from_int(x)
        }
    }
}

#[test]
fn a_door_of_any_width_is_opened_from_both_sides() {
    for (width, opens_to) in [(250, 120), (300, 120), (400, 96), (400, 170)] {
        let starts = [-900, 900]
            .into_iter()
            .flat_map(|x| [-600, 0, 600].map(|y| ([x, y], -x / 3)));
        for (start, goal) in starts.chain([-600, 600].map(|y| ([-60, y], 300))) {
            let set = format!(r#", "width": {width}, "opens_to": {opens_to}"#);
            let level = [door("door-a", [0, 0], &set), creature(start, "")];
            let rooms = two_rooms([-1_100, 1_100], 700, &[(0, width)]);
            let mut game = open(&level, rooms);
            let there = ticks_until(&mut game, 3_000, Some(at(goal, 0, 0)), is_beyond(goal / 3));
            let door = &game.world.query::<DoorState>()[0].1;
            assert!(
                there.is_some(),
                "{set} from {start:?}: {door:?} {:?}",
                game.world.query::<CreatureState>()
            );
        }
    }
}

#[test]
fn it_steps_away_from_a_shut_door_that_it_stands_in() {
    for set in ["", r#", "locked": true"#, r#", "creature": "stops""#] {
        for x in [-60, -40, -37, -30, -10, -1, 0, 1, 10, 30, 37, 40, 60] {
            let level = [door("door-a", [0, 0], set), creature([x, 0], "")];
            let mut game = open(&level, two_rooms([-600, 600], 400, &[(0, 130)]));
            let away = |feet: Location| feet.x.abs() + feet.y.abs() > Fx::from_int(150);
            let there = ticks_until(&mut game, 1_500, None, away);
            assert!(there.is_some(), "{set} at {x}: {:?}", game.creature());
            if x.abs() > 3 && !set.is_empty() {
                game.stay(far_away(), 600);
                let now = game.creature().at.x;
                assert_eq!(now < Fx::ZERO, x < 0, "{set} at {x}: {now:?}");
            }
        }
    }
}

#[test]
fn one_switched_on_again_in_a_doorway_that_has_shut_walks_on() {
    let after = |seconds: i16, function: &'static str| {
        move |room: &mut Room, _: &Thing, _: Option<&Thing>| {
            room.after(Hundredths::whole(seconds), function)
        }
    };
    let functions = Closures::default()
        .with("begin", after(1, "shut"))
        .with("shut", |room, _, _| {
            let creature = room.object("creature-a")?;
            room.act(&creature, "switch_off")?;
            let door = room.object("door-a")?;
            room.act(&door, "shut")?;
            room.act(&door, "lock")?;
            room.after(Hundredths::whole(3), "appear")
        })
        .with("appear", |room, _, _| {
            let creature = room.object("creature-a")?;
            room.act(&creature, "switch_on")
        });
    let level = [
        door("door-a", [0, 0], r#", "starts_open": true"#),
        creature([-1, 0], r#", "prowl_speed": 0"#),
    ];
    let objects: Vec<&str> = level.iter().map(String::as_str).collect();
    let started = r#", "on": [{"when": "started", "run": "begin"}]"#;
    let rooms = two_rooms([-600, 600], 400, &[(0, 130)]);
    let mut game = Game::new(level_with(started, &objects), functions).among(rooms);
    game.stay(far_away(), 260);
    assert_eq!(game.mistakes(), [""; 0]);
    assert!(!game.world.query::<DoorState>()[0].1.is_open());
    assert!(game.creature().at.x.abs() < Fx::from_int(20));
    let called_to = Some(at(-400, 0, 0));
    let there = ticks_until(&mut game, 1_500, called_to, is_beyond(-150));
    assert!(there.is_some(), "{:?}", game.creature());
}

#[test]
fn a_crate_in_an_opening_sends_it_elsewhere() {
    let mut game = open(
        &[creature([-300, 0], "")],
        two_rooms([-600, 600], 400, &[(0, 130)]),
    );
    put_a_crate(&mut game, [0, 0], [30, 55, 40]);
    let mut waited = 0;
    let mut longest = 0;
    let mut last = game.creature().at;
    for tick in 0..12_000 {
        if tick < 600 {
            call(&mut game, at(300, 0, 0));
        }
        game.step(far_away(), None);
        let now = game.creature().at;
        waited = if now == last { waited + 1 } else { 0 };
        longest = longest.max(waited);
        last = now;
        assert!(now.x < Fx::ZERO);
    }
    assert!(longest < 400, "{longest}");
}

#[test]
fn with_one_opening_blocked_it_takes_the_other() {
    let rooms = two_rooms([-600, 600], 800, &[(-500, 130), (0, 130), (500, 130)]);
    let mut game = open(&[creature([-300, 0], "")], rooms);
    put_a_crate(&mut game, [0, 0], [30, 55, 40]);
    put_a_crate(&mut game, [0, 500], [30, 55, 40]);
    let called_to = Some(at(300, 200, 0));
    let there = ticks_until(&mut game, 3_600, called_to, is_beyond(100));
    assert!(there.is_some(), "{:?}", game.world.query::<CreatureState>());
}

#[test]
fn with_two_doors_held_shut_it_takes_the_third_way() {
    let mut level = vec![
        creature([-300, 0], ""),
        door("door-a", [0, 0], ""),
        door("door-b", [0, 500], ""),
    ];
    level.push(door("door-c", [0, -1_100], ""));
    let rooms = two_rooms([-600, 600], 1_300, &[(-1_100, 130), (0, 130), (500, 130)]);
    let mut game = open(&level, rooms);
    for y in [0, 500] {
        put_a_crate(&mut game, [-60, y], [20, 20, 20]);
    }
    let called_to = Some(at(300, 200, 0));
    let there = ticks_until(&mut game, 3_600, called_to, is_beyond(100));
    assert!(there.is_some(), "{:?}", game.world.query::<CreatureState>());
}

#[test]
fn a_crate_that_falls_on_it_does_not_hold_it() {
    let rooms = two_rooms([-600, 600], 400, &[(0, 130)]);
    let mut game = open(&[creature([-300, 0], "")], rooms);
    put_a_crate(&mut game, [-300, 0], [30, 30, 60]);
    let called_to = Some(at(300, 0, 0));
    let there = ticks_until(&mut game, 1_500, called_to, is_beyond(100));
    assert!(there.is_some(), "{:?}", game.creature());
}

fn closet(depth: i32) -> Solids {
    let mut blocks = vec![(at(0, 0, -10), at(600, 400, 10))];
    blocks.extend(walls(0, 400, &[(0, 130)]));
    blocks.extend([-105, 105].map(|y| block([-depth / 2, y], [depth / 2, 5])));
    blocks.push(block([-depth - 5, 0], [5, 110]));
    solids(&blocks)
}

#[test]
fn it_gets_out_of_a_closet_whose_door_swings_inwards() {
    for (depth, has_room) in [(120, false), (150, false), (180, true), (300, true)] {
        let level = [
            door("door-a", [0, 0], r#", "holds_for": 2"#),
            creature([-depth / 2, 0], ""),
        ];
        let objects: Vec<&str> = level.iter().map(String::as_str).collect();
        let mut game = Game::new(read(&objects), Closures::default());
        let warnings = game
            .objects
            .place_creatures(&mut game.world, &closet(depth), 7)
            .unwrap();
        let said: Vec<_> = warnings.iter().map(|it| it.object.as_deref()).collect();
        let expected: &[Option<&str>] = if has_room { &[] } else { &[Some("door-a")] };
        assert_eq!(said, expected, "{depth}: {warnings:?}");
        game.physics = closet(depth).physics();
        game.objects
            .place_solids(&game.world, &mut game.physics)
            .unwrap();
        game.solids = Some(closet(depth));
        let there = ticks_until(&mut game, 3_000, Some(at(300, 0, 0)), is_beyond(100));
        let door = &game.world.query::<DoorState>()[0].1;
        assert!(there.is_some(), "{depth}: {door:?} {:?}", game.creature());
        assert_eq!(door.broken, !has_room);
    }
}

#[test]
fn in_rooms_made_at_random_it_gets_wherever_a_way_is_left() {
    for seed in 0..24 {
        let mut chance = Rng::from_seed(seed);
        let widths = [110, 130, 200, 300, 400];
        let mut openings = Vec::new();
        let mut objects = vec![creature([-450, 0], "")];
        let open_way = chance.below(3) as i32;
        let mut crates = Vec::new();
        for index in 0..3 {
            let width = widths[chance.below(5) as usize];
            let y = (index - 1) * 700;
            openings.push((y, width));
            if chance.chance(2, 3) {
                let turn = 180 * chance.below(2);
                let opens_to = 90 + chance.below(80);
                let id = format!("door-{index}");
                objects.push(format!(
                    r#"{{"id": "{id}", "kind": "door", "at": [0, {y}, 0], "turn": [0, {turn}, 0],
                        "set": {{"model": "door.glb", "width": {width}, "opens_to": {opens_to}}}}}"#
                ));
            }
            if index != open_way {
                crates.push(([0, y], [40, width / 2 - 8, 30]));
            }
        }
        let rooms = two_rooms([-900, 900], 1_100, &openings);
        let mut game = open(&objects, rooms);
        for (place, half) in crates {
            put_a_crate(&mut game, place, half);
        }
        let called_to = Some(at(450, 0, 0));
        let there = ticks_until(&mut game, 6_000, called_to, is_beyond(200));
        assert!(
            there.is_some(),
            "seed {seed}, {objects:?}: {:?}",
            game.world.query::<CreatureState>()
        );
    }
}
