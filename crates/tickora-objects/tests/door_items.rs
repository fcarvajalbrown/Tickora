mod support;

use support::{Closures, Game, at, read};
use tickora_objects::{DoorState, KeyState, Pack, Prompt};
use tickora_project::{Item, Items};

const KEY: &str =
    r#"{"id": "key-a", "kind": "key", "at": [500, 500, 0], "set": {"model": "key.glb"}}"#;

fn door(set: &str) -> String {
    format!(
        r#"{{"id": "door-a", "kind": "door", "at": [0, 0, 0], "set": {{"model": "door.glb", "locked": true{set}}}}}"#
    )
}

fn game(objects: &[&str], carried: &str) -> Game<Closures> {
    let mut game = Game::new(read(objects), Closures::default());
    game.gaze = at(-1, 0, 0);
    let mut items = Items::default();
    items.add(carried, Item::new(carried, "thing.glb")).unwrap();
    let mut pack = Pack::default();
    assert_eq!(pack.take(&items, carried, 1, 20), 1);
    game.world.register::<Pack>();
    let player = game.world.spawn();
    game.world.insert(player, pack).unwrap();
    game
}

fn carried(game: &Game<Closures>, item: &str) -> u32 {
    game.world.query::<Pack>()[0].1.count_of(item)
}

fn is_locked(game: &Game<Closures>) -> bool {
    game.world.query::<DoorState>()[0].1.locked
}

fn prompt(game: &Game<Closures>) -> Option<Prompt> {
    game.prompt(at(100, 0, 0)).map(|(_, prompt)| prompt)
}

fn press(game: &mut Game<Closures>) {
    assert_eq!(game.press(at(100, 0, 0)).as_deref(), Some("door-a"));
}

#[test]
fn a_locked_door_offers_itself_to_who_carries_its_item_and_looking_takes_nothing() {
    let door = door(r#", "opens_with": "fuse", "takes_it": true"#);
    let mut game = game(&[&door], "fuse");
    for _ in 0..3 {
        assert_eq!(prompt(&game), Some(Prompt::offer("unlock the door")));
    }
    assert_eq!(carried(&game, "fuse"), 1);
    press(&mut game);
    assert!(!is_locked(&game));
    assert_eq!(carried(&game, "fuse"), 0);
}

#[test]
fn an_item_that_is_not_taken_stays_in_the_pack() {
    let door = door(r#", "opens_with": "fuse""#);
    let mut game = game(&[&door], "fuse");
    assert_eq!(prompt(&game), Some(Prompt::offer("unlock the door")));
    press(&mut game);
    assert!(!is_locked(&game));
    assert_eq!(carried(&game, "fuse"), 1);
}

#[test]
fn another_item_neither_offers_nor_opens() {
    let door = door(r#", "opens_with": "fuse", "takes_it": true"#);
    let mut game = game(&[&door], "cloth");
    assert_eq!(prompt(&game), Some(Prompt::notice("locked")));
    press(&mut game);
    assert!(is_locked(&game));
    assert_eq!(carried(&game, "cloth"), 1);
}

#[test]
fn the_item_serves_while_the_key_still_lies_and_is_kept_once_the_key_is_carried() {
    let door = door(r#", "key": "key-a", "opens_with": "fuse", "takes_it": true"#);
    let mut without_the_key = game(&[&door, KEY], "fuse");
    assert_eq!(
        prompt(&without_the_key),
        Some(Prompt::offer("unlock the door"))
    );
    press(&mut without_the_key);
    assert!(!is_locked(&without_the_key));
    assert_eq!(carried(&without_the_key, "fuse"), 0);

    let mut with_the_key = game(&[&door, KEY], "fuse");
    with_the_key.step(at(100, 0, 0), Some("key-a"));
    assert_eq!(
        *with_the_key.world.query::<KeyState>()[0].1,
        KeyState::Carried
    );
    press(&mut with_the_key);
    assert!(!is_locked(&with_the_key));
    assert_eq!(carried(&with_the_key, "fuse"), 1);
}

#[test]
fn a_door_pulled_by_hand_offers_and_unlocks_the_same_way() {
    let door = door(r#", "opens_by": "drag", "opens_with": "fuse", "takes_it": true"#);
    let mut game = game(&[&door], "fuse");
    assert_eq!(prompt(&game), Some(Prompt::offer("unlock the door")));
    assert_eq!(carried(&game, "fuse"), 1);
    press(&mut game);
    assert!(!is_locked(&game));
    assert_eq!(carried(&game, "fuse"), 0);
}
