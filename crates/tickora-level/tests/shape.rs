use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::LazyLock;

use tickora_assets::AssetSet;
use tickora_level::{Source, corners};
use tickora_project::{Hundredths, Kinds, Level, Object, ObjectId, Value};

static KINDS: LazyLock<Kinds> = LazyLock::new(Kinds::engine);
static NOTHING: BTreeSet<ObjectId> = BTreeSet::new();
static ASSETS: LazyLock<AssetSet> = LazyLock::new(|| {
    let starter = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../templates/starter/assets");
    AssetSet::from_folder(starter).unwrap()
});

fn id(text: &str) -> ObjectId {
    ObjectId::new(text).unwrap()
}

fn object(name: &str, at: [i16; 3]) -> Object {
    let kind = name.split('-').next().unwrap();
    Object::new(id(name), kind, at.map(Hundredths::whole))
}

fn mesh(name: &str, file: &str, at: [i16; 3]) -> Object {
    let mut mesh = object(name, at);
    let file = Value::Text(format!("meshes/{file}.glb"));
    mesh.set(&KINDS, "mesh", file).unwrap();
    mesh
}

fn level(objects: impl IntoIterator<Item = Object>) -> Level {
    let mut level = Level::new("Test");
    for object in objects {
        level.insert(&KINDS, object).unwrap();
    }
    level
}

fn source(level: &Level) -> Source<'_> {
    Source {
        level,
        kinds: &KINDS,
        assets: &ASSETS,
        hidden: &NOTHING,
    }
}

fn near(found: Option<f64>, wanted: f64) {
    let found = found.unwrap();
    assert!((found - wanted).abs() < 0.01, "{found} is not {wanted}");
}

#[test]
fn an_object_falls_to_the_highest_surface_below_it() {
    let crates = mesh("mesh-crts", "crates", [0, 0, 0]);
    let alone = level([crates.clone()]);
    let (low, high) = source(&alone).extent(&id("mesh-crts")).unwrap();
    assert!(high[2] > 20.0 && low[2].abs() < 2.0, "{low:?} {high:?}");
    let floor = mesh("mesh-flr1", "floor", [0, 0, 0]);
    let floor_top = {
        let alone = level([floor.clone()]);
        source(&alone).extent(&id("mesh-flr1")).unwrap().1[2]
    };
    let room = level([
        floor,
        crates,
        mesh("mesh-high", "flask", [90, 90, 300]),
        object("point_light-lamp", [90, -90, 150]),
        object("point_light-away", [5000, 0, 150]),
    ]);
    let room = source(&room);
    let (bottom, _) = room.extent(&id("mesh-high")).unwrap();
    near(room.fall(&id("mesh-high")), bottom[2] - floor_top);
    near(room.fall(&id("point_light-lamp")), 150.0 - floor_top);
    assert_eq!(room.fall(&id("point_light-away")), None);
    assert_eq!(room.fall(&id("mesh-gone")), None);
}

#[test]
fn an_object_sunk_into_the_floor_comes_up_and_one_at_rest_stays() {
    let floor = mesh("mesh-flr1", "floor", [0, 0, 0]);
    for start in [-20, 40] {
        let mut barrels = mesh("mesh-brls", "barrels", [0, 0, start]);
        let sunk = level([floor.clone(), barrels.clone()]);
        let fall = source(&sunk).fall(&id("mesh-brls")).unwrap();
        assert_eq!(fall < 0.0, start < 0, "{fall}");
        barrels.at[2] = Hundredths::nearest(f64::from(start) - fall).unwrap();
        let rested = level([floor.clone(), barrels]);
        near(source(&rested).fall(&id("mesh-brls")), 0.0);
    }
}

#[test]
fn a_hidden_floor_holds_nothing() {
    let room = level([
        mesh("mesh-flr1", "floor", [0, 0, 0]),
        mesh("mesh-high", "flask", [0, 0, 300]),
    ]);
    let hidden = BTreeSet::from([id("mesh-flr1")]);
    let hiding = Source {
        hidden: &hidden,
        ..source(&room)
    };
    assert_eq!(hiding.fall(&id("mesh-high")), None);
}

#[test]
fn the_corners_of_an_area_turn_with_it() {
    let mut area = object("area-door", [100, 0, 50]);
    let size = [200, 100, 60].map(Hundredths::whole);
    area.set(&KINDS, "size", Value::Vector(size)).unwrap();
    area.turn[1] = Hundredths::whole(90);
    let room = level([area.clone()]);
    let (low, high) = source(&room).extent(&id("area-door")).unwrap();
    for (found, wanted) in [(low, [50.0, -100.0, 20.0]), (high, [150.0, 100.0, 80.0])] {
        for axis in 0..3 {
            assert!((found[axis] - wanted[axis]).abs() < 1e-9, "{found:?}");
        }
    }
    assert!(corners(&area, source(&room)).is_some());
    let lamp = object("point_light-lamp", [0, 0, 0]);
    assert_eq!(corners(&lamp, source(&room)), None);
}
