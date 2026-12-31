use std::path::{Path, PathBuf};
use std::time::Instant;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::game::Window;
use starter_game::parts::Outcome;
use starter_game::tuning;
use tickora_app::front::BY_HAND;
use tickora_app::words::PROGRESS_KEPT;
use tickora_app::{Game, KeyCode, KeyInput, Options, Place, Saves, advance};
use tickora_core::ecs::Component;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::save::{PROGRESS, Parts, Save};
use tickora_core::sim::{Loaded, Opened, Origin, Runner};
use tickora_objects::{
    CreatureState, DoorState, HungState, ItemState, Journal, KeyState, MeterStates, NoteState,
    Pack, Placed, SavePlaceState, place_to_drop,
};
use tickora_play::mover::distance;
use tickora_project::{Going, Hundredths, Item, Mark, Meter, Then};

const SEED: u64 = 1;
const HALL: &str = "levels/hall.level.json";
const YARD: &str = "levels/yard.level.json";
const STORED: &str = "tests/saves/first.tksave";
const LAMP: &str = r#"{"id": "point_light-new", "kind": "point_light", "at": [300, 100, 200]}"#;
const DOOR: &str = r#"{"id": "door-a", "kind": "door", "name": "Gate", "at": [200, 100, 0], "turn": [0, 180, 0],
    "set": {"model": "meshes/door_leaf.glb", "width": 200, "locked": true, "key": "key-a"}}"#;
const KEY: &str = r#"{"id": "key-a", "kind": "key", "name": "Key", "at": [700, 100, 0],
    "set": {"model": "meshes/things/key.glb", "used_up": true}}"#;
const FUSE: &str = r#"{"id": "item-a", "kind": "item", "name": "Fuse", "at": [700, 100, 0],
    "set": {"item": "fuse", "count": 2}}"#;
const LETTER: &str = r#"{"id": "note-a", "kind": "note", "name": "Letter", "at": [700, 100, 0],
    "set": {"model": "meshes/flask.glb", "text": ["Go back."]}}"#;
const LID: &str = r#"{"id": "lid-a", "kind": "lid", "name": "Lid", "at": [700, 100, 60],
    "set": {"model": "meshes/chest_lid.glb"}}"#;
const ONCE: &str = r#"{"id": "trigger-a", "kind": "trigger", "at": [100, 100, 0], "set": {"size": [150, 150, 200]},
    "on": [{"when": "entered", "run": "comes_once", "once": true}]}"#;
const EACH_TIME: &str = r#"{"id": "trigger-b", "kind": "trigger", "at": [100, 100, 0], "set": {"size": [150, 150, 200]},
    "on": [{"when": "entered", "run": "comes_in"}]}"#;
const WHAT_HAPPENS: &str = r#"
fn begins(me, who) {
    set("began", get("began", 0) + 1);
    object("Key").take();
    object("Fuse").take();
    object("Letter").show();
    object("Lid").open();
}
fn comes_once(me, who) { set("once", get("once", 0) + 1); give("coin", 1); }
fn comes_in(me, who) { set("in", get("in", 0) + 1); give("coin", 1); }
"#;

type Change<'a> = &'a dyn Fn(&mut Vec<String>);

struct Project {
    root: PathBuf,
}

fn floor(x: i32) -> String {
    format!(
        r#"{{"id": "mesh-floor{x}", "kind": "mesh", "at": [{x}, 100, 0], "set": {{"mesh": "meshes/floor.glb"}}}}"#
    )
}

fn furnished(more: &[&str]) -> Vec<String> {
    let start = r#"{"id": "start-a", "kind": "start", "at": [100, 100, 0]}"#;
    let floors = [100, 300, 500, 700, 900].map(floor).into_iter();
    let more = more.iter().map(ToString::to_string);
    floors.chain([start.to_string()]).chain(more).collect()
}

