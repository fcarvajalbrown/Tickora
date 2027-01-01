mod support;

use std::collections::BTreeSet;

use support::{Closures, Game, at, read, solids};
use tickora_core::fx::Fx;
use tickora_core::noise::{Location, Noise};
use tickora_core::rng::Rng;
use tickora_objects::way::Solids;
use tickora_objects::{DoorState, HunterState};
use tickora_physics::{Channel, Placement, QueryParams, Shape};
use tickora_play::Mode;

const UPSTAIRS: i32 = 300;
const BRIDGE: i32 = 250;
const MINDS: [&str; 2] = ["simple", "hunter"];

type Block = (Location, Location);

fn steps(count: i32, place: impl Fn(i32, i32) -> Block) -> impl Iterator<Item = Block> {
    (1..=count).map(move |step| place(step, 25 * step / 2))
}

fn house() -> Vec<Block> {
    let mut blocks = vec![
        (at(0, 0, -10), at(620, 420, 10)),
        (at(-260, 0, 290), at(360, 420, 10)),
    ];
    blocks.extend([-610, 610].map(|x| (at(x, 0, 250), at(10, 420, 250))));
    blocks.extend([-410, 410].map(|y| (at(0, y, 250), at(620, 10, 250))));
    blocks.extend(steps(12, |step, half| {
        (at(475 - 30 * step, -310, half), at(15, 90, half))
    }));
    blocks
}

fn wall_with_a_doorway(z: i32) -> [Block; 3] {
    [
        (at(-200, -225, z + 140), at(5, 175, 140)),
        (at(-200, 225, z + 140), at(5, 175, 140)),
        (at(-200, 0, z + 260), at(5, 50, 20)),
    ]
}

fn bridge() -> Vec<Block> {
    let mut blocks = vec![
        (at(0, 0, -10), at(620, 720, 10)),
        (at(0, 0, BRIDGE - 10), at(70, 300, 10)),
    ];
    for side in [-1, 1] {
        blocks.extend(steps(10, |step, half| {
            (at(0, side * (615 - 30 * step), half), at(70, 15, half))
        }));
    }
    blocks
}

fn creature([x, y, z]: [i32; 3], mind: &str) -> String {
    format!(
        r#"{{"id": "creature-a", "kind": "creature", "at": [{x}, {y}, {z}], "set": {{"mind": "{mind}", "hears_to": 3000}}}}"#
    )
}

fn door(id: &str, z: i32, set: &str) -> String {
    format!(
        r#"{{"id": "{id}", "kind": "door", "at": [-200, 0, {z}], "set": {{"model": "door.glb"{set}}}}}"#
    )
}

fn open(objects: &[String], solids: Solids) -> Game<Closures> {
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    Game::new(read(&objects), Closures::default()).among(solids)
}

fn call(game: &mut Game<Closures>, to: Location) {
    game.noises.push(Noise::new(to, Fx::ONE));
}

fn hunts(game: &mut Game<Closures>, player: Location, ticks: u32) -> Vec<Location> {
    let mut walked = vec![game.creature().at];
    for tick in 0..ticks {
        if tick % 60 == 0 {
            call(game, player);
        }
        game.step(player, None);
        walked.push(game.creature().at);
        if game.objects.has_ended() {
            break;
        }
    }
    walked
}

fn has_room(game: &Game<Closures>, feet: Location) -> bool {
    let chest = Location::new(feet.x, feet.y, feet.z + Fx::from_int(110));
    let shape = Shape::Sphere {
        radius: Fx::from_int(30),
    };
    let params = QueryParams::on(Channel::Characters);
    let struck = game.physics.overlap(&shape, Placement::at(chest), &params);
    struck.unwrap().is_empty()
}

fn is_on(z: i32, at: Location) -> bool {
    (at.z - Fx::from_int(z)).abs() < Fx::from_int(40)
}

fn never_leaves_the_floor_by_more_than_a_step(walked: &[Location]) {
    for pair in walked.windows(2) {
        let rise = (pair[1].z - pair[0].z).abs();
        assert!(rise <= Fx::from_int(31), "{pair:?}");
    }
}

fn points_on(game: &mut Game<Closures>, z: i32) -> BTreeSet<[i64; 2]> {
    let nodes = game.objects.points(&game.world, "creature-a").unwrap();
    let on_it = nodes.points().filter(|point| is_on(z, **point));
    on_it.map(|point| [point.x.raw(), point.y.raw()]).collect()
}

