use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::LazyLock;

use tickora_assets::AssetSet;
use tickora_level::view::SHADOWED_SPOTS;
use tickora_level::{Lens, LevelView, NOTHING_ADDED, Source, lamp_box};
use tickora_project::{Hundredths, Kind, Kinds, Level, Object, ObjectId, Type, Value};
use tickora_render::scene3::{MAX_LIGHTS, MAX_SPOTS};
use tickora_render::{
    AdapterChoice, Display, LampBox, PerspectiveCamera, Renderer, Rotator, Scene3, SpotLight,
    ViewMode,
};

const SIDE: u32 = 64;

static KINDS: LazyLock<Kinds> = LazyLock::new(Kinds::engine);

static ASSETS: LazyLock<AssetSet> = LazyLock::new(|| {
    let starter = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../templates/starter/assets");
    AssetSet::from_folder(starter).unwrap()
});

static RENDERER: LazyLock<Renderer> =
    LazyLock::new(|| Renderer::new(AdapterChoice::from_env().unwrap()).unwrap());

fn lens() -> Lens {
    let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
    Lens::new(camera, SIDE, SIDE)
}

fn view(level: &Level) -> LevelView {
    let source = Source {
        level,
        kinds: &KINDS,
        assets: &ASSETS,
        hidden: &BTreeSet::new(),
        added: &NOTHING_ADDED,
    };
    LevelView::new(source, lens())
}

fn object(kind: &str, name: &str, at: [i16; 3]) -> Object {
    let id = ObjectId::new(&format!("{kind}-{name}")).unwrap();
    Object::new(id, kind, at.map(Hundredths::whole))
}

fn mesh(name: &str, file: &str, at: [i16; 3]) -> Object {
    let mut mesh = object("mesh", name, at);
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

fn draw(scene: &Scene3) -> Result<(), String> {
    let display = Display::default();
    RENDERER
        .render3(scene, &scene.camera, ViewMode::Lit, &display, SIDE, SIDE)
        .map(|_| ())
}

fn extremes(kind: &Kind) -> Vec<(String, Value)> {
    let mut values = Vec::new();
    for setting in kind.settings() {
        let ends = match &setting.takes {
            Type::Flag => vec![Value::Flag(false), Value::Flag(true)],
            Type::Fixed { min, max } => vec![Value::Fixed(*min), Value::Fixed(*max)],
            Type::Real { min, max } => vec![Value::Real(*min), Value::Real(*max)],
            Type::Color => vec![
                Value::Color([0.0; 3]),
                Value::Color([f64::from(f32::MAX); 3]),
            ],
            Type::Choice(names) => names.iter().cloned().map(Value::Text).collect(),
            _ => Vec::new(),
        };
        values.extend(ends.into_iter().map(|value| (setting.name.clone(), value)));
    }
    values
}

#[test]
fn an_empty_level_is_the_renderer_s_own_empty_scene() {
    let mut scene = view(&Level::new("Empty")).scene().clone();
    scene.textures.clear();
    scene.materials.clear();
    assert_eq!(scene, Scene3::new(lens().camera));
}

#[test]
fn a_spot_light_without_settings_is_the_renderer_s_own_apart_from_its_reach() {
    let level = level([object("spot_light", "aaaa", [100, 0, 0])]);
    let own = SpotLight {
        attenuation_radius: 500.0,
        ..SpotLight::new([100.0, 0.0, 0.0], Rotator::default())
    };
    assert_eq!(view(&level).scene().spots, [own]);
}

#[test]
fn every_value_a_level_may_hold_can_be_drawn() {
    for (name, value) in extremes(KINDS.world()) {
        let mut level = level([mesh("aaaa", "crates", [300, 0, -70])]);
        level.set_world(&KINDS, &name, value.clone()).unwrap();
        level
            .set_world(&KINDS, "fog_density", Value::Real(0.5))
            .unwrap();
        level.set_world(&KINDS, &name, value.clone()).unwrap();
        draw(view(&level).scene()).unwrap_or_else(|e| panic!("{name} {value:?}: {e}"));
    }
    for kind in ["point_light", "spot_light"] {
        for (name, value) in extremes(KINDS.get(kind).unwrap()) {
            let mut light = object(kind, "aaaa", [20, 0, 0]);
            if kind == "spot_light" {
                let on = Value::Flag(true);
                light.set(&KINDS, "cast_shadows", on).unwrap();
            }
            if name.starts_with("box_") {
                light.set(&KINDS, "in_box", Value::Flag(true)).unwrap();
            }
            light.set(&KINDS, &name, value.clone()).unwrap();
            let level = level([light, mesh("aaaa", "crates", [300, 0, -70])]);
            draw(view(&level).scene()).unwrap_or_else(|e| panic!("{name} {value:?}: {e}"));
        }
    }
}

#[test]
fn what_cannot_be_drawn_is_named_and_a_lost_model_leaves_a_placeholder_to_click() {
    let text = r#"{
        "format": "tickora-level 0",
        "objects": [
            {"id": "ghost-aaaa", "kind": "ghost", "at": [300, -150, 0]},
            {"id": "mesh-lost", "kind": "mesh", "at": [300, 150, 0], "set": {"mesh": "meshes/lost.glb"}}
        ]
    }"#;
    let level = Level::read(&KINDS, text.as_bytes()).unwrap();
    let view = view(&level);
    let warnings: Vec<String> = view.warnings().iter().map(|w| w.to_string()).collect();
    assert_eq!(warnings.len(), 2);
    assert_eq!(
        warnings[0],
        "ghost-aaaa: is not drawn: the kind \"ghost\" is not known here"
    );
    assert!(warnings[1].starts_with("mesh-lost: "), "{warnings:?}");
    assert!(warnings[1].contains("meshes/lost.glb"), "{warnings:?}");
    assert!(warnings[1].contains("placeholder"), "{warnings:?}");
    let [ghost] = view.marks() else {
        panic!("{:?}", view.marks());
    };
    assert_eq!(view.object_at(ghost.centre).as_ref(), Some(&ghost.id));
    let [lost] = &view.scene().instances[..] else {
        panic!("the lost mesh is not drawn");
    };
    assert_eq!(lost.mesh, tickora_assets::placeholder());
    assert_eq!(lost.location, [300.0, 150.0, 0.0]);
    draw(view.scene()).unwrap();
}

