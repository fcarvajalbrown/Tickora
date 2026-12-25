use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Instant;

use tickora_assets::AssetSet;
use tickora_level::{Lens, LevelView, NOTHING_ADDED, Source};
use tickora_project::{Hundredths, Kinds, Level, Object, ObjectId, Value};
use tickora_render::{PerspectiveCamera, Rotator};

const OBJECTS: usize = 10_000;
const ACROSS: usize = 100;
const APART_CM: usize = 200;
const RUNS: usize = 11;

fn middle(mut run: impl FnMut()) -> f64 {
    let mut times: Vec<f64> = (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            run();
            start.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[RUNS / 2]
}

fn main() {
    let starter = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../templates/starter/assets");
    let assets = AssetSet::from_folder(starter).unwrap().with_normal_maps();
    let kinds = Kinds::engine();
    let files: Vec<&str> = assets.mesh_files.keys().map(|file| file.as_str()).collect();
    let mut level = Level::new("Large");
    for number in 0..OBJECTS {
        let steps = [number / ACROSS, number % ACROSS, 0];
        let place = steps.map(|step| Hundredths::nearest((step * APART_CM) as f64).unwrap());
        let kind = ["mesh", "mesh", "mesh", "point_light", "area"][number % 5];
        let id = ObjectId::new(&format!("{kind}-{number:05}")).unwrap();
        let mut object = Object::new(id, kind, place);
        if kind == "mesh" {
            let file = files[number % files.len()].to_string();
            object.set(&kinds, "mesh", Value::Text(file)).unwrap();
        }
        level.insert(&kinds, object).unwrap();
    }
    let turn = Rotator::new(-15.0, 45.0, 0.0);
    let camera = PerspectiveCamera::new([-200.0, -200.0, 400.0], turn, 80.0).unwrap();
    let source = Source {
        level: &level,
        kinds: &kinds,
        assets: &assets,
        hidden: &BTreeSet::new(),
        added: &NOTHING_ADDED,
    };
    let lens = Lens::new(camera, 1920, 1080);
    let view = LevelView::new(source, lens);
    let build = middle(|| drop(LevelView::new(source, lens)));
    let click = middle(|| drop(view.under([960.0, 540.0])));
    println!("{OBJECTS} objects: view {build:.1} ms, click {click:.1} ms");
}