#[test]
fn it_hunts_up_the_stairs_and_down_again() {
    for mind in MINDS {
        for (start, player) in [
            ([-500, 200, 0], at(-500, 200, UPSTAIRS)),
            ([-500, 200, UPSTAIRS], at(-500, 200, 0)),
            ([100, 100, 0], at(-100, 100, UPSTAIRS)),
            ([-100, 100, UPSTAIRS], at(-100, 150, 0)),
        ] {
            let mut game = open(&[creature(start, mind)], solids(&house()));
            game.is_lit = true;
            let walked = hunts(&mut game, player, 3_000);
            assert!(game.objects.has_ended(), "{mind} {start:?} {walked:?}");
            assert!((game.creature().at.z - player.z).abs() < Fx::from_int(40));
            never_leaves_the_floor_by_more_than_a_step(&walked);
            let is_on_the_stairs = |at: &Location| is_on(150, *at) && at.y < Fx::from_int(-220);
            assert!(walked.iter().any(is_on_the_stairs), "{mind} {start:?}");
        }
    }
}

#[test]
fn it_walks_under_a_bridge_and_over_it() {
    for mind in MINDS {
        for (start, player, goes_over) in [
            ([-400, 0, 0], at(400, 0, 0), false),
            ([-400, 0, 0], at(0, 0, BRIDGE), true),
            ([0, 0, BRIDGE], at(0, 0, 0), true),
            ([0, 200, BRIDGE], at(0, -200, BRIDGE), true),
        ] {
            let mut game = open(&[creature(start, mind)], solids(&bridge()));
            game.is_lit = true;
            let walked = hunts(&mut game, player, 3_000);
            assert!(game.objects.has_ended(), "{mind} {start:?} {walked:?}");
            assert!((game.creature().at.z - player.z).abs() < Fx::from_int(40));
            never_leaves_the_floor_by_more_than_a_step(&walked);
            let over = walked.iter().any(|at| is_on(BRIDGE, *at));
            assert_eq!(over, goes_over, "{mind} {start:?}");
            let under = |at: &Location| is_on(0, *at) && at.x.abs() < Fx::from_int(40);
            assert!(goes_over || walked.iter().any(under));
        }
    }
}