#[test]
fn a_mesh_in_front_hides_a_mark_and_both_are_under_the_pixel() {
    let level = level([
        mesh("near", "crates", [300, 0, -70]),
        mesh("away", "crates", [600, 0, -70]),
        object("start", "back", [450, 0, 0]),
        object("start", "fore", [100, 0, 0]),
        object("start", "gone", [-100, 0, 0]),
    ]);
    let view = view(&level);
    let hits = view.under([32.0, 32.0]);
    let ids: Vec<String> = hits.iter().map(|hit| hit.id.to_string()).collect();
    assert_eq!(ids, ["start-fore", "mesh-near", "start-back", "mesh-away"]);
    assert!(hits.is_sorted_by(|a, b| a.depth <= b.depth));
    assert!((hits[1].point[0] - hits[1].depth).abs() < 1e-9);
}

#[test]
fn a_turned_and_scaled_mesh_is_met_where_it_is() {
    let mut wall = mesh("wall", "wall_a", [400, 100, -50]);
    wall.turn = [0, 90, 0].map(Hundredths::whole);
    let half = Value::Fixed(Hundredths::new(50).unwrap());
    wall.set(&KINDS, "scale", half).unwrap();
    let level = level([wall]);
    let view = view(&level);
    let beside = |y: f64| view.object_at([(y / 400.0 + 1.0) * 32.0, 32.0]);
    assert!(beside(100.0).is_some());
    assert!(beside(150.0).is_none());
    assert!(beside(0.0).is_none());
}

#[test]
fn a_lamp_box_lies_along_the_level_whatever_way_its_lamp_points() {
    let whole = |parts: [i16; 3]| Value::Vector(parts.map(Hundredths::whole));
    let mut lamp = object("spot_light", "aaaa", [100, 20, 200]);
    lamp.turn = [-90, 45, 0].map(Hundredths::whole);
    lamp.set(&KINDS, "box_size", whole([400, 300, 250]))
        .unwrap();
    lamp.set(&KINDS, "box_offset", whole([50, 0, -75])).unwrap();
    assert_eq!(lamp_box(&lamp, &KINDS), None);
    assert_eq!(view(&level([lamp.clone()])).scene().spots[0].kept_in, None);
    lamp.set(&KINDS, "in_box", Value::Flag(true)).unwrap();
    let wanted = LampBox::new([150.0, 20.0, 125.0], [400.0, 300.0, 250.0]);
    assert_eq!(lamp_box(&lamp, &KINDS), Some(wanted));
    let kept_in = view(&level([lamp])).scene().spots[0].kept_in;
    assert_eq!(kept_in, Some(wanted));
}

#[test]
fn a_lamp_whose_box_is_out_of_view_gives_its_place_to_another() {
    let mut objects = Vec::new();
    for number in 0..MAX_LIGHTS + 1 {
        let name = format!("p{number:02}");
        objects.push(object("point_light", &name, [300, 0, 0]));
    }
    let boxed = &mut objects[0];
    boxed.set(&KINDS, "in_box", Value::Flag(true)).unwrap();
    let behind = Value::Vector([-1_300, 0, 0].map(Hundredths::whole));
    boxed.set(&KINDS, "box_offset", behind).unwrap();
    let level = level(objects);
    let view = view(&level);
    assert_eq!(view.scene().lights.len(), MAX_LIGHTS);
    assert!(view.scene().lights.iter().all(|it| it.kept_in.is_none()));
    assert_eq!(view.warnings(), []);
}

