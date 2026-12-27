use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tickora_core::hash::StateHasher;
use tickora_level::{BakedLight, Baking, ProjectAssets};
use tickora_project::{Hundredths, Kinds, Level, Object, ObjectId, Value};
use tickora_render::bake::Progress;

const CLAY: &str = r#"{"format": "tickora-material", "version": 0, "color": [0.7, 0.35, 0.2]}"#;
const LAMP: &str = "point_light-lamp";
const LIGHT: &str = "levels/room.light.tkp";
const DOWN: [f64; 3] = [0.0, 0.0, -1.0];

fn sized(id: &str, at: [i16; 3], size: [i16; 3], kinds: &Kinds) -> Object {
    let kind = id.split('-').next().unwrap();
    let mut object = Object::new(ObjectId::new(id).unwrap(), kind, at.map(Hundredths::whole));
    let size = Value::Vector(size.map(Hundredths::whole));
    object.set(kinds, "size", size).unwrap();
    object
}

fn room(kinds: &Kinds) -> Level {
    let mut level = Level::new("Room");
    let mut walls = vec![
        sized("box_shape-floor", [0, 0, -20], [840, 840, 20], kinds),
        sized("box_shape-roof", [0, 0, 300], [840, 840, 20], kinds),
        sized("box_shape-north", [410, 0, 0], [20, 840, 300], kinds),
        sized("box_shape-south", [-410, 0, 0], [20, 840, 300], kinds),
        sized("box_shape-east", [0, 410, 0], [800, 20, 300], kinds),
        sized("box_shape-west", [0, -410, 0], [800, 20, 300], kinds),
    ];
    for wall in &mut walls {
        let clay = Value::Text("materials/clay.material.json".to_string());
        wall.set(kinds, "material", clay).unwrap();
    }
    let mut lamp = Object::new(
        ObjectId::new(LAMP).unwrap(),
        "point_light",
        [200, 0, 200].map(Hundredths::whole),
    );
    lamp.set(kinds, "intensity", Value::Real(4.0)).unwrap();
    let reach = Value::Fixed(Hundredths::whole(900));
    lamp.set(kinds, "attenuation_radius", reach).unwrap();
    let around = sized("light_box-room", [0, 0, 150], [800, 800, 300], kinds);
    for object in walls.into_iter().chain([lamp, around]) {
        level.insert(kinds, object).unwrap();
    }
    level
}

fn project(name: &str, level: &Level) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("levels")).unwrap();
    fs::create_dir_all(root.join("assets/materials")).unwrap();
    let about = r#"{"format": "tickora-project 0", "name": "Room"}"#;
    fs::write(root.join("tickora.json"), about).unwrap();
    fs::write(root.join("assets/materials/clay.material.json"), CLAY).unwrap();
    fs::write(root.join("levels/room.level.json"), level.write()).unwrap();
    root
}

fn assets(root: &Path) -> ProjectAssets {
    let mut assets = ProjectAssets::default();
    assets.refresh(root);
    assert_eq!(assets.problem(), None);
    assets
}

fn changed(level: &Level, kinds: &Kinds, id: &str, name: &str, value: Value) -> Level {
    let mut other = Level::new("Room");
    for object in level.objects() {
        let mut object = object.clone();
        if object.id().as_str() == id {
            object.set(kinds, name, value.clone()).unwrap();
        }
        other.insert(kinds, object).unwrap();
    }
    other
}

#[test]
fn a_room_of_simple_shapes_gives_the_same_file_on_every_computer_and_thread_count() {
    let kinds = Kinds::engine();
    let level = room(&kinds);
    let assets = assets(&project("same-light", &level));
    let baking = Baking::of(&level, &kinds, assets.set()).unwrap();
    assert_eq!((baking.boxes(), baking.lamps()), (1, 1));
    let one = baking.bake(1, &Progress::default()).unwrap();
    assert_eq!(baking.bake(5, &Progress::default()).unwrap(), one);
    assert_eq!(baking.is_of(&one), Ok(true));
    let mut hasher = StateHasher::new();
    hasher.write_bytes(&one);
    println!("{} bytes, hash {}", one.len(), hasher.finish());
    assert_eq!(
        (one.len(), hasher.finish()),
        (224, 2_108_888_594_406_578_274)
    );
}

#[test]
fn the_light_thrown_back_is_coloured_by_the_walls_and_goes_out_with_its_lamp() {
    let kinds = Kinds::engine();
    let level = room(&kinds);
    let assets = assets(&project("thrown-back", &level));
    let baking = Baking::of(&level, &kinds, assets.set()).unwrap();
    let light = BakedLight::read(&baking.bake(2, &Progress::default()).unwrap()).unwrap();
    let roof = |bright: f32| {
        let bounced = light.bounced([0.0; 3], |id| if id == LAMP { bright } else { 9.0 });
        assert_eq!(bounced.left_out, 0);
        bounced.indirect.light_at([399.0, 399.0, 299.0], DOWN)
    };
    let [red, green, blue] = roof(1.0);
    assert!(red > 0.05 && red > green * 1.8 && green > blue * 1.5);
    let half = roof(0.5);
    assert!((half[0] * 2.0 - red).abs() < 1e-4);
    assert_eq!(roof(0.0), [0.0; 3]);
    let outside = light.bounced([0.0; 3], |_| 1.0).indirect;
    assert_eq!(outside.light_at([0.0, 0.0, 330.0], DOWN), [0.0; 3]);
}