#[test]
fn a_quiet_player_right_above_it_is_neither_seen_nor_caught() {
    for mind in MINDS {
        for seed in 0..4 {
            let start = [-500 + 100 * seed, 200, 0];
            let player = at(-500 + 100 * seed, 200, UPSTAIRS);
            let asleep = creature(start, mind).replace(r#""mind""#, r#""asleep": true, "mind""#);
            let mut still = open(&[asleep], solids(&house()));
            still.is_lit = true;
            still.stay(player, 600);
            assert!(!still.objects.has_ended());
            let mut game = open(&[creature(start, mind)], solids(&house()));
            game.is_lit = true;
            let mut was_hunting = false;
            for _ in 0..3_000 {
                game.step(player, None);
                let it = game.creature();
                let is_under_the_floor = is_on(0, it.at) && it.at.x < Fx::from_int(60);
                assert!(
                    !(it.is_hunting && !was_hunting && is_under_the_floor),
                    "{mind} {it:?}"
                );
                was_hunting = it.is_hunting;
                if game.objects.has_ended() {
                    assert!(is_on(UPSTAIRS, it.at), "{mind} {it:?}");
                    break;
                }
            }
        }
    }
}

#[test]
fn a_noise_right_above_it_is_as_far_as_the_floor_is_high() {
    let near = r#""hunts_noise_within": 250, "mind""#;
    for (height, hunts_at_once) in [(0, true), (UPSTAIRS, false)] {
        let level = creature([-500, 200, 0], "hunter").replace(r#""mind""#, near);
        let mut game = open(&[level], solids(&house()));
        let player = at(-450, 200, height);
        call(&mut game, player);
        game.step(player, None);
        assert_eq!(game.creature().is_hunting, hunts_at_once, "{height}");
    }
}

#[test]
fn it_loses_the_player_upstairs_and_searches_near_there() {
    let mut game = open(&[creature([-500, 200, 0], "hunter")], solids(&house()));
    game.is_lit = true;
    let player = at(-500, -200, UPSTAIRS);
    while !(game.creature().is_hunting && is_on(UPSTAIRS, game.creature().at)) {
        hunts(&mut game, player, 1);
        assert!(game.tick < 3_000);
    }
    let nowhere = at(20_000, 0, 0);
    let mut combed = Vec::new();
    for _ in 0..1_500 {
        game.step(nowhere, None);
        let hunter = game.world.query::<HunterState>()[0].1.hunter;
        if hunter.mode() == Mode::Search {
            combed.push(game.creature().at);
        }
        if hunter.mode() == Mode::Patrol {
            break;
        }
    }
    let told: Vec<String> = game.happened().into_iter().map(|it| it.2).collect();
    assert!(told.contains(&"lost".to_string()), "{told:?}");
    let upstairs = combed.iter().filter(|at| is_on(UPSTAIRS, **at)).count();
    assert!(combed.len() > 300 && upstairs > 200, "{}", combed.len());
}

#[test]
fn it_prowls_on_both_floors() {
    for mind in MINDS {
        let mut game = open(&[creature([-500, 200, 0], mind)], solids(&house()));
        let mut changes = 0;
        let mut was_up = false;
        for _ in 0..30_000 {
            game.step(at(20_000, 0, 0), None);
            let at = game.creature().at;
            if is_on(if was_up { 0 } else { UPSTAIRS }, at) {
                was_up = !was_up;
                changes += 1;
            }
        }
        assert!(changes > 4, "{mind}: {changes}");
    }
}

#[test]
fn a_door_closes_its_own_floor_only() {
    let mut blocks = house();
    blocks.extend(wall_with_a_doorway(0));
    blocks.extend(wall_with_a_doorway(UPSTAIRS));
    let doors = [door("door-a-low", 0, ""), door("door-b-high", UPSTAIRS, "")];
    for (locked, [is_shut, is_free]) in [(0, [0, UPSTAIRS]), (1, [UPSTAIRS, 0])] {
        let mut level = doors.to_vec();
        level.push(creature([-100, 200, 0], "simple"));
        let mut game = open(&level, solids(&blocks));
        let before = [is_shut, is_free].map(|z| points_on(&mut game, z));
        game.world.query_mut::<DoorState>()[locked].1.locked = true;
        let after = [is_shut, is_free].map(|z| points_on(&mut game, z));
        assert!(after[0].len() < before[0].len());
        assert_eq!(after[1], before[1]);
        game.is_lit = true;
        let walked = hunts(&mut game, at(-400, 0, is_shut), 2_000);
        assert!(!game.objects.has_ended(), "{locked} {:?}", walked.last());
        let walked = hunts(&mut game, at(-400, 0, is_free), 3_000);
        assert!(game.objects.has_ended(), "{locked} {:?}", walked.last());
        let opened: Vec<String> = game.happened().into_iter().map(|it| it.1).collect();
        let free = ["door-b-high", "door-a-low"][locked];
        assert!(opened.contains(&free.to_string()), "{opened:?}");
    }
}

#[test]
fn a_no_go_area_keeps_it_off_its_own_floor_only() {
    for (z, other) in [(0, UPSTAIRS), (UPSTAIRS, 0)] {
        let area = format!(
            r#"{{"id": "no_go_area-a", "kind": "no_go_area", "at": [-450, 0, {}], "set": {{"size": [300, 800, 200]}}}}"#,
            z + 100
        );
        let level = [area, creature([100, 200, 0], "simple")];
        let mut game = open(&level, solids(&house()));
        let is_inside = |at: Location| at.x < Fx::from_int(-300);
        for (height, is_caught) in [(z, false), (other, true)] {
            let walked = hunts(&mut game, at(-500, 200, height), 3_000);
            assert_eq!(game.objects.has_ended(), is_caught, "{z} {height}");
            let inside = walked.iter().filter(|at| is_inside(**at));
            assert!(inside.clone().all(|at| is_on(other, *at)), "{z}");
            assert!(!is_caught || inside.count() > 0);
        }
    }
}

#[test]
fn random_players_in_the_house_and_a_load_every_few_seconds_give_the_same() {
    let places = [
        at(-500, 200, 0),
        at(-500, 200, UPSTAIRS),
        at(300, 200, 0),
        at(0, -100, UPSTAIRS),
        at(325, -310, 125),
        at(-200, 0, 0),
        at(-400, -300, UPSTAIRS),
    ];
    let mut floors = BTreeSet::new();
    for seed in 0..8 {
        let mind = MINDS[seed as usize % 2];
        let level = [creature([-500, -200, 0], mind)];
        let mut game = open(&level, solids(&house()));
        let mut again = open(&level, solids(&house()));
        let mut chance = Rng::from_seed(seed);
        let mut feet = places[0];
        for tick in 0..6_000 {
            if tick % 200 == 0 {
                feet = places[chance.below(places.len() as u32) as usize];
                game.is_lit = chance.chance(1, 2);
                again.is_lit = game.is_lit;
            }
            if chance.chance(1, 90) {
                call(&mut game, feet);
                call(&mut again, feet);
            }
            if tick % 307 == 0 {
                let parts = game.save();
                again.load(parts).unwrap();
            }
            game.step(feet, None);
            again.step(feet, None);
            assert_eq!(game.hash(), again.hash(), "seed {seed}, tick {tick}");
            let it = game.creature().at;
            assert!(has_room(&game, it), "{it:?}");
            floors.extend([0, UPSTAIRS].into_iter().filter(|z| is_on(*z, it)));
            if game.objects.has_ended() {
                break;
            }
        }
    }
    assert_eq!(floors, [0, UPSTAIRS].into());
}
