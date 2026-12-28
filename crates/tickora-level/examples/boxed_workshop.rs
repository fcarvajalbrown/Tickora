use std::collections::BTreeSet;
use std::path::PathBuf;

use tickora_assets::AssetSet;
use tickora_level::{Lens, LevelView, NOTHING_ADDED, Source};
use tickora_project::{Hundredths, Kinds, Level, ObjectId, Value};
use tickora_render::{AdapterChoice, Display, PerspectiveCamera, Renderer, Rotator, ViewMode};

const USAGE: &str = "boxed_workshop [DIR]\n\
Draws the workshop of the starter from both of its rooms, as it is and with each of its two lamps \
in a box over its own room. The level file is not changed.";
const SIZE: (u32, u32) = (960, 540);
const HIGH: [i16; 2] = [-20, 270];
const BOXES: [(&str, [i16; 2], [i16; 2]); 2] = [
    ("point_light-wk49", [-20, 420], [-20, 410]),
    ("point_light-wk50", [-20, 420], [390, 1_420]),
];
const EYES: [(&str, [f64; 3], f64); 2] = [
    ("front_room", [60.0, 60.0, 165.0], 60.0),
    ("back_room", [330.0, 1_000.0, 165.0], -105.0),
];

fn vector(parts: [i16; 3]) -> Value {
    Value::Vector(parts.map(Hundredths::whole))
}

fn boxed(level: &Level, kinds: &Kinds) -> Result<Level, String> {
    let mut level = level.clone();
    for (id, wide, deep) in BOXES {
        let lamp = level
            .object_mut(&ObjectId::new(id)?)
            .ok_or_else(|| format!("the workshop has no {id}"))?;
        let sides = [wide, deep, HIGH];
        let at = lamp.at.map(|part| part.to_f64() as i16);
        let size = sides.map(|[low, high]| high - low);
        let offset = [0, 1, 2].map(|axis| (sides[axis][0] + sides[axis][1]) / 2 - at[axis]);
        for (name, value) in [
            ("in_box", Value::Flag(true)),
            ("box_size", vector(size)),
            ("box_offset", vector(offset)),
        ] {
            lamp.set(kinds, name, value)
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(level)
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let out = args
        .next()
        .map_or_else(|| PathBuf::from("target/lamp-box"), PathBuf::from);
    if args.next().is_some() {
        return Err(USAGE.to_string());
    }
    let starter = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../templates/starter");
    let kinds = Kinds::engine();
    let bytes = std::fs::read(starter.join("levels/workshop.level.json"))
        .map_err(|error| error.to_string())?;
    let level = Level::read(&kinds, &bytes).map_err(|error| error.to_string())?;
    let with_boxes = boxed(&level, &kinds)?;
    let assets = AssetSet::from_folder(starter.join("assets"))
        .map_err(|error| error.to_string())?
        .with_normal_maps();
    std::fs::create_dir_all(&out).map_err(|error| error.to_string())?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    for (eye, at, yaw) in EYES {
        let camera = PerspectiveCamera::new(at, Rotator::new(-14.0, yaw, 0.0), 85.0)?;
        for (name, level) in [("1_no_box", &level), ("2_boxes", &with_boxes)] {
            let source = Source {
                level,
                kinds: &kinds,
                assets: &assets,
                hidden: &BTreeSet::new(),
                added: &NOTHING_ADDED,
            };
            let view = LevelView::new(source, Lens::new(camera, SIZE.0, SIZE.1));
            let (picture, _) = renderer.render3(
                view.scene(),
                &camera,
                ViewMode::Lit,
                &Display::default(),
                SIZE.0,
                SIZE.1,
            )?;
            let path = out.join(format!("{eye}_{name}.png"));
            std::fs::write(&path, picture.to_png()?).map_err(|error| error.to_string())?;
            println!("{}", path.display());
        }
    }
    Ok(())
}