fn level(on: &str, objects: &[String]) -> String {
    let objects = objects.join(",");
    format!(r#"{{"format": "tickora-level 0", "on": [{on}], "objects": [{objects}]}}"#)
}

fn air() -> Meter {
    let mut air = Meter::new("Air");
    air.starts_at = Hundredths::whole(60);
    air.marks = vec![Mark {
        at: Hundredths::whole(50),
        going: Going::Down,
        then: Then::Run("gasps".to_string()),
        once: true,
    }];
    air
}

impl Project {
    fn new(name: &str) -> Project {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("update_{name}"));
        let _ = std::fs::remove_dir_all(&root);
        let project = Project { root };
        let about = r#"{"format": "tickora-project 0", "name": "Test", "reading": "goes_on"}"#;
        project.write("tickora.json", about);
        for item in ["fuse", "coin"] {
            let mut about = Item::new(item, "meshes/flask.glb");
            (about.at_most, about.can_drop) = (9, true);
            project.write(&format!("items/{item}.item.json"), &about.write());
        }
        project.write("meters/air.meter.json", &air().write());
        project
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn with_the_hall(name: &str) -> Project {
        let project = Project::new(name);
        project.write("levels/hall.rhai", WHAT_HAPPENS);
        project.hall(&|_| {});
        project
    }

    fn hall(&self, change: Change) {
        let things = [DOOR, KEY, FUSE, LETTER, LID, ONCE, EACH_TIME];
        let mut objects = furnished(&things);
        change(&mut objects);
        let on = r#"{"when": "started", "run": "begins"}"#;
        self.write(HALL, &level(on, &objects));
    }

    fn open(&self) -> Cellar {
        let place = Place {
            project: Some(&self.root),
            start: None,
        };
        Cellar::at(SEED, place).unwrap_or_else(|error| panic!("{error}"))
    }

    fn opened(&self, save: &Save) -> Opened<Cellar> {
        Runner::open(self.open(), save).unwrap_or_else(|error| panic!("{error}"))
    }
}

fn save(runner: &Runner<Cellar>, log: &InputLog<Command>) -> Save {
    let origin = Origin {
        game: Window::NAME,
        start: None,
        seed: SEED,
    };
    let bytes = runner.save(origin, log).unwrap().to_bytes().unwrap();
    Save::from_bytes(&bytes).unwrap()
}

fn after_the_door(project: &Project) -> Save {
    let mut runner = Runner::new(project.open(), SEED);
    let mut log = InputLog::new();
    log.push(10, Command::Use);
    log.push(20, Command::Use);
    runner.run(&log, 200);
    let cellar = runner.sim();
    assert_eq!(state::<KeyState>(cellar, "key-a"), Some(KeyState::Gone));
    assert!(state::<DoorState>(cellar, "door-a").unwrap().opening);
    assert_eq!(cellar.player::<Pack>().count_of("fuse"), 2);
    assert_eq!(cellar.player::<Pack>().count_of("coin"), 2);
    save(&runner, &log)
}

fn state<T: Component + Clone>(cellar: &Cellar, id: &str) -> Option<T> {
    let world = cellar.what_there_is();
    let placed = world.query::<Placed>().into_iter();
    let mut found = placed.filter(|(_, placed)| placed.id == id);
    world.get::<T>(found.next()?.0).cloned()
}

fn told(loaded: &Loaded) -> &[String] {
    match loaded {
        Loaded::WithProgress { told, .. } => told,
        other => panic!("{other:?}"),
    }
}

fn moves_a_crate(objects: &mut Vec<String>) {
    let crates = r#"{"id": "mesh-crates", "kind": "mesh", "at": [900, 100, 0], "set": {"mesh": "meshes/crates.glb"}}"#;
    objects.push(crates.to_string());
    objects.push(LAMP.to_string());
}

fn without(id: &str) -> impl Fn(&mut Vec<String>) {
    let id = format!(r#""id": "{id}""#);
    move |objects| objects.retain(|object| !object.contains(&id))
}

fn is_as_he_left_it(cellar: &Cellar) {
    let pack = cellar.player::<Pack>();
    assert_eq!((pack.count_of("fuse"), pack.count_of("coin")), (2, 2));
    assert_eq!(state::<ItemState>(cellar, "item-a").unwrap().left, 0);
    assert_eq!(state::<KeyState>(cellar, "key-a"), Some(KeyState::Gone));
    let door = state::<DoorState>(cellar, "door-a").unwrap();
    assert!(!door.locked && door.opening, "{door:?}");
    assert!(state::<NoteState>(cellar, "note-a").unwrap().read);
    assert!(state::<HungState>(cellar, "lid-a").unwrap().open);
    let journal = cellar.player::<Journal>();
    assert_eq!(journal.pages().len(), 1);
}

#[test]
fn an_unchanged_level_loads_exactly() {
    let project = Project::with_the_hall("unchanged");
    let save = after_the_door(&project);
    let opened = project.opened(&save);
    assert_eq!(opened.loaded, Loaded::Exactly);
    assert_eq!(opened.runner.state_hash(), save.state_hash);
}

#[test]
fn a_new_crate_and_a_new_lamp_leave_him_where_he_was_with_all_he_did() {
    let project = Project::with_the_hall("crate");
    let save = after_the_door(&project);
    let before: Location = *project.opened(&save).runner.sim().player();
    project.hall(&moves_a_crate);
    let started = Instant::now();
    let Opened {
        mut runner,
        log,
        loaded,
    } = project.opened(&save);
    println!("with the progress laid over: {:?}", started.elapsed());
    let progress = save.parts.clone().take::<Parts>(PROGRESS).unwrap();
    let whole = save.to_bytes().unwrap().len();
    let mut without = save.clone();
    without.parts.forget(PROGRESS);
    let without = without.to_bytes().unwrap().len();
    println!("the save: {whole} bytes, {without} without its progress");
    assert!(progress.names().count() > 5);
    assert!(told(&loaded).is_empty(), "{loaded:?}");
    let feet: Location = *runner.sim().player();
    assert!(distance(before, feet) < Fx::ONE, "{before:?} {feet:?}");
    is_as_he_left_it(runner.sim());
    assert!(state::<tickora_objects::LampState>(runner.sim(), "point_light-new").is_some());
    runner.run(&log, 300);
    is_as_he_left_it(runner.sim());
    assert_eq!(runner.sim().outcome(), Outcome::Playing);
}

#[test]
fn what_is_gone_is_left_out_with_a_line_and_the_rest_is_kept() {
    let project = Project::with_the_hall("gone");
    let save = after_the_door(&project);
    project.hall(&without("lid-a"));
    let opened = project.opened(&save);
    let told = told(&opened.loaded);
    assert!(told.len() == 1 && told[0].contains("lid-a"), "{told:?}");
    let pack = opened.runner.sim().player::<Pack>();
    assert_eq!(pack.count_of("fuse"), 2);
}

#[test]
fn a_door_that_was_moved_is_open_where_it_is_now() {
    let project = Project::with_the_hall("moved_door");
    let save = after_the_door(&project);
    project.hall(&|objects| {
        for object in objects.iter_mut() {
            *object = object.replace("[200, 100, 0]", "[210, 100, 0]");
        }
    });
    let opened = project.opened(&save);
    assert!(told(&opened.loaded).is_empty());
    is_as_he_left_it(opened.runner.sim());
}

#[test]
fn who_is_caught_stays_caught() {
    let project = Project::with_the_hall("caught");
    project.write(
        "levels/hall.rhai",
        &WHAT_HAPPENS.replace("object(\"Key\").take();", "level().lose();"),
    );
    let mut runner = Runner::new(project.open(), SEED);
    runner.run(&InputLog::new(), 60);
    assert_eq!(runner.sim().outcome(), Outcome::Caught);
    let save = save(&runner, &InputLog::new());
    project.hall(&moves_a_crate);
    let mut opened = project.opened(&save);
    opened.runner.run(&opened.log, 60);
    assert_eq!(opened.runner.sim().outcome(), Outcome::Caught);
}

#[test]
fn a_wall_where_he_stood_moves_him_to_a_place_with_room() {
    let project = Project::with_the_hall("wall");
    let save = after_the_door(&project);
    project.hall(&|objects| {
        let crates = r#"{"id": "mesh-crates", "kind": "mesh", "at": [100, 100, 0], "set": {"mesh": "meshes/crates.glb"}}"#;
        objects.push(crates.to_string());
        for object in objects.iter_mut() {
            if object.contains("\"start-a\"") {
                *object = object.replace("[100, 100, 0]", "[500, 100, 0]");
            }
        }
    });
    let mut opened = project.opened(&save);
    let cellar = opened.runner.sim();
    let feet: Location = *cellar.player();
    let person = tuning::person();
    let stands = person.stand(cellar.physics(), feet).expect("he has room");
    assert_eq!((stands.x, stands.y), (feet.x, feet.y));
    opened.runner.run(&opened.log, 120);
    let after: Location = *opened.runner.sim().player();
    assert!(
        distance(feet, after) < Fx::from_int(5),
        "{feet:?} {after:?}"
    );
}

fn creature(asleep: bool) -> String {
    format!(
        r#"{{"id": "creature-a", "kind": "creature", "at": [100, 100, 0], "set": {{"asleep": {asleep}}}}}"#
    )
}

#[test]
fn a_creature_that_begins_where_he_stood_sends_him_to_a_place_he_knows() {
    let project = Project::new("creature");
    let candle =
        r#"{"id": "save_place-a", "kind": "save_place", "name": "Candle", "at": [900, 100, 150]}"#;
    let hall = |more: &[&str]| project.write(HALL, &level("", &furnished(more)));
    hall(&[candle]);
    let mut runner = Runner::new(project.open(), SEED);
    let mut log = InputLog::new();
    let go = |forward| Command::Move { forward, right: 0 };
    log.push(1, go(1));
    let mut used = false;
    for _ in 0..1_500 {
        let prompt = runner.sim().prompt();
        if !used && prompt.is_some_and(|prompt| prompt.text == "save the game") {
            used = true;
            log.push(runner.tick(), Command::Use);
            let turns = Command::Look {
                yaw: 18_000,
                pitch: 0,
            };
            log.push(runner.tick(), turns);
        }
        runner.step(&log);
        if used && runner.sim().player::<Location>().x < Fx::from_int(120) {
            break;
        }
    }
    let place = state::<SavePlaceState>(runner.sim(), "save_place-a").unwrap();
    assert_eq!(place.times_used, 1);
    let old = save(&runner, &log);
    hall(&[candle, &creature(false)]);
    let opened = project.opened(&old);
    let cellar = opened.runner.sim();
    let begins = state::<CreatureState>(cellar, "creature-a").unwrap().at;
    let feet: Location = *cellar.player();
    assert!(distance(begins, feet) >= Fx::from_int(400), "{feet:?}");
    let place = state::<SavePlaceState>(cellar, "save_place-a").unwrap();
    assert_eq!(place.times_used, 1);
    hall(&[candle, &creature(true)]);
    let opened = project.opened(&old);
    let feet: Location = *opened.runner.sim().player();
    assert!(feet.x < Fx::from_int(130), "{feet:?}");
}

fn exit(into: &str) -> String {
    format!(
        r#"{{"id": "exit-a", "kind": "exit", "name": "Way", "at": [900, 100, 100], "set": {{"leads_to": "{into}"}}}}"#
    )
}

fn two_levels(name: &str) -> Project {
    let project = Project::new(name);
    let on = |event: &str| format!(r#"{{"when": "{event}", "run": "{event}"}}"#);
    let hall = furnished(&[&exit(YARD)]);
    project.write(HALL, &level(&on("started"), &hall));
    let yard = furnished(&[&exit(HALL), FUSE, LETTER]);
    project.write(YARD, &level(&on("entered"), &yard));
    let hall = "fn started(me, who) { after(0.5, \"goes\"); }\nfn goes(me, who) { object(\"Way\").leave(); }";
    project.write("levels/hall.rhai", hall);
    let yard = "fn entered(me, who) { set(\"in\", get(\"in\", 0) + 1); object(\"Fuse\").take(); object(\"Letter\").show(); }\nfn goes(me, who) { object(\"Way\").leave(); }";
    project.write("levels/yard.rhai", yard);
    project
}

fn in_the_yard(project: &Project) -> (Runner<Cellar>, Save) {
    let mut runner = Runner::new(project.open(), SEED);
    let log = InputLog::new();
    runner.run(&log, 120);
    assert_eq!(runner.sim().plan().file().as_str(), YARD);
    let save = save(&runner, &log);
    (runner, save)
}

#[test]
fn who_was_in_a_level_that_is_gone_starts_the_first_one_with_his_things() {
    let project = two_levels("level_gone");
    let (_, save) = in_the_yard(&project);
    std::fs::remove_file(project.root.join(YARD)).unwrap();
    project.write(HALL, &level("", &furnished(&[LAMP])));
    let opened = project.opened(&save);
    let cellar = opened.runner.sim();
    assert_eq!(cellar.plan().file().as_str(), HALL);
    assert_eq!(*cellar.player::<Location>(), cellar.plan().start);
    assert_eq!(cellar.player::<Pack>().count_of("fuse"), 2);
    let told = told(&opened.loaded);
    assert!(told.iter().any(|line| line.contains(YARD)), "{told:?}");
}

#[test]
fn a_level_put_away_keeps_its_progress_through_two_updates() {
    let project = two_levels("put_away");
    let (_, save) = in_the_yard(&project);
    let hall = |more: &str| {
        let on = r#"{"when": "entered", "run": "nothing"}"#;
        let objects = furnished(&[&exit(YARD), more]);
        project.write(HALL, &level(on, &objects));
        project.write("levels/hall.rhai", "fn nothing(me, who) { }");
    };
    hall(LAMP);
    let opened = project.opened(&save);
    let cellar = opened.runner.sim();
    assert_eq!(cellar.plan().file().as_str(), YARD);
    assert!(cellar.shelf().has_been_in(HALL));
    let again = self::save(&opened.runner, &opened.log);
    assert_eq!(project.opened(&again).loaded, Loaded::Exactly);
    let yard = furnished(&[&exit(HALL), FUSE, LETTER, LAMP]);
    let on = r#"{"when": "entered", "run": "entered"}"#;
    project.write(YARD, &level(on, &yard));
    let opened = project.opened(&again);
    let cellar = opened.runner.sim();
    assert_eq!(cellar.player::<Pack>().count_of("fuse"), 2);
    assert!(cellar.shelf().has_been_in(HALL));
    assert_eq!(state::<ItemState>(cellar, "item-a").unwrap().left, 0);
}

#[test]
fn an_item_on_the_floor_stays_there_and_is_not_doubled() {
    let project = Project::with_the_hall("dropped");
    let mut runner = Runner::new(project.open(), SEED);
    let mut log = InputLog::new();
    log.push(10, Command::Use);
    log.push(20, Command::Drop(0));
    runner.run(&log, 60);
    let all = |cellar: &Cellar| {
        let pack = cellar.player::<Pack>();
        let objects = cellar.things().objects();
        let dropped = objects.dropped().iter().map(|one| one.item.clone());
        let dropped: Vec<String> = dropped.collect();
        (pack.count_of("fuse"), pack.count_of("coin"), dropped)
    };
    let before = all(runner.sim());
    assert_eq!(before.2.len(), 1);
    let forward = Location::new(Fx::ONE, Fx::ZERO, Fx::ZERO);
    let there = place_to_drop(runner.sim().physics(), *runner.sim().player(), forward);
    let save = save(&runner, &log);
    project.hall(&moves_a_crate);
    let opened = project.opened(&save);
    assert_eq!(all(opened.runner.sim()), before);
    let at = opened.runner.sim().things().objects().dropped()[0].at;
    assert!(distance(at, there) < Fx::from_int(3), "{at:?} {there:?}");
}

#[test]
fn a_meter_keeps_its_value_inside_its_new_ends_and_a_new_one_begins() {
    let project = Project::with_the_hall("meters");
    let save = after_the_door(&project);
    let mut less = air();
    less.to = Hundredths::whole(40);
    less.starts_at = Hundredths::whole(10);
    less.marks.clear();
    project.write("meters/air.meter.json", &less.write());
    project.write("meters/calm.meter.json", &Meter::new("Calm").write());
    let opened = project.opened(&save);
    assert!(told(&opened.loaded).is_empty());
    let meters = opened.runner.sim().player::<MeterStates>();
    let value = |name: &str| meters.get(name).unwrap().value();
    assert_eq!(value("air"), Hundredths::whole(40));
    assert_eq!(value("calm"), Meter::new("Calm").starts_at);
}

#[test]
fn a_record_with_only_the_oldest_parts_is_read_and_a_newer_one_is_refused() {
    let project = Project::with_the_hall("oldest");
    let mut save = after_the_door(&project);
    let with = |save: &mut Save, version: u32| {
        let mut oldest = Parts::default();
        let nothing: std::collections::BTreeMap<String, String> = Default::default();
        oldest.put("version", &version).unwrap();
        oldest.put("here", &HALL).unwrap();
        oldest.put("him", &nothing).unwrap();
        oldest.put("levels", &nothing).unwrap();
        save.parts = Parts::default();
        save.parts.put_packed(PROGRESS, &oldest).unwrap();
    };
    with(&mut save, 1);
    let opened = project.opened(&save);
    assert_eq!(opened.runner.sim().player::<Pack>().rows(), []);
    with(&mut save, 2);
    let refused = Runner::open(project.open(), &save).err().unwrap();
    assert!(refused.to_string().contains("newer version"), "{refused}");
}

#[test]
fn the_window_tells_him_once_that_his_progress_was_kept() {
    let project = Project::with_the_hall("window");
    let save = after_the_door(&project);
    let data = project.root.join("data");
    Saves::new(&data, Window::NAME)
        .write(BY_HAND, &save)
        .unwrap();
    let options = Options {
        data: Some(data),
        project: Some(project.root.clone()),
        skip_menu: true,
        ..Options::default()
    };
    let loads = || {
        let mut game = Window::new(SEED, &options);
        game.focus(true);
        run(&mut game, 5);
        for code in [
            KeyCode::Escape,
            KeyCode::ArrowDown,
            KeyCode::Enter,
            KeyCode::Enter,
        ] {
            press(&mut game, code);
        }
        run(&mut game, 2);
        assert!(game.stage().ticks() >= 200, "{:?}", game.said());
        game.said().map(str::to_string)
    };
    assert_eq!(loads(), None);
    project.hall(&moves_a_crate);
    assert_eq!(loads().as_deref(), Some(PROGRESS_KEPT));
}

fn run(game: &mut Window, frames: u32) {
    for _ in 0..frames {
        advance(game, std::time::Duration::from_millis(17), |_, _| {});
    }
}

fn press(game: &mut Window, code: KeyCode) {
    for pressed in [true, false] {
        game.key(KeyInput {
            code,
            pressed,
            repeat: false,
            synthetic: false,
        });
    }
}

#[test]
#[ignore = "writes the stored save anew, which should only happen when it is first made"]
fn the_stored_save_is_written() {
    let project = Project::with_the_hall("stored_anew");
    let bytes = after_the_door(&project).to_bytes().unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(STORED);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

#[test]
fn the_save_stored_with_the_first_progress_still_opens() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(STORED);
    let mut save = Save::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    let project = Project::with_the_hall("stored");
    is_as_he_left_it(project.opened(&save).runner.sim());
    project.hall(&moves_a_crate);
    is_as_he_left_it(project.opened(&save).runner.sim());
    let mut only_progress = Parts::default();
    let progress = save.parts.take::<Parts>(PROGRESS).unwrap();
    only_progress.put_packed(PROGRESS, &progress).unwrap();
    save.parts = only_progress;
    let opened = project.opened(&save);
    assert!(told(&opened.loaded).is_empty(), "{:?}", opened.loaded);
    is_as_he_left_it(opened.runner.sim());
}
