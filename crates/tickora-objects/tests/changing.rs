mod support;

use std::collections::BTreeSet;

use support::{Game, at, level_with};
use tickora_core::path::AssetPath;
use tickora_objects::{IS_NEW, LampState, Scripts, Setup, Waits, taken_while_playing, waiting};
use tickora_project::{
    Hundredths, Items, Kinds, Level, ObjectId, Project, Saving, Value, WhileReading,
};

const LEVEL: &str = "levels/cellar.level.json";
const SCRIPT: &str = "levels/cellar.rhai";
const TRIGGER: &str = r#"{"id": "trigger-aaaa", "kind": "trigger", "at": [600, 200, 0],
    "on": [{"when": "entered", "run": "f"}]}"#;
const LAMP: &str =
    r#"{"id": "point_light-aaaa", "kind": "point_light", "name": "Lamp", "at": [0, 0, 0]}"#;
const DOOR: &str = r#"{"id": "door-aaaa", "kind": "door", "name": "Gate", "at": [0, 0, 0], "set": {"model": "a.glb"}}"#;
const COUNTS: &str = "fn f(me, who) { set(\"times\", get(\"times\", 0) + 1); }";
const COUNTS_AND_PUTS_OUT: &str =
    "fn f(me, who) { if get(\"times\", 0) == 1 { object(\"Lamp\").put_out(); } }";

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).unwrap()
}

fn id(text: &str) -> ObjectId {
    ObjectId::new(text).unwrap()
}

fn scripts(level: &Level, text: &str) -> Scripts {
    let project = Project::new(Kinds::engine(), [(path(LEVEL), level.clone())])
        .and_then(|project| project.with_scripts([(path(SCRIPT), text.to_string())]))
        .unwrap();
    Scripts::read(&project, &path(LEVEL))
}

fn change(game: &mut Game<Scripts>, level: &Level, text: &str) {
    let kinds = Kinds::engine();
    game.objects.change(&Setup {
        level,
        kinds: &kinds,
        reading: WhileReading::default(),
        saving: Saving::default(),
        sound_ticks: &|_| None,
        animation_ticks: &|_, _| None,
        tree_text: &|_| None,
        machines: &Default::default(),
        nowhere: &BTreeSet::new(),
        file: LEVEL,
        items: &Items::default(),
    });
    game.functions = scripts(level, text);
}

fn is_lit(game: &Game<Scripts>) -> bool {
    game.world.query::<LampState>()[0].1.lit
}

#[test]
fn new_steps_act_in_the_running_game_which_remembers_what_happened() {
    let level = level_with("", &[TRIGGER, LAMP, DOOR]);
    let mut game = Game::new(level.clone(), scripts(&level, COUNTS));
    let (away, there) = (at(0, 0, 0), at(600, 200, 0));
    game.stay(there, 3);
    game.stay(away, 3);
    let before = game.hash();
    change(&mut game, &level, COUNTS_AND_PUTS_OUT);
    assert_eq!(game.hash(), before);
    assert!(is_lit(&game));
    game.stay(there, 3);
    assert_eq!(game.mistakes(), Vec::<String>::new());
    assert!(!is_lit(&game));
}

#[test]
fn a_box_that_moves_and_a_name_that_changes_are_taken_at_once() {
    let kinds = Kinds::engine();
    let level = level_with("", &[TRIGGER, LAMP, DOOR]);
    let mut game = Game::new(level.clone(), scripts(&level, COUNTS));
    game.stay(at(0, 0, 0), 3);
    let mut wanted = level.clone();
    wanted.object_mut(&id("trigger-aaaa")).unwrap().at = [Hundredths::ZERO; 3];
    wanted.object_mut(&id("point_light-aaaa")).unwrap().name = "Torch".to_string();
    let (taken, waits) = taken_while_playing(&level, &wanted, &kinds);
    assert_eq!((&taken, waits), (&wanted, Vec::new()));
    change(
        &mut game,
        &taken,
        "fn f(me, who) { object(\"Torch\").put_out(); }",
    );
    game.stay(at(0, 0, 0), 3);
    assert_eq!(game.mistakes(), Vec::<String>::new());
    assert!(!is_lit(&game));
}

#[test]
fn what_the_running_game_cannot_take_is_named_and_left_as_it_was() {
    let kinds = Kinds::engine();
    let level = level_with("", &[TRIGGER, LAMP, DOOR]);
    let mut wanted = level_with(
        "",
        &[
            TRIGGER,
            LAMP,
            DOOR,
            r#"{"id": "note-aaaa", "kind": "note", "at": [0, 0, 0], "set": {"model": "a.glb", "text": ["Go."]}}"#,
        ],
    );
    let door = wanted.object_mut(&id("door-aaaa")).unwrap();
    door.at = [Hundredths::whole(100); 3];
    door.set(&kinds, "locked", Value::Flag(true)).unwrap();
    let locked = Value::Text("Stuck.".to_string());
    door.set(&kinds, "locked_text", locked.clone()).unwrap();
    let waits = |id_text: &str, what: &[&str]| Waits {
        object: Some(id(id_text)),
        what: what.iter().map(ToString::to_string).collect(),
    };
    let (taken, found) = taken_while_playing(&level, &wanted, &kinds);
    assert_eq!(
        found,
        [
            waits("door-aaaa", &["place", "locked"]),
            waits("note-aaaa", &[IS_NEW]),
        ]
    );
    let door = taken.object(&id("door-aaaa")).unwrap();
    assert_eq!(door.at, [Hundredths::ZERO; 3]);
    assert_eq!(door.get(&kinds, "locked_text"), Some(&locked));
    assert!(taken.object(&id("note-aaaa")).is_none());
    let nothing_taken = waiting(&level, &wanted, &kinds);
    assert_eq!(nothing_taken[0].what.len(), 3);
}

#[test]
fn an_animated_mesh_takes_how_it_plays_at_once_and_names_what_waits() {
    let kinds = Kinds::engine();
    let puppet = |set: &str, x: i32| {
        format!(
            r#"{{"id": "animated_mesh-aaaa", "kind": "animated_mesh", "at": [{x}, 0, 0], "set": {{{set}}}}}"#
        )
    };
    let level = level_with("", &[&puppet(r#""mesh": "a.glb""#, 0)]);
    let set = r#""mesh": "b.glb", "animation": "walk", "speed": 50, "loop": false, "starts_at": 2"#;
    let wanted = level_with("", &[&puppet(set, 100)]);
    let (taken, found) = taken_while_playing(&level, &wanted, &kinds);
    let what = ["mesh", "starts_at"].map(str::to_string).to_vec();
    let object = Some(id("animated_mesh-aaaa"));
    assert_eq!(found, [Waits { object, what }]);
    let puppet = taken.object(&id("animated_mesh-aaaa")).unwrap();
    assert_eq!(puppet.at[0], Hundredths::whole(100));
    let walk = Value::Text("walk".to_string());
    assert_eq!(puppet.get(&kinds, "animation"), Some(&walk));
    assert_eq!(puppet.get(&kinds, "loop"), Some(&Value::Flag(false)));
    let half = Value::Fixed(Hundredths::whole(50));
    assert_eq!(puppet.get(&kinds, "speed"), Some(&half));
}
