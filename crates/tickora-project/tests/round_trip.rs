#[path = "support/lines.rs"]
mod lines;
mod support;

use tickora_core::hash::StateHasher;
use tickora_core::rng::Rng;
use tickora_project::{
    COLLISION_PROFILES, COLLISIONS, Json, Kinds, Level, Object, PHYSICAL_MATERIALS, Value,
};

const SEED: u64 = 20;
const LEVELS: usize = 10_000;
const MOST_OBJECTS: u32 = 8;
const BYTES_ON_EVERY_SYSTEM: u64 = 0xd9e6_9f1e_ded0_9f53;

fn shuffle<T>(rng: &mut Rng, items: &mut [T]) {
    for last in (1..items.len()).rev() {
        items.swap(last, rng.below(last as u32 + 1) as usize);
    }
}

fn blank(rng: &mut Rng, out: &mut String) {
    for _ in 0..rng.below(3) {
        out.push_str(["", " ", "\n", "\r\n", "\t"][rng.below(5) as usize]);
    }
}

fn other_spelling(rng: &mut Rng, number: &str) -> String {
    match rng.below(4) {
        0 if number.contains('.') => format!("{number}00"),
        0 => format!("{number}.0"),
        1 => format!("{number}e0"),
        2 if number == "0" => "-0".to_string(),
        _ => number.to_string(),
    }
}

fn escaped(text: &str) -> String {
    let units = text.encode_utf16().map(|unit| format!("\\u{unit:04x}"));
    format!("\"{}\"", units.collect::<String>())
}

fn untidy(json: &Json, rng: &mut Rng, out: &mut String) {
    blank(rng, out);
    match json {
        Json::Number(text) => out.push_str(&other_spelling(rng, text)),
        Json::Text(text) if rng.chance(1, 4) => out.push_str(&escaped(text)),
        Json::List(items) => {
            let mut items: Vec<&Json> = items.iter().collect();
            let has_an_id = |item: &&Json| match item {
                Json::Object(members) => members.iter().any(|(name, _)| name == "id"),
                _ => false,
            };
            if items.iter().any(has_an_id) {
                shuffle(rng, &mut items);
            }
            out.push('[');
            for (index, item) in items.into_iter().enumerate() {
                out.push_str(if index == 0 { "" } else { "," });
                untidy(item, rng, out);
            }
            out.push(']');
        }
        Json::Object(members) => {
            let mut members: Vec<_> = members.iter().collect();
            shuffle(rng, &mut members);
            out.push('{');
            for (index, (name, item)) in members.into_iter().enumerate() {
                out.push_str(if index == 0 { "" } else { "," });
                blank(rng, out);
                out.push_str(Json::Text(name.clone()).print().trim_end());
                blank(rng, out);
                out.push(':');
                untidy(item, rng, out);
            }
            out.push('}');
        }
        other => out.push_str(other.print().trim_end()),
    }
    blank(rng, out);
}

#[test]
fn ten_thousand_levels_come_back_with_the_same_bytes_in_any_order_and_on_any_system() {
    let kinds = support::kinds();
    let mut rng = Rng::from_seed(SEED);
    let mut hasher = StateHasher::new();
    let mut objects = 0;
    for number in 0..LEVELS {
        let level = support::random_level(&kinds, &mut rng, MOST_OBJECTS);
        objects += level.objects().len();
        let first = level.write();
        let read = Level::read(&kinds, first.as_bytes()).unwrap_or_else(|e| panic!("{e}\n{first}"));
        assert_eq!(read, level, "level {number}");
        assert_eq!(read.write(), first, "level {number}");
        assert!(read.warnings(&kinds).is_empty(), "level {number}");

        let mut shuffled = String::new();
        untidy(&Json::parse(&first).unwrap(), &mut rng, &mut shuffled);
        let tidied =
            Level::read(&kinds, shuffled.as_bytes()).unwrap_or_else(|e| panic!("{e}\n{shuffled}"));
        assert_eq!(tidied.write(), first, "level {number}");
        hasher.write_len_prefixed(first.as_bytes());
    }
    assert!(objects > LEVELS, "{objects} objects");
    assert_eq!(
        hasher.finish(),
        BYTES_ON_EVERY_SYSTEM,
        "{:#x}",
        hasher.finish()
    );
}

