use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::LazyLock;

use tickora_assets::AssetSet;
use tickora_level::{Hit, Lens, LevelView, NOTHING_ADDED, Source};
use tickora_project::{Kinds, Level, ObjectId, Value};
use tickora_render::{
    AdapterChoice, Display, Image, PerspectiveCamera, Renderer, Rotator, Scene3, ViewMode,
};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;
const CARD_ROUNDS_TO_PIXELS: f64 = 1.0 / 128.0;
const SOFT_EDGE_CM: f64 = 3.0;

static KINDS: LazyLock<Kinds> = LazyLock::new(Kinds::engine);

static ASSETS: LazyLock<AssetSet> = LazyLock::new(|| {
    let folder = here().join("../../templates/starter/assets");
    AssetSet::from_folder(folder).unwrap().with_normal_maps()
});

static RENDERER: LazyLock<Renderer> = LazyLock::new(renderer);

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn renderer() -> Renderer {
    Renderer::new(AdapterChoice::from_env().unwrap()).unwrap()
}

fn sample_text() -> String {
    std::fs::read_to_string(here().join("tests/sample.level.json")).unwrap()
}

fn sample() -> Level {
    Level::read(&KINDS, sample_text().as_bytes()).unwrap()
}

fn lens() -> Lens {
    let turn = Rotator::new(-16.0, -38.8, 0.0);
    let camera = PerspectiveCamera::new([-420.0, 330.0, 230.0], turn, 75.0).unwrap();
    Lens::new(camera, WIDTH, HEIGHT)
}

fn view(level: &Level, hidden: &[&ObjectId]) -> LevelView {
    let source = Source {
        level,
        kinds: &KINDS,
        assets: &ASSETS,
        hidden: &hidden.iter().map(|id| (*id).clone()).collect(),
        added: &NOTHING_ADDED,
    };
    LevelView::new(source, lens())
}

fn draw(renderer: &Renderer, scene: &Scene3) -> Image {
    let display = Display::default();
    renderer
        .render3(scene, &scene.camera, ViewMode::Lit, &display, WIDTH, HEIGHT)
        .unwrap()
        .0
}

fn changed(one: &Image, other: &Image) -> Vec<[u32; 2]> {
    let pairs = one.pixels.chunks(4).zip(other.pixels.chunks(4));
    (0..)
        .zip(pairs)
        .filter(|(_, (a, b))| a != b)
        .map(|(index, _)| [index % WIDTH, index / WIDTH])
        .collect()
}

fn middle_of([x, y]: [u32; 2]) -> [f64; 2] {
    [f64::from(x) + 0.5, f64::from(y) + 0.5]
}

fn first(view: &LevelView, pixel: [f64; 2]) -> Option<Hit> {
    let drawn = |hit: &Hit| view.marks().iter().all(|mark| mark.id != hit.id);
    view.under(pixel).into_iter().find(drawn)
}

fn drawn_at(view: &LevelView, pixel: [u32; 2], fits: impl Fn(&Hit) -> bool) -> bool {
    let [x, y] = middle_of(pixel);
    let steps = [0.0, -CARD_ROUNDS_TO_PIXELS, CARD_ROUNDS_TO_PIXELS];
    steps
        .into_iter()
        .flat_map(|down| steps.map(|right| [x + right, y + down]))
        .any(|at| first(view, at).is_some_and(|hit| fits(&hit)))
}

