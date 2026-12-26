mod support;

use support::{Closures, Game, at, read};
use tickora_core::ecs::{Component, Entity, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::save::Parts;
use tickora_objects::{Away, Hands, Pack, put_in_for_the_first_time};
use tickora_physics::{BodySetup, Placed, Placement, Shape};
use tickora_project::{Hundredths, Item, Items};

const CELLAR: &str = "levels/cellar.level.json";
const TICKS_AFTER: u32 = 600;
const TRIGGER: &str = r#"{"id": "trigger-a", "kind": "trigger", "at": [900, 0, 0],
    "on": [{"when": "entered", "run": "dark"}]}"#;
const LAMP: &str = r#"{"id": "lamp-a", "kind": "point_light", "name": "Lamp", "at": [0, 0, 170]}"#;
const DOOR: &str = r#"{"id": "door-a", "kind": "door", "name": "Gate", "at": [0, -400, 0],
    "set": {"model": "gate.glb"}}"#;
const NOTE: &str = r#"{"id": "note-a", "kind": "note", "at": [0, 300, 0],
    "set": {"model": "note.glb", "text": ["Go up."]}}"#;

const EXIT: &str = r#"{"id": "exit-a", "kind": "exit", "at": [0, 0, 0]}"#;

#[derive(serde::Serialize, serde::Deserialize)]
struct Twin<const SIDE: u8>;

impl<const SIDE: u8> Component for Twin<SIDE> {
    const NAME: &'static str = "twin";

    fn hash_into(&self, _: &mut StateHasher) {}

    fn fields(&self) -> Fields {
        Vec::new()
    }
}

struct Room {
    game: Game<Closures>,
    player: Entity,
}

fn items() -> Items {
    let mut items = Items::default();
    let mut cloth = Item::new("cloth", "cloth.glb");
    cloth.at_most = 6;
    items.add("cloth", cloth).unwrap();
    items
}

fn room() -> Room {
    let functions = Closures::default()
        .with("dark", |room, _, _| {
            let (lamp, gate) = (room.object("Lamp")?, room.object("Gate")?);
            room.act(&lamp, "put_out")?;
            room.act(&gate, "open")?;
            room.after(Hundredths::whole(5), "light")
        })
        .with("light", |room, _, _| {
            let lamp = room.object("Lamp")?;
            room.act(&lamp, "light")
        });
    let mut game = Game::new(read(&[TRIGGER, LAMP, DOOR, NOTE]), functions);
    game.world.register::<Pack>();
    let player = game.world.spawn();
    game.world.insert(player, Pack::default()).unwrap();
    Room { game, player }
}

fn drop_a_crate(room: &mut Room, x: i32) {
    let crate_ = room.game.world.spawn();
    let shape = Placed {
        shape: Shape::Box {
            half: at(20, 20, 20),
        },
        place: Placement::at(at(0, 0, 0)),
    };
    let setup = BodySetup::loose(vec![shape], Fx::from_int(8));
    let place = Placement::at(at(x, 700, 900));
    room.game.physics.spawn_body(crate_, setup, place).unwrap();
}

fn busy(x: i32) -> Room {
    let mut room = room();
    drop_a_crate(&mut room, x);
    let carried = room.game.world.get_mut::<Pack>(room.player).unwrap();
    assert_eq!(carried.take(&items(), "cloth", 4, 6), 4);
    for _ in 0..20 {
        room.game.step(at(900, 0, 0), None);
        room.game.physics.step();
    }
    assert_eq!(room.game.mistakes(), [""; 0]);
    assert_eq!(room.game.objects.waiting().len(), 1);
    room
}

fn put_away(room: &mut Room) -> (Away, Parts) {
    let game = &mut room.game;
    let (world, physics) = (&mut game.world, &game.physics);
    Away::put_away(CELLAR, room.player, world, physics, &game.objects).unwrap()
}

fn cloths(world: &World, player: Entity) -> u32 {
    world.get::<Pack>(player).unwrap().count_of("cloth")
}

