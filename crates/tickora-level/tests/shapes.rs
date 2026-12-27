use std::collections::{BTreeMap, BTreeSet};

use tickora_assets::{AssetSet, Embedded};
use tickora_level::{NOTHING_ADDED, Parts, Source};
use tickora_project::{Hundredths, Kinds, Level, Object, ObjectId, Value};
use tickora_render::Primitive;

const BRICK: &[u8] = br#"{"format": "tickora-material", "version": 0, "color": [0.8, 0.3, 0.2]}"#;
const PAINT: &[u8] = br#"{"format": "tickora-material", "version": 0, "color": [0.1, 0.5, 0.2]}"#;

fn assets() -> AssetSet {
    let source = Embedded {
        label: "assets",
        files: &[
            ("materials/brick.material.json", BRICK),
            ("materials/paint.material.json", PAINT),
        ],
    };
    AssetSet::load_what_works(&source)
}

fn shape(kinds: &Kinds, id: &str, at: [i16; 3], size: [i16; 3]) -> Object {
    let kind = id.split('-').next().unwrap();
    let mut object = Object::new(ObjectId::new(id).unwrap(), kind, at.map(Hundredths::whole));
    let size = Value::Vector(size.map(Hundredths::whole));
    object.set(kinds, "size", size).unwrap();
    object
}

fn wears(object: &mut Object, kinds: &Kinds, name: &str, picture: i16) {
    let file = Value::Text(format!("materials/{name}.material.json"));
    object.set(kinds, "material", file).unwrap();
    let picture = Value::Fixed(Hundredths::whole(picture));
    object.set(kinds, "picture_size", picture).unwrap();
}

fn parts(kinds: &Kinds, assets: &AssetSet, objects: Vec<Object>) -> Parts {
    let mut level = Level::new("Room");
    for object in objects {
        level.insert(kinds, object).unwrap();
    }
    let source = Source {
        level: &level,
        kinds,
        assets,
        hidden: &BTreeSet::new(),
        added: &NOTHING_ADDED,
    };
    source.parts()
}

fn centimetres_for_one_picture(part: &Primitive) -> Vec<f64> {
    let wide = |at: [f32; 3]| at.map(f64::from);
    let mut found = Vec::new();
    for corners in part.indices.chunks_exact(3) {
        for (from, to) in [(0, 1), (1, 2), (2, 0)] {
            let [from, to] = [from, to].map(|at| corners[at] as usize);
            let [a, b] = [from, to].map(|at| wide(part.positions[at]));
            let long = (0..3).map(|k| (b[k] - a[k]).powi(2)).sum::<f64>().sqrt();
            let [u, v] = [0, 1].map(|k| f64::from(part.uvs[to][k] - part.uvs[from][k]));
            found.push(long / u.hypot(v));
        }
    }
    found
}

#[test]
fn a_picture_keeps_its_size_however_large_the_shape_is() {
    let (kinds, assets) = (Kinds::engine(), assets());
    for kind in ["box_shape", "wedge_shape", "stair_shape", "cylinder_shape"] {
        for size in [[100, 100, 100], [900, 40, 300], [50, 700, 80]] {
            for picture in [100, 250] {
                let mut object = shape(&kinds, &format!("{kind}-a"), [130, -70, 20], size);
                object.turn[1] = Hundredths::whole(35);
                wears(&mut object, &kinds, "brick", picture);
                let parts = parts(&kinds, &assets, vec![object]);
                assert_eq!(parts.warnings, []);
                let [(_, instance)] = &parts.meshes[..] else {
                    panic!("one mesh");
                };
                let [part] = &instance.mesh.primitives[..] else {
                    panic!("one material");
                };
                assert_eq!(part.material, "brick");
                for found in centimetres_for_one_picture(part) {
                    let off = (found / f64::from(picture) - 1.0).abs();
                    assert!(off < 0.01, "{kind} {size:?}: {found} is not {picture}");
                }
            }
        }
    }
}

