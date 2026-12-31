mod support;

use support::{Closures, Game, at, four_rooms, read, solids};
use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::{Location, Noise};
use tickora_objects::{Hands, HungState, Kept, MOST_PIECES, Placed, Thing};
use tickora_physics::{Channel, CharacterTuning, QueryParams, Size};

const BOTTLE: &str = r#"{"id": "loose_thing-a", "kind": "loose_thing", "name": "Bottle", "at": [100, 0, 100], "on": [{"when": "broken", "run": "tells"}],
    "set": {"model": "bottle.glb", "size": [9, 9, 31], "weight": 2, "hit_sound": "clink.wav", "breaks": true,
    "break_sound": "glass.wav", "leaves": "pieces", "piece_model": "shard.glb", "piece_model_2": "neck.glb", "moves_for": 2}}"#;
const BOARD: &str = r#"{"id": "loose_thing-b", "kind": "loose_thing", "name": "Board", "at": [300, 0, 60],
    "set": {"model": "board.glb", "size": [4, 172, 80], "weight": 6, "fixed": true, "breaks": true, "breaks_at": 30,
    "break_sound": "wood.wav", "leaves": "broken", "broken_model": "stumps.glb"}}"#;
const STONE: &str = r#"{"id": "loose_thing-c", "kind": "loose_thing", "name": "Stone", "at": [200, 0, 95],
    "set": {"model": "stone.glb", "size": [20, 11, 9], "weight": 3, "physical_material": "stone"}}"#;

struct Room {
    game: Game<Closures>,
    heard: Vec<String>,
    loudest: Fx,
}

fn all_of(count: usize, set: &str) -> Vec<String> {
    let crates = (0..count).map(|number| {
        let x = 100 + 60 * number;
        format!(
            r#"{{"id": "loose_thing-{number:02}", "kind": "loose_thing", "name": "Crate {number}", "at": [{x}, 0, 0.5], "set": {{"model": "crate.glb", "breaks": true{set}}}}}"#
        )
    });
    crates.collect()
}

fn among(objects: &[&str], functions: Closures) -> Room {
    let blocks = [
        (at(400, 0, -10), at(1_000, 1_000, 10)),
        (at(605, 0, 150), at(5, 1_000, 150)),
    ];
    Room {
        game: Game::new(read(objects), functions).among(solids(&blocks)),
        heard: Vec::new(),
        loudest: Fx::ZERO,
    }
}

fn room(objects: &[&str]) -> Room {
    among(objects, Closures::default().with("tells", |_, _, _| Ok(())))
}

impl Room {
    fn stay(&mut self, ticks: u32) {
        for _ in 0..ticks {
            let game = &mut self.game;
            game.objects.begin_tick(game.tick);
            game.objects
                .run_functions(&mut game.world, &mut game.rng, &mut game.functions);
            let (world, physics) = (&mut game.world, &mut game.physics);
            game.objects.move_things(world, physics, &[]).unwrap();
            physics.step();
            let body = CharacterTuning::default();
            game.objects
                .after_physics(world, physics, &body, at(0, 0, 0))
                .unwrap();
            for noise in game.objects.noises() {
                self.loudest = self.loudest.max(noise.loudness);
            }
            self.heard
                .extend(game.objects.sounds().iter().map(|it| it.file.clone()));
            game.tick += 1;
        }
    }

    fn entity(&self, id: &str) -> Entity {
        let placed = self.game.world.query::<Placed>().into_iter();
        let mut placed = placed.filter(|(_, placed)| placed.id == id);
        placed.next().unwrap().0
    }

    fn flies(&mut self, id: &str, speed: i32) {
        let entity = self.entity(id);
        let physics = &mut self.game.physics;
        physics
            .set_speeds(entity, at(speed, 0, 0), Location::default())
            .unwrap();
        self.stay(1);
    }

    fn does(&mut self, id: &str, action: &str) {
        let game = &mut self.game;
        let mut hands = tickora_objects::Room::with(std::mem::take(&mut game.objects));
        hands.world = std::mem::take(&mut game.world);
        hands.act(&Thing::Object(id.to_string()), action).unwrap();
        (game.objects, game.world) = (hands.objects, hands.world);
    }

    fn files(&self) -> Vec<String> {
        let drawn = self.game.objects.drawn(&self.game.world);
        drawn.map(|it| it.file).collect()
    }

    fn count(&self, file: &str) -> usize {
        self.files().iter().filter(|it| *it == file).count()
    }

    fn is_broken(&self, id: &str) -> bool {
        self.game.objects.is_broken(id)
    }

    fn hash(&self) -> (u64, u64) {
        (self.game.hash(), self.game.physics.state_hash())
    }

    fn fits(&self, feet: Location) -> bool {
        let characters = QueryParams::on(Channel::Characters);
        let body = CharacterTuning::default();
        body.fits(&self.game.physics, feet, Size::Standing, &characters)
    }
}