#[test]
fn a_level_comes_back_with_the_print_it_was_put_away_with() {
    let (away, carried) = put_away(&mut busy(0));
    let mut back = room();
    let game = &mut back.game;
    let (world, physics) = (&mut game.world, &mut game.physics);
    away.take_out(world, physics, &mut game.objects).unwrap();
    assert!(world.get::<Pack>(back.player).is_none());
    world.put_in(back.player, carried, away.seats()).unwrap();
    assert_eq!(cloths(world, back.player), 4);
    assert_eq!(game.objects.waiting().len(), 1);
    let (again, _) = put_away(&mut back);
    assert_eq!(again.print(), away.print());
}

#[test]
fn a_crate_one_centimetre_further_is_another_print() {
    let prints = [0, 1, 0].map(|x| put_away(&mut busy(x)).0.print());
    assert_ne!(prints[0], prints[1]);
    assert_eq!(prints[0], prints[2]);
}

#[test]
fn what_the_player_carries_is_not_in_the_print() {
    let mut rich = busy(0);
    let pack = rich.game.world.get_mut::<Pack>(rich.player).unwrap();
    pack.take(&items(), "cloth", 1, 6);
    let rich = put_away(&mut rich).0.print();
    assert_eq!(rich, put_away(&mut busy(0)).0.print());
}

#[test]
fn six_hundred_ticks_after_the_return_equal_those_of_a_level_never_left() {
    let mut stayed = busy(0);
    let (away, carried) = put_away(&mut busy(0));
    let mut back = room();
    back.game.tick = stayed.game.tick;
    back.game.rng = stayed.game.rng.clone();
    let game = &mut back.game;
    let (world, physics) = (&mut game.world, &mut game.physics);
    away.take_out(world, physics, &mut game.objects).unwrap();
    world.put_in(back.player, carried, away.seats()).unwrap();
    for tick in 0..TICKS_AFTER {
        for room in [&mut stayed, &mut back] {
            room.game.step(at(900, 0, 0), None);
            room.game.physics.step();
        }
        assert_eq!(back.game.hash(), stayed.game.hash(), "tick {tick}");
        let physics = [&back, &stayed].map(|room| room.game.physics.state_hash());
        assert_eq!(physics[0], physics[1], "tick {tick}");
    }
    assert!(stayed.game.objects.waiting().is_empty());
}

#[test]
fn a_level_seen_for_the_first_time_gets_what_he_carries_and_not_an_empty_pack() {
    let (_, carried) = put_away(&mut busy(0));
    let mut new = room();
    let world = &mut new.game.world;
    put_in_for_the_first_time(new.player, carried, world).unwrap();
    assert_eq!(cloths(world, new.player), 4);
}

#[test]
fn an_open_note_or_an_ended_game_is_not_left() {
    let mut room = room();
    room.game.step(at(0, 300, 0), Some("note-a"));
    let game = &mut room.game;
    let (world, physics) = (&mut game.world, &game.physics);
    let refused = Away::put_away(CELLAR, room.player, world, physics, &game.objects);
    let refused = refused.unwrap_err().to_string();
    assert!(refused.contains("a note is still open"), "{refused}");
    assert_eq!(cloths(&room.game.world, room.player), 0);

    let mut won = Game::new(read(&[EXIT]), Closures::default());
    let player = won.world.spawn();
    won.step(at(0, 0, 0), Some("exit-a"));
    assert!(won.objects.has_ended());
    let (world, physics) = (&mut won.world, &won.physics);
    let refused = Away::put_away(CELLAR, player, world, physics, &won.objects);
    let refused = refused.unwrap_err().to_string();
    assert!(refused.contains("the game has ended here"), "{refused}");
}

#[test]
fn a_level_that_cannot_be_put_away_gives_the_player_back() {
    let mut room = busy(0);
    let game = &mut room.game;
    game.world.register::<Twin<0>>();
    game.world.register::<Twin<1>>();
    let before = game.world.state_hash();
    let (world, physics) = (&mut game.world, &game.physics);
    let refused = Away::put_away(CELLAR, room.player, world, physics, &game.objects);
    let refused = refused.unwrap_err().to_string();
    assert!(refused.contains("component twin"), "{refused}");
    assert_eq!(cloths(&game.world, room.player), 4);
    assert_eq!(game.world.state_hash(), before);
}