fn away(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

fn distance_to_line(point: [f64; 3], from: [f64; 3], to: [f64; 3]) -> f64 {
    let length = away(from, to).powi(2);
    let part = (0..3)
        .map(|i| (point[i] - from[i]) * (to[i] - from[i]))
        .sum::<f64>()
        / length;
    let part = part.clamp(0.0, 1.0);
    away(point, [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * part))
}

fn ball_around(view: &LevelView, level: &Level, id: &ObjectId) -> ([f64; 3], f64) {
    let mut meshes = level.objects().filter(|object| object.kind() == "mesh");
    let index = meshes.position(|object| object.id() == id).unwrap();
    let instance = &view.scene().instances[index];
    let (low, high) = instance.mesh.bounds().unwrap();
    let middle = [0, 1, 2].map(|i| f64::from(low[i] + high[i]) / 2.0);
    let radius = away(low.map(f64::from), high.map(f64::from)) / 2.0 * instance.scale;
    let [x, y, z, _] = instance
        .model()
        .apply([middle[0], middle[1], middle[2], 1.0]);
    ([x, y, z], radius)
}

#[test]
fn the_sample_is_written_the_way_the_editor_writes_it() {
    let level = sample();
    assert_eq!(level.write(), sample_text());
    assert_eq!(level.warnings(&KINDS), []);
    let warnings: Vec<String> = view(&level, &[])
        .warnings()
        .iter()
        .map(|warning| warning.to_string())
        .collect();
    assert_eq!(warnings, ["prefab-prf7: is not drawn yet"]);
    let kinds: BTreeSet<&str> = level.objects().map(|object| object.kind()).collect();
    let missing = KINDS.iter().map(|kind| kind.name());
    let missing: Vec<&str> = missing.filter(|kind| !kinds.contains(kind)).collect();
    let not_shown_yet = [
        "animated_mesh",
        "arrival",
        "box_shape",
        "cart",
        "creature",
        "cylinder_shape",
        "decal",
        "door",
        "drawer",
        "drips",
        "dust",
        "embers",
        "exit",
        "hiding_spot",
        "item",
        "key",
        "ladder",
        "lamp_oil",
        "ledge",
        "lever",
        "lid",
        "lift",
        "light_box",
        "loose_thing",
        "no_go_area",
        "note",
        "particles",
        "path_node",
        "rail",
        "rope",
        "smoke",
        "sound",
        "sparks",
        "stair_shape",
        "steam",
        "trigger",
        "trolley",
        "stick_area",
        "water",
        "zoom_area",
        "wedge_shape",
        "wheel",
    ];
    assert_eq!(missing, not_shown_yet);
}

#[test]
fn the_sample_draws_twice_with_the_same_bytes() {
    let one = draw(&RENDERER, view(&sample(), &[]).scene());
    let again = draw(&RENDERER, view(&sample(), &[]).scene());
    let elsewhere = draw(&renderer(), view(&sample(), &[]).scene());
    assert!(one == again, "the same renderer drew other bytes");
    assert!(one == elsewhere, "a second renderer drew other bytes");
    let colours: BTreeSet<&[u8]> = one.pixels.chunks(4).collect();
    assert!(colours.len() > 1_000, "{} colours", colours.len());
    if let Some(file) = std::env::var_os("TICKORA_LEVEL_PICTURE") {
        std::fs::write(file, one.to_png().unwrap()).unwrap();
    }
}

#[test]
fn a_click_in_the_middle_of_each_object_finds_its_id() {
    let level = sample();
    let shown = view(&level, &[]);
    let picture = draw(&RENDERER, shown.scene());
    let marks: BTreeMap<&ObjectId, [f64; 2]> = shown
        .marks()
        .iter()
        .map(|mark| (&mark.id, mark.centre))
        .collect();
    for object in level.objects() {
        let id = object.id();
        let click = marks.get(id).copied().unwrap_or_else(|| {
            let without = draw(&RENDERER, view(&level, &[id]).scene());
            let area: Vec<[u32; 2]> = changed(&picture, &without)
                .into_iter()
                .filter(|pixel| first(&shown, middle_of(*pixel)).is_some_and(|hit| hit.id == *id))
                .collect();
            let count = area.len() as f64;
            let centre = [0, 1].map(|i| area.iter().map(|p| f64::from(p[i])).sum::<f64>() / count);
            let off =
                |p: &[u32; 2]| (f64::from(p[0]) - centre[0]).hypot(f64::from(p[1]) - centre[1]);
            let nearest = area.iter().min_by(|a, b| off(a).total_cmp(&off(b)));
            middle_of(*nearest.unwrap_or_else(|| panic!("{id} is not in the picture")))
        });
        assert_eq!(shown.object_at(click).as_ref(), Some(id), "at {click:?}");
    }
}

#[test]
fn hiding_an_object_changes_only_its_area() {
    let mut level = sample();
    let bright = Value::Color([0.06; 3]);
    level.set_world(&KINDS, "ambient", bright).unwrap();
    let lamp = ObjectId::new("spot_light-blb3").unwrap();
    let off = Value::Flag(false);
    let spot = level.object_mut(&lamp).unwrap();
    spot.set(&KINDS, "cast_shadows", off).unwrap();
    let shown = view(&level, &[]);
    let picture = draw(&RENDERER, shown.scene());
    let mut owned: BTreeMap<ObjectId, usize> = BTreeMap::new();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            if let Some(hit) = first(&shown, middle_of([x, y])) {
                *owned.entry(hit.id).or_default() += 1;
            }
        }
    }
    for object in level.objects() {
        let id = object.id();
        let without = draw(&RENDERER, view(&level, &[id]).scene());
        let area = changed(&picture, &without);
        let reach = match object.get(&KINDS, "attenuation_radius") {
            Some(Value::Fixed(radius)) => radius.to_f64(),
            _ => 0.0,
        };
        let place = object.at.map(|part| part.to_f64());
        let outside: Vec<&[u32; 2]> = area
            .iter()
            .filter(|pixel| {
                !drawn_at(&shown, **pixel, |hit| match object.kind() {
                    "mesh" => hit.id == *id,
                    _ => away(hit.point, place) <= reach,
                })
            })
            .collect();
        assert!(outside.is_empty(), "{id} also changed {outside:?}");
        let seen = owned.get(id).copied().unwrap_or(0);
        println!("{id}: {} of {seen} pixels changed", area.len());
        match object.kind() {
            "mesh" => assert!(area.len() * 100 >= seen * 95 && seen > 0, "{id}"),
            "point_light" | "spot_light" => assert!(!area.is_empty(), "{id}"),
            _ => assert!(area.is_empty(), "{id}"),
        }
    }
}

#[test]
fn with_shadows_only_the_object_and_its_shadow_change() {
    let level = sample();
    let shown = view(&level, &[]);
    let lamp = shown.scene().spots[0].location;
    let picture = draw(&RENDERER, shown.scene());
    let mut shadows = 0;
    for object in level.objects().filter(|object| object.kind() == "mesh") {
        let id = object.id();
        let hidden = view(&level, &[id]);
        let (centre, radius) = ball_around(&shown, &level, id);
        for pixel in changed(&picture, &draw(&RENDERER, hidden.scene())) {
            if drawn_at(&shown, pixel, |hit| hit.id == *id) {
                continue;
            }
            shadows += 1;
            let shaded = drawn_at(&shown, pixel, |hit| {
                distance_to_line(centre, hit.point, lamp) <= radius + SOFT_EDGE_CM
            });
            assert!(shaded, "{id} also changed {pixel:?}");
        }
    }
    assert!(shadows > 0, "the sample has no shadow");
}