#[test]
fn a_thrown_bottle_breaks_is_heard_and_stays_broken_after_a_load() {
    let mut room = room(&[BOTTLE]);
    room.flies("loose_thing-a", 1_200);
    room.stay(60);
    assert!(room.is_broken("loose_thing-a"));
    assert!(room.heard.contains(&"glass.wav".to_string()));
    assert_eq!(room.loudest, Fx::ONE);
    let happened = room.game.happened();
    assert_eq!(happened.iter().filter(|it| it.2 == "broken").count(), 1);
    assert_eq!(room.game.ran().len(), 1);
    assert_eq!(room.count("bottle.glb"), 0);
    assert_eq!(room.count("shard.glb") + room.count("neck.glb"), 6);
    let mut again = self::room(&[BOTTLE]);
    again.game.load(room.game.save()).unwrap();
    again.game.tick = room.game.tick;
    for tick in 0..500 {
        assert_eq!(again.hash(), room.hash(), "tick {tick}");
        again.stay(1);
        room.stay(1);
    }
    assert!(again.is_broken("loose_thing-a"));
    assert_eq!(again.files(), room.files());
}

#[test]
fn a_bottle_that_falls_from_a_low_place_stays_whole() {
    let mut room = room(&[&BOTTLE.replace("[100, 0, 100]", "[100, 0, 50]")]);
    room.stay(120);
    assert!(!room.is_broken("loose_thing-a"));
    assert!(room.heard.contains(&"clink.wav".to_string()));
    assert_eq!(room.count("bottle.glb"), 1);
}

#[test]
fn a_bottle_that_falls_from_a_shelf_breaks() {
    let mut room = room(&[&BOTTLE.replace("[100, 0, 100]", "[100, 0, 180]")]);
    room.stay(120);
    assert!(room.is_broken("loose_thing-a"));
}

#[test]
fn a_board_across_the_way_holds_a_bottle_and_breaks_by_a_stone() {
    let mut room = room(&[BOTTLE, BOARD]);
    room.flies("loose_thing-a", 1_200);
    room.stay(30);
    assert!(room.is_broken("loose_thing-a"));
    assert!(!room.is_broken("loose_thing-b"));
    assert!(!room.fits(at(300, 0, 0)));
    let mut room = self::room(&[BOARD, STONE]);
    room.flies("loose_thing-c", 1_200);
    room.stay(30);
    assert!(room.is_broken("loose_thing-b"));
    assert!(room.fits(at(300, 0, 0)));
    assert_eq!(room.count("board.glb"), 0);
    assert_eq!(room.count("stumps.glb"), 1);
}

#[test]
fn a_board_stays_up_and_is_never_offered_to_the_hand() {
    let mut room = room(&[BOARD]);
    let height = |room: &Room| {
        let mut drawn = room.game.objects.drawn(&room.game.world);
        drawn.next().unwrap().at.z
    };
    room.stay(1);
    let before = height(&room);
    assert!((before - Fx::from_int(60)).abs() < Fx::from_ratio(1, 100));
    room.stay(120);
    assert_eq!(height(&room), before);
    assert_eq!(room.game.prompt(at(220, 0, 0)), None);
}