#[test]
fn a_crowd_of_lights_keeps_the_nearest_and_says_so() {
    let count = 20;
    let mut objects = Vec::new();
    for number in 0..count {
        let far = 1_000 - 40 * number;
        objects.push(object("point_light", &format!("p{number:02}"), [far, 0, 0]));
        let mut spot = object("spot_light", &format!("s{number:02}"), [far, 0, 0]);
        spot.set(&KINDS, "cast_shadows", Value::Flag(true)).unwrap();
        objects.push(spot);
    }
    objects.push(object("point_light", "behind", [-600, 0, 0]));
    let level = level(objects);
    let view = view(&level);
    let scene = view.scene();
    assert_eq!(scene.lights.len(), MAX_LIGHTS);
    assert_eq!(scene.spots.len(), MAX_SPOTS);
    let places = |lights: Vec<[f64; 3]>| lights.iter().map(|at| at[0]).collect::<Vec<f64>>();
    let kept: Vec<f64> = (4..count).map(|n| f64::from(1_000 - 40 * n)).collect();
    assert_eq!(
        places(scene.lights.iter().map(|l| l.location).collect()),
        kept
    );
    let casting = scene.spots.iter().filter(|spot| spot.cast_shadows);
    let casting = places(casting.map(|spot| spot.location).collect());
    assert_eq!(casting, kept[kept.len() - SHADOWED_SPOTS..]);
    assert_eq!(view.warnings().len(), 3, "{:?}", view.warnings());
    draw(scene).unwrap();
}

#[test]
fn settings_that_contradict_each_other_are_left_out_with_a_warning() {
    let mut light = object("spot_light", "aaaa", [100, 0, 0]);
    light
        .set(&KINDS, "cast_shadows", Value::Flag(true))
        .unwrap();
    let near = Value::Fixed(Hundredths::whole(500));
    light.set(&KINDS, "near_plane", near).unwrap();
    let mut level = level([light]);
    let start = Value::Fixed(Hundredths::whole(2_000));
    level.set_world(&KINDS, "fog_start", start).unwrap();
    assert_eq!(view(&level).warnings().len(), 1);
    level
        .set_world(&KINDS, "fog_density", Value::Real(0.5))
        .unwrap();
    let view = view(&level);
    assert_eq!(view.warnings().len(), 2, "{:?}", view.warnings());
    assert!(!view.scene().spots[0].cast_shadows);
    draw(view.scene()).unwrap();
}

#[test]
fn the_nearest_surface_faces_the_eye_and_one_object_can_be_passed_over() {
    let view = view(&level([
        mesh("near", "crates", [300, 0, -70]),
        mesh("away", "crates", [600, 0, -70]),
        object("start", "fore", [100, 0, 0]),
    ]));
    let middle = [32.0, 32.0];
    let hits = view.under(middle);
    let near = view.surface_under(middle, None).unwrap();
    let away = view.surface_under(middle, Some(&hits[1].id)).unwrap();
    for (surface, hit) in [(near, &hits[1]), (away, &hits[2])] {
        assert_eq!((surface.depth, surface.point), (hit.depth, hit.point));
        let length: f64 = surface.normal.iter().map(|part| part * part).sum();
        assert!((length - 1.0).abs() < 1e-9 && surface.normal[0] < 0.0);
    }
    assert_eq!(view.surface_under([1.0, 1.0], None), None);
}

#[test]
fn a_surface_seen_from_inside_its_mesh_faces_the_eye_too() {
    let view = view(&level([mesh("slab", "floor", [0, 0, 5])]));
    let surface = view.surface_under([32.0, 32.0], None).unwrap();
    assert!((90.0..110.0).contains(&surface.depth), "{surface:?}");
    assert!(surface.normal[0] < -0.9, "{surface:?}");
}

#[test]
fn a_level_with_a_lamp_box_announces_it_even_with_the_lamp_out() {
    let mut lamp = object("point_light", "lamp", [-900, 0, 0]);
    lamp.set(&KINDS, "lit", Value::Flag(false)).unwrap();
    assert!(!view(&level([lamp.clone()])).scene().lamp_boxes_ahead);
    lamp.set(&KINDS, "in_box", Value::Flag(true)).unwrap();
    let boxed = level([lamp]);
    let boxed = view(&boxed);
    assert!(boxed.scene().lights.is_empty());
    assert!(boxed.scene().needs().lamp_boxes());
}