#[test]
fn a_program_that_does_not_know_the_kinds_of_a_game_loses_nothing() {
    let kinds = support::kinds();
    let engine = Kinds::engine();
    let mut rng = Rng::from_seed(SEED + 1);
    let mut warned = 0;
    for _ in 0..500 {
        let text = support::random_level(&kinds, &mut rng, MOST_OBJECTS).write();
        let read = Level::read(&engine, text.as_bytes()).unwrap();
        assert_eq!(read.write(), text);
        warned += read.warnings(&engine).len();
    }
    assert!(warned > 100);
}

#[test]
fn what_makes_a_mesh_solid_is_written_only_when_it_is_not_the_default() {
    let kinds = Kinds::engine();
    let mut level = Level::new("Room");
    let mut rng = Rng::from_seed(SEED);
    let id = level.fresh_id("mesh", &mut rng);
    let mut object = tickora_project::Object::new(id.clone(), "mesh", Default::default());
    let mesh = Value::Text("meshes/wall.glb".to_string());
    object.set(&kinds, "mesh", mesh).unwrap();
    level.insert(&kinds, object).unwrap();
    let plain = level.write();
    for (name, choices) in [
        ("collision", &COLLISIONS[..]),
        ("collision_profile", &COLLISION_PROFILES[..]),
        ("physical_material", &PHYSICAL_MATERIALS[..]),
    ] {
        for (at, choice) in choices.iter().enumerate() {
            let object = level.object_mut(&id).unwrap();
            let value = Value::Text(choice.to_string());
            object.set(&kinds, name, value.clone()).unwrap();
            let text = level.write();
            assert_eq!(text == plain, at == 0, "{name} {choice}");
            let read = Level::read(&kinds, text.as_bytes()).unwrap();
            assert_eq!(read.object(&id).unwrap().get(&kinds, name), Some(&value));
        }
        let first = Value::Text(choices[0].to_string());
        let object = level.object_mut(&id).unwrap();
        object.set(&kinds, name, first).unwrap();
        let odd = Value::Text("jelly".to_string());
        assert!(object.set(&kinds, name, odd).is_err());
    }
}

#[test]
fn a_thousand_levels_with_lines_come_back_with_the_same_bytes() {
    let kinds = Kinds::engine();
    let mut rng = Rng::from_seed(4);
    let mut lines = 0;
    for _ in 0..1_000 {
        let mut level = Level::new(support::pick(&mut rng, &support::NAMES));
        let on = lines::lines(&mut rng, kinds.world());
        level.set_on(on).unwrap();
        for kind in kinds.iter() {
            let id = level.fresh_id(kind.name(), &mut rng);
            let mut object = Object::new(id, kind.name(), support::place(&mut rng));
            support::fill(&kinds, kind, &mut rng, &mut object);
            let stand_upright = [
                "arrival",
                "door",
                "hiding_spot",
                "ladder",
                "ledge",
                "no_go_area",
                "trigger",
                "water",
                "rope",
                "rail",
                "cart",
            ];
            if stand_upright.contains(&kind.name()) {
                object.turn = Default::default();
            }
            object.set_on(lines::lines(&mut rng, kind)).unwrap();
            lines += object.on().len();
            level.insert(&kinds, object).unwrap();
        }
        let text = level.write();
        assert_eq!(Level::read(&kinds, text.as_bytes()).as_ref(), Ok(&level));
        let mut untidied = String::new();
        untidy(&Json::parse(&text).unwrap(), &mut rng, &mut untidied);
        let read = Level::read(&kinds, untidied.as_bytes()).unwrap();
        assert_eq!(read.write(), text);
    }
    assert!(lines > 5_000, "{lines}");
}