#[test]
fn a_function_breaks_a_thing_once_and_reads_it() {
    let functions = Closures::default().with("tells", |_, _, _| Ok(()));
    let functions = functions.with("smashes", |room, me, _| {
        assert_eq!(room.read(me, "is_broken")?, Kept::Flag(false));
        room.act(me, "smash")?;
        room.act(me, "smash")?;
        assert_eq!(room.read(me, "is_broken")?, Kept::Flag(true));
        Ok(())
    });
    let told = r#"{"when": "broken", "run": "tells"}"#;
    let more = r#"{"when": "broken", "run": "tells"}, {"when": "hit_hard", "run": "smashes"}"#;
    let bottle = BOTTLE
        .replace(told, more)
        .replace(r#""breaks": true"#, r#""breaks": true, "breaks_at": 0"#);
    let mut room = among(&[&bottle], functions);
    room.flies("loose_thing-a", 1_200);
    room.stay(60);
    assert!(room.is_broken("loose_thing-a"));
    let broken = room.game.happened();
    assert_eq!(broken.iter().filter(|it| it.2 == "broken").count(), 1);
    assert_eq!(room.game.mistakes(), [""; 0]);
}

fn smashes_all(count: usize, set: &str) -> Room {
    let crates = all_of(count, set);
    let crates: Vec<&str> = crates.iter().map(String::as_str).collect();
    let mut room = among(&crates, Closures::default());
    room.stay(30);
    for number in 0..count {
        room.does(&format!("loose_thing-{number:02}"), "smash");
    }
    room
}

#[test]
fn a_level_keeps_so_many_pieces_and_they_lie_still_after_their_time() {
    let set = r#", "leaves": "pieces", "piece_model": "bit.glb", "pieces": 12, "moves_for": 1"#;
    let mut room = smashes_all(8, set);
    let entities = room.game.world.entity_count();
    room.stay(1);
    assert_eq!(room.count("bit.glb"), MOST_PIECES);
    assert_eq!(room.game.world.entity_count(), entities + MOST_PIECES);
    room.stay(400);
    assert_eq!(room.game.world.entity_count(), entities);
    let left = room.count("bit.glb");
    assert!(left > MOST_PIECES / 2, "{left}");
    let places = |room: &Room| -> Vec<Location> {
        let drawn = room.game.objects.drawn(&room.game.world);
        drawn.map(|it| it.at).collect()
    };
    let before = places(&room);
    room.stay(60);
    assert_eq!(places(&room), before);
}

#[test]
fn nobody_meets_a_piece() {
    let set = r#", "leaves": "pieces", "piece_model": "bit.glb", "piece_size": [30, 30, 30]"#;
    let mut room = smashes_all(4, set);
    for _ in 0..120 {
        room.stay(1);
        for channel in [
            Channel::Bodies,
            Channel::Characters,
            Channel::Sight,
            Channel::Sound,
        ] {
            let physics = &room.game.physics;
            let params = QueryParams::on(channel);
            let hits = physics.line_trace_all(at(-100, 0, 15), at(590, 0, 15), &params);
            assert_eq!(hits, []);
        }
        assert!(room.fits(at(160, 0, 0)));
    }
}

#[test]
fn a_door_swings_through_the_pieces_as_if_they_were_not_there() {
    let door = r#"{"id": "door-a", "kind": "door", "at": [130, 0, 0], "set": {"model": "door.glb", "opens_by": "drag"}}"#;
    let swings = |leaves: &str| {
        let set = format!(
            r#", "weight": 300, "leaves": "{leaves}", "piece_model": "bit.glb", "piece_size": [30, 30, 30]"#
        );
        let mut objects = all_of(2, &set);
        objects.push(door.to_string());
        let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
        let mut room = among(&objects, Closures::default());
        room.stay(30);
        room.does("loose_thing-00", "smash");
        room.does("loose_thing-01", "smash");
        room.does("door-a", "open");
        let mut way = Vec::new();
        for _ in 0..240 {
            room.stay(1);
            way.push(room.game.world.query::<HungState>()[0].1.at);
        }
        way
    };
    let free = swings("nothing");
    assert!(free[239] > Fx::from_int(60), "{:?}", free[239]);
    assert_eq!(swings("pieces"), free);
}

fn gate(set: &str) -> Game<Closures> {
    let board = format!(
        r#"{{"id": "loose_thing-a", "kind": "loose_thing", "at": [0, 0, 0], "set": {{"model": "board.glb", "size": [5, 128, 180], "fixed": true, "breaks": true, "break_sound": "wood.wav", "holds_for": 3{set}}}}}"#
    );
    let creature = r#"{"id": "creature-a", "kind": "creature", "at": [-200, 0, 0], "set": {"gives_up_after": 8}}"#;
    Game::new(read(&[&board, creature]), Closures::default()).among(four_rooms())
}

fn calls_it(game: &mut Game<Closures>, ticks: u32) -> Fx {
    let there = at(250, 0, 0);
    let mut farthest = game.creature().at.x;
    for _ in 0..ticks {
        if game.objects.has_ended() {
            break;
        }
        if game.tick.is_multiple_of(60) {
            game.noises.push(Noise::new(there, Fx::ONE));
        }
        game.step(there, None);
        farthest = farthest.max(game.creature().at.x);
    }
    farthest
}

#[test]
fn a_creature_breaks_what_may_be_broken_and_walks_through() {
    let mut game = gate(r#", "creature_breaks": true"#);
    let farthest = calls_it(&mut game, 1_500);
    assert!(game.objects.is_broken("loose_thing-a"));
    assert!(farthest > Fx::from_int(50), "{farthest:?}");
    let by: Vec<_> = game.happened().into_iter().map(|it| it.2).collect();
    assert!(by.contains(&"broken".to_string()), "{by:?}");
}

#[test]
fn a_creature_stays_behind_what_it_may_not_break() {
    let mut game = gate("");
    let farthest = calls_it(&mut game, 1_500);
    assert!(!game.objects.is_broken("loose_thing-a"));
    assert!(farthest < Fx::ZERO, "{farthest:?}");
}

#[test]
fn half_broken_by_a_creature_it_goes_on_the_same_after_a_load() {
    let set = r#", "creature_breaks": true"#;
    let mut game = gate(set);
    calls_it(&mut game, 200);
    let mut again = gate(set);
    again.load(game.save()).unwrap();
    (again.tick, again.creatures) = (game.tick, game.creatures.clone());
    for tick in 0..600 {
        assert_eq!(again.hash(), game.hash(), "tick {tick}");
        calls_it(&mut again, 1);
        calls_it(&mut game, 1);
    }
    assert!(again.objects.is_broken("loose_thing-a"));
}
