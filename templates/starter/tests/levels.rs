mod hall;

use std::sync::Arc;

use hall::hall;
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::game::Window;
use starter_game::level::{Plan, home, names, open};
use starter_game::look;
use tickora_app::{Game, Options, Place};
use tickora_audio::component::audio_rng;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::sim::Runner;
use tickora_mcp::Playable;
use tickora_render::Scene3;

const ROOM: &str = "empty_room";
const MAP_OF_LETTERS: &str =
    r##"{"id": "tiles-a", "kind": "tiles", "at": [0, 0, 0], "set": {"rows": ["#S.ME#"]}}"##;

fn level(objects: &str) -> Result<Plan, String> {
    let text =
        format!(r#"{{"format": "tickora-level 0", "name": "Test", "objects": [{objects}]}}"#);
    Plan::read(text.as_bytes())
}

fn refusal(objects: &str) -> String {
    level(objects).err().expect("the level is refused")
}

fn floor(id: &str, at: [i32; 3]) -> String {
    format!(
        r#"{{"id": "{id}", "kind": "mesh", "at": {at:?}, "set": {{"mesh": "meshes/floor.glb"}}}}"#
    )
}

fn floor_without_a_shape(id: &str, at: [i32; 3]) -> String {
    floor(id, at).replace(".glb\"", ".glb\", \"collision\": \"none\"")
}

fn start(id: &str, x: i32, y: i32) -> String {
    format!(r#"{{"id": "{id}", "kind": "start", "at": [{x}, {y}, 0], "turn": [0, -90, 0]}}"#)
}

fn picture(cellar: &Cellar) -> Scene3 {
    look::scene(cellar, 0, look::eye(cellar))
}

fn walked(level: &str, ticks: u32, commands: &[Command]) -> Location {
    let mut runner = Runner::new(Cellar::at(1, Place::named(level)).unwrap(), 1);
    let mut log = InputLog::new();
    for command in commands {
        log.push(0, *command);
    }
    for _ in 0..ticks {
        runner.step(&log);
    }
    *runner.sim().player()
}

const AHEAD: Command = Command::Move {
    forward: 1,
    right: 0,
};

#[test]
fn every_level_opens_and_shows_all_it_holds() {
    let names = names(None);
    assert!(!names.is_empty());
    assert_eq!(Window::starts(None), names);
    for name in names {
        let cellar = Cellar::at(1, Place::named(&name)).unwrap_or_else(|error| panic!("{error}"));
        let warnings = &cellar.plan().parts().warnings;
        assert!(warnings.is_empty(), "{name}: {warnings:?}");
        assert!(!picture(&cellar).instances.is_empty(), "{name}");
        let options = Options {
            start: Some(name.clone()),
            ..Options::default()
        };
        let window = Window::new(1, &options);
        assert_eq!(window.stage().start(), Some(name.as_str()));
        assert!(Window::level(Place::named(&name)).is_some());
    }
    assert!(Cellar::at(1, Place::named("attic")).is_err());
    assert_eq!(Window::level(Place::named("attic")), None);
}

#[test]
fn a_level_in_a_subfolder_is_listed_and_can_be_played() {
    let project = std::env::temp_dir().join(format!("starter-deep-{}", std::process::id()));
    let deep = project.join("levels/deep");
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::copy(home().join("tickora.json"), project.join("tickora.json")).unwrap();
    let room = home().join("levels/empty_room.level.json");
    std::fs::copy(room, deep.join("pit.level.json")).unwrap();
    assert_eq!(Window::starts(Some(&project)), ["deep/pit"]);
    let place = Place {
        project: Some(&project),
        start: Some("deep/pit"),
    };
    let same = open(Place::named(ROOM)).unwrap();
    assert_eq!(open(place).unwrap().level(), same.level());
    let words = ["--headless", "--ticks", "5", "--start", "deep/pit"];
    let words = words.map(str::to_string).into_iter();
    let folder = ["--project".to_string(), project.display().to_string()];
    assert_eq!(tickora_app::run_from::<Window>(words.chain(folder)), 0);
    std::fs::remove_dir_all(project).unwrap();
}

#[test]
fn a_game_with_no_level_named_starts_in_the_first_one() {
    let first = Cellar::start(1);
    let named = open(Place::named("cellar")).unwrap();
    assert_eq!(first.plan().level(), named.level());
    assert_eq!(
        Window::level(Place::default()),
        Window::level(Place::named("cellar"))
    );
    assert_ne!(
        Window::level(Place::default()),
        Window::level(Place::named(ROOM))
    );
}

#[test]
fn the_player_walks_in_the_empty_room_and_its_walls_stop_him() {
    let from = walked(ROOM, 0, &[]);
    let near = walked(ROOM, 30, &[AHEAD]);
    let is_about = |value: Fx, cm: i32| (value - Fx::from_int(cm)).abs() <= Fx::ONE;
    assert!(is_about(near.x - from.x, 120), "{near:?}");
    assert!(is_about(near.y, from.y.floor_to_int() as i32), "{near:?}");
    let far = walked(ROOM, 600, &[AHEAD]);
    assert!(is_about(far.x, 800 - 30), "{far:?}");
    let sideways = Command::Look {
        yaw: 9_000,
        pitch: 0,
    };
    let right = walked(ROOM, 600, &[sideways, AHEAD]);
    let bulges = Fx::from_int(800 - 30 - 20)..=Fx::from_int(800 - 29);
    assert!(bulges.contains(&right.y), "{right:?}");
}

#[test]
fn nothing_hunts_and_nothing_ends_in_the_empty_room() {
    let cellar = Cellar::at(1, Place::named(ROOM)).unwrap();
    let objects = cellar.things().objects();
    assert_eq!(objects.creatures(cellar.what_there_is()).count(), 0);
    assert_eq!(cellar.prompt(), None);
    let options = |start: &str| Options {
        start: Some(start.to_string()),
        ..Options::default()
    };
    let opening = |start: &str| {
        let mut window = Window::new(1, &options(start));
        window.focus(true);
        window.tick();
        window.draw(640, 360).overlay.len()
    };
    assert_eq!(opening(ROOM), 0);
    assert!(opening("cellar") > 0);
}

#[test]
fn a_solid_floor_is_walked_on_where_it_is_seen_and_one_without_a_shape_is_named() {
    let ground = floor("mesh-a", [100, 100, 0]);
    let begin = start("start-a", 100, 100);
    let beside = floor("mesh-b", [90, -95, 15]);
    let plan = level(&format!("{ground}, {beside}, {begin}")).unwrap();
    assert_eq!(plan.warnings, []);
    assert_eq!(plan.facing, 27_000);
    let mut runner = Runner::new(Cellar::new(Arc::new(plan), audio_rng(1)), 1);
    let mut log = InputLog::new();
    let forward = Command::Move {
        forward: 1,
        right: 0,
    };
    log.push(0, forward);
    runner.run(&log, 45);
    let at: &Location = runner.sim().player();
    assert!(look::flat(at)[1] < -10.0, "{at:?}");
    assert_eq!(look::place(at)[2].round(), 15.0);

    let ghost = floor_without_a_shape("mesh-b", [300, 100, 0]);
    let plan = level(&format!("{ground}, {ghost}, {begin}")).unwrap();
    let warnings: Vec<String> = plan.warnings.iter().map(ToString::to_string).collect();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("mesh-b") && warnings[0].contains("collision"));
}

#[test]
fn a_level_that_cannot_be_played_is_refused_in_words() {
    let ground = floor("mesh-a", [100, 100, 0]);
    let begin = start("start-a", 100, 100);
    assert!(level(&format!("{ground}, {begin}")).is_ok());
    for (objects, words) in [
        (String::new(), "no start"),
        (begin.clone(), "no floor to walk on"),
        (
            format!(
                "{}, {begin}",
                floor_without_a_shape("mesh-a", [100, 100, 0])
            ),
            "may not be \"none\"",
        ),
        (
            format!("{ground}, {}", start("start-a", 260, 100)),
            "no floor under him",
        ),
        (
            format!("{ground}, {begin}, {}", start("start-b", 100, 100)),
            "start-b is one too many",
        ),
        (
            format!("{ground}, {begin}, {MAP_OF_LETTERS}"),
            "then delete this object",
        ),
    ] {
        let error = refusal(&objects);
        assert!(error.contains(words), "{words}: {error}");
    }
}

#[test]
fn a_lamp_of_the_level_is_drawn_where_it_hangs() {
    let cellar = Cellar::start(1);
    let objects = cellar.plan().level().objects();
    let lamps = objects.filter(|object| object.kind() == "spot_light");
    let lamps = lamps.map(|lamp| lamp.at.map(|part| part.to_f64()));
    let lamps: Vec<[f64; 3]> = lamps.collect();
    assert!(!lamps.is_empty());
    let drawn = picture(&cellar).spots;
    for lamp in lamps {
        assert!(drawn.iter().any(|spot| spot.location == lamp), "{lamp:?}");
    }
}

fn light(kind: &str, number: usize, x: usize, more: &str) -> String {
    format!(r#"{{"id": "{kind}-{number}", "kind": "{kind}", "at": [{x}, 100, 198]{more}}}"#)
}

fn cellar(objects: &str) -> Cellar {
    let plan = Arc::new(level(objects).unwrap_or_else(|error| panic!("{error}")));
    Cellar::new(plan, audio_rng(1))
}

#[test]
fn what_is_put_into_a_level_is_drawn_up_to_what_a_picture_can_hold() {
    let down = r#", "turn": [-90, 0, 0], "set": {"cast_shadows": true, "hangs": true}"#;
    let ahead = r#", "set": {"cast_shadows": true}"#;
    let mut objects = vec![
        floor("mesh-a", [100, 100, 0]),
        start("start-a", 100, 100),
        r#"{"id": "mesh-b", "kind": "mesh", "at": [150, 60, 0], "set": {"mesh": "meshes/crates.glb", "collision": "none"}}"#
            .to_string(),
    ];
    for number in 0..14 {
        let turn = if number == 0 { ahead } else { down };
        objects.push(light("spot_light", number, 100 + number * 10, turn));
        objects.push(light("point_light", number, 100 + number * 10, ""));
    }
    let cellar = cellar(&objects.join(","));
    let scene = picture(&cellar);
    let shadows = scene.spots.iter().filter(|spot| spot.cast_shadows).count();
    assert_eq!(
        (scene.spots.len(), scene.lights.len(), shadows),
        (13, 16, 3)
    );
    let farthest = |x: f64| x <= 210.0;
    assert!(
        scene.lights[1..]
            .iter()
            .all(|light| farthest(light.location[0]))
    );
    let bulbs = scene.instances.iter().filter(|mesh| mesh.color.is_some());
    assert_eq!(bulbs.count(), 11);
    let crates = scene
        .instances
        .iter()
        .filter(|mesh| mesh.location == [150.0, 60.0, 0.0]);
    assert_eq!(crates.count(), 1);
}

#[test]
fn a_bulb_hangs_where_it_is_told_to_and_an_older_level_says_what_to_do() {
    let with_a_light = |kind: &str, set: &str| {
        let more = format!(r#", "turn": [-90, 0, 0], "set": {{{set}}}"#);
        let ground = floor("mesh-a", [100, 100, 0]);
        let begin = start("start-a", 100, 100);
        cellar(&[ground, begin, light(kind, 1, 100, &more)].join(","))
    };
    let bulbs = |cellar: &Cellar| {
        let instances = picture(cellar).instances;
        let bulbs = instances.iter().filter(|mesh| mesh.color.is_some());
        bulbs.count()
    };
    for kind in ["point_light", "spot_light"] {
        let told = with_a_light(kind, r#""hangs": true, "wire_length": 40"#);
        assert_eq!((bulbs(&told), picture(&told).spots.len()), (1, 2));
        assert_eq!(told.plan().warnings, []);
        assert_eq!(bulbs(&with_a_light(kind, "")), 0, "{kind}");
        let out = with_a_light(kind, r#""hangs": true, "lit": false"#);
        assert_eq!((bulbs(&out), picture(&out).instances.len()), (0, 2));
    }
    let older = with_a_light("spot_light", "");
    let warnings = &older.plan().warnings;
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].reason.contains("tick \"hangs\""));
}

#[test]
fn the_creature_sees_a_player_with_no_lamp_only_near_a_light_of_the_level() {
    let seen = |more: &[String]| {
        let mut runner = Runner::new(cellar(&hall(more).join(",")), 1);
        let mut log = InputLog::new();
        log.push(0, Command::Lamp);
        (0..200).any(|_| {
            runner.step(&log);
            let there = runner.sim().things().objects();
            let mut creatures = there.creatures(runner.sim().what_there_is());
            let creature = creatures.next().unwrap();
            creature.at.y > Fx::from_int(700) && creature.is_hunting
        })
    };
    assert!(!seen(&[]));
    let lamp = r#"{"id": "point_light-a", "kind": "point_light", "at": [1000, 400, 180]}"#;
    assert!(seen(&[lamp.to_string()]));
}

#[test]
fn a_level_without_any_ambient_light_can_still_be_drawn() {
    let objects = format!(
        r#"{}, {}, {{"id": "spot_light-a", "kind": "spot_light", "at": [100, 100, 198], "turn": [-90, 0, 0], "set": {{"hangs": true}}}}"#,
        floor("mesh-a", [100, 100, 0]),
        start("start-a", 100, 100)
    );
    let colors = picture(&cellar(&objects)).instances;
    let colors = colors.iter().filter_map(|instance| instance.color);
    let parts: Vec<f32> = colors.flatten().collect();
    assert_eq!(parts.len(), 4);
    assert!(parts.iter().all(|part| part.is_finite()));
}

#[test]
fn a_kind_of_the_project_plays_as_the_kind_it_is_built_on() {
    let root = std::env::temp_dir().join(format!("tickora-starter-kinds-{}", std::process::id()));
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    let objects = [
        floor("mesh-a", [100, 100, 0]),
        start("start-a", 100, 100),
        r#"{"id": "door-a", "kind": "iron_door", "at": [900, 0, 0]}"#.to_string(),
        r#"{"id": "checkpoint-a", "kind": "shrine", "at": [220, 100, 0]}"#.to_string(),
    ];
    let objects = objects.join(",");
    write(
        "tickora.json",
        r#"{"format": "tickora-project 0", "name": "Mine"}"#,
    );
    write(
        "levels/hall.level.json",
        &format!(r#"{{"format": "tickora-level 0", "objects": [{objects}]}}"#),
    );
    write(
        "kinds/iron_door.kind.json",
        r#"{"format": "tickora-kind 0", "name": "iron_door", "from": "door", "set": {"model": "a.glb"}}"#,
    );
    let shrine = |size: u32| {
        write(
            "kinds/shrine.kind.json",
            &format!(
                r#"{{"format": "tickora-kind 0", "name": "shrine", "from": "checkpoint", "set": {{"size": [{size}, {size}, {size}]}}}}"#
            ),
        );
    };
    shrine(100);
    let place = Place {
        project: Some(&root),
        start: None,
    };
    let saves = || {
        let cellar = Cellar::at(1, place).unwrap();
        let mut runner = Runner::new(cellar, 1);
        runner.step(&InputLog::new());
        runner.sim().wanted_saves().len()
    };
    let small = open(place).unwrap();
    let print = starter_game::level::saved_with(place);
    let told: Vec<String> = small.warnings.iter().map(ToString::to_string).collect();
    assert_eq!(told, ["This level cannot be won. Place an exit."]);
    assert_eq!(saves(), 0);
    shrine(300);
    assert_eq!(saves(), 1);
    assert_ne!(starter_game::level::saved_with(place), print);
    write(
        "kinds/iron_door.kind.json",
        r#"{"format": "tickora-kind 0", "name": "iron_door", "from": "door"}"#,
    );
    let plan = open(place).unwrap();
    let said = &plan.warnings[0].reason;
    assert!(
        said.starts_with("kinds/iron_door.kind.json is not used"),
        "{said}"
    );
    assert_eq!(saves(), 1);
    assert!(starter_game::level::saved_with(place).is_some());
    let _ = std::fs::remove_dir_all(&root);
}