#[test]
fn only_what_the_light_depends_on_makes_it_old() {
    let kinds = Kinds::engine();
    let level = room(&kinds);
    let assets = assets(&project("old-light", &level));
    let hash = |level: &Level| {
        let baking = Baking::of(level, &kinds, assets.set()).unwrap();
        baking.hash().unwrap()
    };
    let same = hash(&level);
    let with = |id: &str, name: &str, value: Value| hash(&changed(&level, &kinds, id, name, value));
    assert_eq!(
        with(LAMP, "flicker", Value::Fixed(Hundredths::whole(40))),
        same
    );
    assert_eq!(with(LAMP, "lit", Value::Flag(false)), same);
    let wide = Value::Fixed(Hundredths::whole(90));
    assert_eq!(with("box_shape-floor", "picture_size", wide.clone()), same);
    for changed in [
        with(LAMP, "intensity", Value::Real(5.0)),
        with("light_box-room", "bevel", wide),
        with("box_shape-floor", "material", Value::Text(String::new())),
        with("box_shape-north", "hole", Value::Flag(true)),
    ] {
        assert_ne!(changed, same);
    }
}

#[test]
fn what_cannot_be_baked_says_why() {
    let kinds = Kinds::engine();
    let room = room(&kinds);
    let assets = assets(&project("no-light", &room));
    let says = |level: &Level| {
        let baking = Baking::of(level, &kinds, assets.set())?;
        baking.bake(2, &Progress::default()).map(drop)
    };
    let none = says(&Level::new("Empty")).unwrap_err();
    assert!(none.contains("no light box"), "{none}");
    let mut turned = Level::new("Room");
    let mut hall = sized("light_box-hall", [0, 0, 150], [800, 800, 300], &kinds);
    hall.name = "Hall".to_string();
    hall.turn[1] = Hundredths::whole(30);
    turned.insert(&kinds, hall).unwrap();
    let turned = says(&turned).unwrap_err();
    assert!(turned.starts_with("light_box \"Hall\""), "{turned}");
    let place = Value::Vector([0, 0, -160].map(Hundredths::whole));
    let buried = says(&changed(&room, &kinds, "light_box-room", "offset", place)).unwrap_err();
    assert!(buried.starts_with("light_box-room: more than"), "{buried}");
    let mut letters = room.clone();
    let mut tiles = Object::new(
        ObjectId::new("tiles-a").unwrap(),
        "tiles",
        [Hundredths::ZERO; 3],
    );
    let rows = Value::Lines(vec!["#".to_string()]);
    tiles.set(&kinds, "rows", rows).unwrap();
    letters.insert(&kinds, tiles).unwrap();
    let letters = says(&letters).unwrap_err();
    assert!(letters.contains("letters"), "{letters}");
}

fn command(root: &Path, words: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_bake_light"));
    command.args(words).arg(root).output().unwrap()
}

#[test]
fn the_command_bakes_a_project_and_says_when_its_light_is_old() {
    let kinds = Kinds::engine();
    let level = room(&kinds);
    let root = project("command", &level);
    let told = |words: &[&str]| {
        let output = command(&root, words);
        let text = [output.stdout, output.stderr].concat();
        (
            output.status.success(),
            String::from_utf8(text).unwrap().trim().to_string(),
        )
    };
    let (went, said) = told(&["--check"]);
    assert!(!went && said.contains("never baked"), "{said}");
    let (went, said) = told(&["--threads", "2"]);
    assert!(went && said.contains("1 light boxes, 1 lamps"), "{said}");
    let light = fs::read(root.join(LIGHT)).unwrap();
    let assets = assets(&root);
    let baking = Baking::of(&level, &kinds, assets.set()).unwrap();
    assert_eq!(baking.bake(1, &Progress::default()).unwrap(), light);
    let (went, said) = told(&["--check"]);
    assert!(went, "{said}");

    let brighter = changed(&level, &kinds, LAMP, "intensity", Value::Real(6.0));
    fs::write(root.join("levels/room.level.json"), brighter.write()).unwrap();
    let (went, said) = told(&["--check"]);
    assert!(!went);
    assert_eq!(
        said,
        "levels/room.light.tkp is older than the level. Bake the light again."
    );
    let (went, _) = told(&[]);
    assert!(went && told(&["--check"]).0);
    assert_ne!(fs::read(root.join(LIGHT)).unwrap(), light);
}
