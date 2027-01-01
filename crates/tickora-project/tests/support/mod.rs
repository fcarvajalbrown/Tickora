use tickora_core::rng::Rng;
use tickora_project::{Hundredths, Kind, Kinds, Level, Object, Setting, Type, Unit, Value};

const NEWER_THAN_THE_PINNED_BYTES: [&str; 19] = [
    "material",
    "collision",
    "collision_profile",
    "physical_material",
    "enabled",
    "lit",
    "fade",
    "flicker",
    "model",
    "glow",
    "by_hand",
    "light_sound",
    "out_sound",
    "music",
    "hangs",
    "wire_length",
    "pushes_things",
    "water_puts_out_lamp",
    "goes_out_in_water",
];

fn is_as_old_as_the_pinned_bytes(setting: &&Setting) -> bool {
    !NEWER_THAN_THE_PINNED_BYTES.contains(&&*setting.name)
}

const KINDS_OF_THE_PINNED_BYTES: [&str; 7] = [
    "area",
    "mesh",
    "point_light",
    "prefab",
    "spot_light",
    "start",
    "tiles",
];
pub const NAMES: [&str; 8] = [
    "",
    "Lamp by the stairs",
    "Lámpara de la señora Ñuñez",
    "灯 مصباح",
    "quote \" slash \\ tab \t line \n end",
    "\u{1}\u{7f}\u{2028}",
    "<<<<<<< not a conflict",
    "\"id\": \"mesh-fake\"",
];
pub const FOLDERS: [&str; 4] = ["", "Lights", "Lights/Upstairs", "Props"];
const FAR_CM: i64 = 1_000_000_000;

pub fn kinds_without_a_creature() -> Kinds {
    let engine = Kinds::engine();
    let mut kinds = Kinds::new(engine.world().clone());
    for kind in engine.iter().filter(|kind| kind.name() != "creature") {
        kinds.add(kind.clone()).unwrap();
    }
    kinds
}

pub fn kinds() -> Kinds {
    let mut kinds = kinds_without_a_creature();
    let moods = Type::choice(&["calm", "angry"]);
    let steps = Type::Whole {
        min: -1_000_000_000_000,
        max: 1_000_000_000_000,
    };
    let creature = Kind::new("creature", "It hunts by sound")
        .has(
            "mood",
            moods,
            Unit::None,
            Value::Text("calm".to_string()),
            "At the start",
        )
        .and_then(|kind| kind.needs("steps", steps, Unit::None, "How far it goes"))
        .and_then(|kind| kind.needs("voice", Type::Text, Unit::None, "What it says"))
        .unwrap();
    kinds.add(creature).unwrap();
    let wide = Type::Whole {
        min: 1,
        max: 10_000,
    };
    let rows = Type::Lines { most: None };
    let tiles = Kind::new("tiles", "A map in rows of text, a kind of this game")
        .needs("rows", rows, Unit::None, "The rows")
        .and_then(|kind| kind.has("tile", wide, Unit::Centimetres, Value::Whole(200), "Width"))
        .unwrap();
    kinds.add(tiles).unwrap();
    kinds
}

pub fn pick<'a>(rng: &mut Rng, items: &[&'a str]) -> &'a str {
    items[rng.below(items.len() as u32) as usize]
}

fn between(rng: &mut Rng, min: i64, max: i64) -> i64 {
    let span = (max - min) as u64 + 1;
    min + (rng.next_u64() % span) as i64
}

fn fixed(rng: &mut Rng, min: Hundredths, max: Hundredths) -> Hundredths {
    let near = Hundredths::whole(500).count();
    let (low, high) = match rng.below(4) {
        0 => (min.count(), max.count()),
        _ => (min.count().max(-near), max.count().min(near)),
    };
    Hundredths::new(between(rng, low, high)).unwrap()
}

fn real(rng: &mut Rng, min: f64, max: f64) -> f64 {
    let part = match rng.below(3) {
        0 => rng.next_u32() as f64 / f64::from(u32::MAX),
        1 => f64::from(rng.below(101)) / 100.0,
        _ => (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64 / 1e6,
    };
    (min + part * (max - min)).clamp(min, max)
}

pub fn value(rng: &mut Rng, takes: &Type) -> Value {
    match takes {
        Type::Flag => Value::Flag(rng.chance(1, 2)),
        Type::Whole { min, max } => Value::Whole(between(rng, *min, *max)),
        Type::Fixed { min, max } => Value::Fixed(fixed(rng, *min, *max)),
        Type::Real { min, max } => Value::Real(real(rng, *min, *max)),
        Type::Color => Value::Color([0; 3].map(|_| real(rng, 0.0, 4.0))),
        Type::Vector { min, max } => Value::Vector([0; 3].map(|_| fixed(rng, *min, *max))),
        Type::Text => Value::Text(pick(rng, &NAMES).to_string()),
        Type::Lines { .. } => {
            let rows = rng.below(5);
            Value::Lines(
                (0..rows)
                    .map(|_| pick(rng, &["#..#", "####", ""]).to_string())
                    .collect(),
            )
        }
        Type::Choice(names) => Value::Text(names[rng.below(names.len() as u32) as usize].clone()),
        Type::Asset { endings, .. } => Value::Text(format!(
            "{}{}",
            pick(rng, &["meshes/wall_a", "señal", "a b"]),
            endings[0]
        )),
        Type::Level => Value::Text(pick(rng, &["", "levels/attic.level.json"]).to_string()),
        Type::Object { kinds, .. } => Value::Text(format!("{}-{}", kinds[0], rng.below(100))),
    }
}

pub fn place(rng: &mut Rng) -> [Hundredths; 3] {
    let far = Hundredths::new(FAR_CM).unwrap();
    let near = Hundredths::new(-FAR_CM).unwrap();
    [0; 3].map(|_| fixed(rng, near, far))
}

pub fn fill(kinds: &Kinds, kind: &Kind, rng: &mut Rng, object: &mut Object) {
    object.name = pick(rng, &NAMES).to_string();
    object.folder = pick(rng, &FOLDERS).to_string();
    if rng.chance(1, 2) {
        object.turn = place(rng);
    }
    let is_needed = |setting: &&Setting| setting.default.is_none();
    let is_filled = |it: &&Setting| is_needed(it) || is_as_old_as_the_pinned_bytes(it);
    for setting in kind.settings().filter(is_filled) {
        if setting.default.is_none() || rng.chance(1, 2) {
            let value = value(rng, &setting.takes);
            object.set(kinds, &setting.name, value).unwrap();
        }
    }
}

pub fn random_level(kinds: &Kinds, rng: &mut Rng, most_objects: u32) -> Level {
    let mut level = Level::new(pick(rng, &NAMES));
    let world = kinds.world().settings();
    for setting in world.filter(is_as_old_as_the_pinned_bytes) {
        if rng.chance(1, 3) {
            let value = value(rng, &setting.takes);
            level.set_world(kinds, &setting.name, value).unwrap();
        }
    }
    let all: Vec<&Kind> = kinds
        .iter()
        .filter(|kind| {
            kind.name() == "creature" || KINDS_OF_THE_PINNED_BYTES.contains(&kind.name())
        })
        .collect();
    for _ in 0..rng.below(most_objects + 1) {
        let kind = all[rng.below(all.len() as u32) as usize];
        let at = place(rng);
        let mut object = Object::new(level.fresh_id(kind.name(), rng), kind.name(), at);
        fill(kinds, kind, rng, &mut object);
        level.insert(kinds, object).unwrap();
    }
    level
}