fn at_the_corner(parts: &Parts, wanted: [f64; 3], normal: [f32; 3]) -> [f64; 2] {
    for (_, instance) in &parts.meshes {
        for part in &instance.mesh.primitives {
            for at in 0..part.positions.len() {
                let near = (0..3).all(|k| {
                    let place = f64::from(part.positions[at][k]) + instance.location[k];
                    (place - wanted[k]).abs() < 1e-3
                });
                if near && part.normals[at] == normal {
                    return part.uvs[at].map(|uv| f64::from(uv).rem_euclid(1.0));
                }
            }
        }
    }
    panic!("no corner at {wanted:?}");
}

#[test]
fn the_picture_runs_on_from_one_wall_to_the_next_and_stays_when_a_wall_grows() {
    let (kinds, assets) = (Kinds::engine(), assets());
    let wall = |id: &str, at, size| {
        let mut wall = shape(&kinds, id, at, size);
        wears(&mut wall, &kinds, "brick", 170);
        wall
    };
    let one = wall("box_shape-a", [0, 0, 0], [20, 230, 250]);
    let next = wall("box_shape-b", [0, 215, 0], [20, 200, 250]);
    let side = [1.0, 0.0, 0.0];
    let corner = [10.0, 115.0, 250.0];
    let alone = |object| at_the_corner(&parts(&kinds, &assets, vec![object]), corner, side);
    let same = |one: [f64; 2], other: [f64; 2]| {
        let apart = |k: usize| {
            let apart = (one[k] - other[k]).abs();
            apart.min(1.0 - apart)
        };
        assert!(apart(0) < 1e-4 && apart(1) < 1e-4, "{one:?} {other:?}");
    };
    same(alone(one.clone()), alone(next));
    let longer = wall("box_shape-a", [0, 15, 0], [20, 200, 250]);
    same(alone(one), alone(longer));
}

#[test]
fn a_hole_shows_its_own_material_or_that_of_the_wall() {
    let (kinds, assets) = (Kinds::engine(), assets());
    let shown = |own: Option<&str>| {
        let mut wall = shape(&kinds, "box_shape-wall", [0, 0, 0], [20, 400, 250]);
        wears(&mut wall, &kinds, "brick", 100);
        let mut door = shape(&kinds, "box_shape-door", [0, 0, 0], [60, 90, 210]);
        door.set(&kinds, "hole", Value::Flag(true)).unwrap();
        if let Some(own) = own {
            wears(&mut door, &kinds, own, 100);
        }
        let parts = parts(&kinds, &assets, vec![wall, door]);
        assert_eq!(parts.warnings, []);
        assert_eq!(parts.without_mesh.len(), 1);
        let mesh = &parts.meshes[0].1.mesh;
        let count = |part: &Primitive| (part.material.clone(), part.indices.len() / 3);
        mesh.primitives
            .iter()
            .map(count)
            .collect::<BTreeMap<_, _>>()
    };
    let same = shown(None);
    assert_eq!(same.keys().collect::<Vec<_>>(), ["brick"]);
    let painted = shown(Some("paint"));
    assert_eq!(painted.keys().collect::<Vec<_>>(), ["brick", "paint"]);
    assert_eq!(painted.values().sum::<usize>(), same["brick"]);
}

#[test]
fn a_missing_material_and_a_shape_cut_away_whole_say_so() {
    let (kinds, assets) = (Kinds::engine(), assets());
    let mut wall = shape(&kinds, "box_shape-wall", [0, 0, 0], [20, 400, 250]);
    wears(&mut wall, &kinds, "gone", 100);
    let lost = shape(&kinds, "box_shape-lost", [500, 0, 10], [20, 20, 20]);
    let mut hole = shape(&kinds, "box_shape-hole", [500, 0, 0], [50, 50, 50]);
    hole.set(&kinds, "hole", Value::Flag(true)).unwrap();
    let parts = parts(&kinds, &assets, vec![wall, lost, hole]);
    let said: Vec<String> = parts.warnings.iter().map(ToString::to_string).collect();
    assert_eq!(
        said,
        [
            "box_shape-lost: is cut away whole by the holes in it, so nothing is left of it",
            "box_shape-wall: is drawn without its material: materials/gone.material.json is not there",
        ]
    );
    assert_eq!(parts.meshes.len(), 1);
}
