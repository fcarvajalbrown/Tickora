use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock};

use tickora_assets::{AssetPath, AssetSet};
use tickora_level::{Lens, LevelView, NOTHING_ADDED, Source};
use tickora_project::{Kinds, Level};
use tickora_render::{
    AdapterChoice, DecalLook, Display, Image, Material, Mesh, Paints, PerspectiveCamera, Primitive,
    Renderer, Rotator, ViewMode,
};

const SIDE: u32 = 96;
const STEPS: usize = 12;

static KINDS: LazyLock<Kinds> = LazyLock::new(Kinds::engine);

fn wall() -> Mesh {
    let row = STEPS + 1;
    let share = |at: usize| at as f32 / STEPS as f32;
    let corners = || (0..row * row).map(|at| [share(at % row), share(at / row)]);
    Mesh {
        name: "wall".to_string(),
        primitives: vec![Primitive {
            material: "rock".to_string(),
            base_color: [1.0; 4],
            positions: corners()
                .map(|[u, v]| [0.0, (u - 0.5) * 200.0, (v - 0.5) * 400.0])
                .collect(),
            normals: vec![[-1.0, 0.0, 0.0]; row * row],
            uvs: corners().collect(),
            colors: Vec::new(),
            indices: (0..STEPS * STEPS)
                .map(|at| (at / STEPS * row + at % STEPS) as u32)
                .flat_map(|at| {
                    let up = at + row as u32;
                    [at, at + 1, up, at + 1, up + 1, up]
                })
                .collect(),
            normal_map: None,
        }],
    }
}

fn assets() -> AssetSet {
    let mut set = AssetSet::default();
    set.meshes.insert("wall".to_string(), Arc::new(wall()));
    let file = AssetPath::new("meshes/wall.glb").unwrap();
    set.mesh_files.insert(file, "wall".to_string());
    let look = DecalLook {
        paints: Paints::Darkens,
        opacity: 1.0,
        cells: [2, 2],
        bumps: 1.0,
    };
    set.decals.insert("marks/soot".to_string(), look);
    for name in ["marks/soot", "rock"] {
        set.materials.insert(name.to_string(), Material::MATTE);
    }
    set
}

const TWO_TILES: &str = r#"
    {"id": "mesh-aaaa", "kind": "mesh", "at": [200, -100, 0], "set": {"mesh": "meshes/wall.glb"}},
    {"id": "mesh-bbbb", "kind": "mesh", "at": [200, 100, 0], "set": {"mesh": "meshes/wall.glb"}},
    {"id": "point_light-aaaa", "kind": "point_light", "at": [0, 0, 0], "set": {"intensity": 3}}"#;

fn level(decal: &str) -> Level {
    let objects = match decal {
        "" => TWO_TILES.to_string(),
        decal => format!(
            r#"{TWO_TILES}, {{"id": "decal-aaaa", "kind": "decal", "name": "Soot", "at": [200, 0, 0], "turn": [90, 0, 0], "set": {{{decal}}}}}"#
        ),
    };
    let text =
        format!(r#"{{"format": "tickora-level 0", "name": "Wall", "objects": [{objects}]}}"#);
    Level::read(&KINDS, text.as_bytes()).unwrap()
}

fn view(level: &Level, assets: &AssetSet) -> LevelView {
    let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 80.0).unwrap();
    let source = Source {
        level,
        kinds: &KINDS,
        assets,
        hidden: &BTreeSet::new(),
        added: &NOTHING_ADDED,
    };
    LevelView::new(source, Lens::new(camera, SIDE, SIDE))
}

fn said(decal: &str) -> Vec<String> {
    let view = view(&level(decal), &assets());
    let warnings = view.warnings().iter();
    warnings.map(|warning| warning.reason.clone()).collect()
}

fn draw(view: &LevelView) -> Image {
    static RENDERER: LazyLock<Renderer> =
        LazyLock::new(|| Renderer::new(AdapterChoice::from_env().unwrap()).unwrap());
    let (scene, display) = (view.scene(), Display::default());
    RENDERER
        .render3(scene, &scene.camera, ViewMode::Lit, &display, SIDE, SIDE)
        .unwrap()
        .0
}

#[test]
fn a_stain_in_the_level_lies_on_both_tiles_it_touches() {
    let assets = assets();
    let bare = view(&level(""), &assets);
    let one = r#""material": "marks/soot", "size": [120, 80, 30], "color": [0, 0, 0], "cell": 3"#;
    let stained = view(&level(one), &assets);
    assert_eq!(stained.warnings(), []);
    let marked = |view: &LevelView| {
        let instances = view.scene().instances.iter();
        instances.map(|one| one.marks.is_some()).collect::<Vec<_>>()
    };
    assert_eq!(marked(&bare), [false, false]);
    assert_eq!(marked(&stained), [true, true]);
    let (bare, stained) = (draw(&bare), draw(&stained));
    let middle = SIDE / 2;
    for x in [middle - 12, middle - 1, middle, middle + 11] {
        assert_eq!(stained.pixel(x, middle)[..3], [0; 3], "{x}");
    }
    assert_eq!(stained.pixel(middle, 8), bare.pixel(middle, 8));
    assert_eq!(stained.pixel(8, middle), bare.pixel(8, middle));
}

#[test]
fn the_same_stains_are_cut_only_once() {
    let assets = assets();
    let level = level(r#""material": "marks/soot""#);
    let [one, other] = [view(&level, &assets), view(&level, &assets)].map(|view| {
        let marks = view.scene().instances[0].marks.clone();
        marks.unwrap()
    });
    assert!(Arc::ptr_eq(&one, &other));
}

#[test]
fn what_is_wrong_with_a_stain_is_said() {
    let expected = BTreeMap::from([
        (r#""order": 1"#, "is not drawn: it has no material yet"),
        (
            r#""material": "marks/sot""#,
            r#"is not drawn: no material is called "marks/sot""#,
        ),
        (
            r#""material": "rock""#,
            r#"is not drawn: the material "rock" is not a stain. Give it "drawn": "decal""#,
        ),
        (
            r#""material": "marks/soot", "cell": 4"#,
            r#"is not drawn: the sheet "marks/soot" has the cells 0 to 3, not 4"#,
        ),
        (
            r#""material": "marks/soot", "onto": ["wood"]"#,
            "reaches no surface. Move it closer or make its box deeper",
        ),
        (r#""material": "marks/soot", "onto": ["rock"]"#, ""),
    ]);
    for (decal, reason) in expected {
        assert_eq!(said(decal).join(" "), reason, "{decal}");
    }
}
