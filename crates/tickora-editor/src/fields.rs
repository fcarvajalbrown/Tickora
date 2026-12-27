use tickora_core::path::AssetPath;
use tickora_project::json::Json;
use tickora_project::settings::Settings;
use tickora_project::{
    Edit, Field, Hundredths, Kind, Kinds, Level, Object, ObjectId, Type, Unit, Value,
};

const DRAGGED_DECIMALS: f64 = 10_000.0;

pub const GENERAL: &str = "General";

const NOT_PLAYED_AMONG_LETTERS: [(&str, &[&str]); 4] = [
    ("point_light", &NEW_ON_LIGHTS),
    ("spot_light", &NEW_ON_LIGHTS),
    ("save_place", &["enabled", "model", "sound", "times"]),
    ("checkpoint", &["enabled", "once"]),
];
const IN_BOX: &str = "in_box";
const OF_A_LAMP_BOX: [&str; 4] = ["box_fade", "box_offset", "box_size", "box_turn"];
const LETTERS: &str = "tiles";
const NEW_ON_LIGHTS: [&str; 9] = [
    "by_hand",
    "enabled",
    "fade",
    "flicker",
    "glow",
    "light_sound",
    "lit",
    "model",
    "out_sound",
];

pub fn plays(level: &Level, kind: &str, setting: &str) -> bool {
    let has_letters = level.objects().any(|object| object.kind() == LETTERS);
    !has_letters
        || !NOT_PLAYED_AMONG_LETTERS
            .iter()
            .any(|(name, settings)| *name == kind && settings.contains(&setting))
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    World,
    Object(ObjectId),
    Material(AssetPath),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Spot {
    pub event: usize,
    pub row: usize,
    pub inside: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Name,
    Folder,
    Location,
    Rotation,
    Setting(String),
    Step(Spot),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub slot: Slot,
    pub label: String,
    pub help: String,
    pub takes: Type,
    pub unit: Unit,
    pub value: Value,
    pub default: Option<Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub title: String,
    pub help: String,
    pub entries: Vec<Entry>,
    pub unknown: Vec<(String, String)>,
}

pub fn title(name: &str) -> String {
    let words = name.split('_').map(|word| {
        let mut letters = word.chars();
        letters.next().map_or(String::new(), |first| {
            first.to_uppercase().chain(letters).collect()
        })
    });
    words.collect::<Vec<String>>().join(" ")
}

pub fn shown_name(object: &Object) -> &str {
    if object.name.is_empty() {
        object.id().as_str()
    } else {
        &object.name
    }
}

pub fn target_name(level: &Level, target: &Target) -> String {
    match target {
        Target::World => level.name.clone(),
        Target::Material(file) => file.to_string(),
        Target::Object(id) => level
            .object(id)
            .map_or_else(|| id.to_string(), |object| shown_name(object).to_string()),
    }
}

pub fn sections(level: &Level, kinds: &Kinds, target: &Target) -> Option<Vec<Section>> {
    match target {
        Target::Material(_) => None,
        Target::World => Some(vec![
            general("The level", vec![name(&level.name)]),
            settings(level, Some(kinds.world()), "world", level.world()),
        ]),
        Target::Object(id) => {
            let object = level.object(id)?;
            let kind = kinds.get(object.kind());
            Some(vec![
                general(
                    "What people and the list of objects call it",
                    vec![name(&object.name), folder(&object.folder)],
                ),
                transform(object),
                settings(level, kind, object.kind(), object.settings()),
            ])
        }
    }
}

fn general(help: &str, entries: Vec<Entry>) -> Section {
    Section {
        title: GENERAL.to_string(),
        help: help.to_string(),
        entries,
        unknown: Vec::new(),
    }
}

fn text(slot: Slot, label: &str, help: &str, value: &str) -> Entry {
    Entry {
        slot,
        label: label.to_string(),
        help: help.to_string(),
        takes: Type::Text,
        unit: Unit::None,
        value: Value::Text(value.to_string()),
        default: None,
    }
}

fn name(value: &str) -> Entry {
    text(Slot::Name, "Name", "Free text; names may repeat", value)
}

fn folder(value: &str) -> Entry {
    let help = "Where it is in the Outliner, such as Lights/Upstairs";
    text(Slot::Folder, "Folder", help, value)
}

fn transform(object: &Object) -> Section {
    let anywhere = Type::Vector {
        min: Hundredths::MIN,
        max: Hundredths::MAX,
    };
    let entry = |slot, label: &str, help: &str, unit, value, default| Entry {
        slot,
        label: label.to_string(),
        help: help.to_string(),
        takes: anywhere.clone(),
        unit,
        value: Value::Vector(value),
        default,
    };
    Section {
        title: "Transform".to_string(),
        help: "Where it stands and how it is turned".to_string(),
        entries: vec![
            entry(
                Slot::Location,
                "Location",
                "X forward, Y right, Z up",
                Unit::Centimetres,
                object.at,
                None,
            ),
            entry(
                Slot::Rotation,
                "Rotation",
                "Pitch, yaw and roll",
                Unit::Degrees,
                object.turn,
                Some(Value::Vector([Hundredths::ZERO; 3])),
            ),
        ],
        unknown: Vec::new(),
    }
}

fn settings(level: &Level, kind: Option<&Kind>, kind_name: &str, held: &Settings) -> Section {
    let known = kind.iter().flat_map(|kind| kind.settings());
    let is_written = |name: &str| held.written().any(|(written, _)| written == name);
    let base = kind.map_or(kind_name, Kind::base);
    let is_in_box = kind.and_then(|kind| held.get(kind, IN_BOX)) == Some(&Value::Flag(true));
    let shown = known.filter(|it| {
        let is_of_use = is_in_box || !OF_A_LAMP_BOX.contains(&it.name.as_str());
        is_of_use && plays(level, base, &it.name) || is_written(&it.name)
    });
    let entries = shown.filter_map(|setting| {
        Some(Entry {
            slot: Slot::Setting(setting.name.clone()),
            label: title(&setting.name),
            help: setting.help.clone(),
            takes: setting.takes.clone(),
            unit: setting.unit,
            value: held.get(kind?, &setting.name)?.clone(),
            default: setting.default.clone(),
        })
    });
    let unknown = held
        .written()
        .filter(|(name, _)| kind.is_none_or(|kind| kind.setting(name).is_none()))
        .map(|(name, value)| (title(name), plain(&value.to_json())))
        .collect();
    Section {
        title: title(kind_name),
        help: kind
            .map_or("This kind is not known here", Kind::help)
            .to_string(),
        entries: entries.collect(),
        unknown,
    }
}

fn plain(json: &Json) -> String {
    match json {
        Json::Null => "null".to_string(),
        Json::Flag(flag) => flag.to_string(),
        Json::Number(text) | Json::Text(text) => text.clone(),
        Json::List(items) => {
            let items: Vec<String> = items.iter().map(plain).collect();
            format!("[{}]", items.join(", "))
        }
        Json::Object(members) => {
            let members: Vec<String> = members
                .iter()
                .map(|(name, item)| format!("{name}: {}", plain(item)))
                .collect();
            format!("{{{}}}", members.join(", "))
        }
    }
}

pub fn edit(target: &Target, slot: &Slot, value: Option<Value>) -> Result<Edit, String> {
    let text = |value: Option<Value>| match value {
        Some(Value::Text(text)) => Ok(text.trim().to_string()),
        _ => Err("should be text".to_string()),
    };
    let vector = |value: Option<Value>| match value {
        Some(Value::Vector(parts)) => Ok(parts),
        _ => Err("should be three numbers".to_string()),
    };
    let id = match (target, slot) {
        (Target::World, Slot::Name) => return Ok(Edit::NameLevel(text(value)?)),
        (Target::World, Slot::Setting(name)) => return Ok(Edit::World(name.clone(), value)),
        (Target::World, _) => return Err("a level has no place".to_string()),
        (Target::Material(_), _) => return Err("is a value of a material".to_string()),
        (Target::Object(id), _) => id.clone(),
    };
    let field = match slot {
        Slot::Name => Field::Name(text(value)?),
        Slot::Folder => Field::Folder(folder_parts(&text(value)?).collect::<Vec<_>>().join("/")),
        Slot::Location => Field::At(vector(value)?),
        Slot::Rotation => Field::Turn(vector(value)?),
        Slot::Setting(name) => Field::Setting(name.clone(), value),
        Slot::Step(..) => return Err("is a step of an event".to_string()),
    };
    Ok(Edit::Change(id, field))
}

pub fn folder_parts(folder: &str) -> impl Iterator<Item = &str> {
    folder
        .split('/')
        .map(str::trim)
        .filter(|part| !part.is_empty())
}

pub fn unit_text(unit: Unit) -> &'static str {
    match unit {
        Unit::None => "",
        Unit::Centimetres => "cm",
        Unit::CentimetresASecond => "cm/s",
        Unit::Degrees => "\u{b0}",
        Unit::Seconds => "s",
        Unit::Percent => "%",
    }
}

pub fn bounds(takes: &Type) -> Option<(f64, f64)> {
    match takes {
        Type::Whole { min, max } => Some((*min as f64, *max as f64)),
        Type::Fixed { min, max } | Type::Vector { min, max } => Some((min.to_f64(), max.to_f64())),
        Type::Real { min, max } => Some((*min, *max)),
        Type::Color => Some((0.0, f64::from(f32::MAX))),
        Type::Flag
        | Type::Text
        | Type::Lines { .. }
        | Type::Choice(_)
        | Type::Asset { .. }
        | Type::Object { .. }
        | Type::Level => None,
    }
}

pub fn part_text(value: &Value, part: usize) -> String {
    match value.to_json() {
        Json::List(items) => items.get(part).map(plain).unwrap_or_default(),
        json => plain(&json),
    }
}

pub fn part_number(value: &Value, part: usize) -> f64 {
    part_text(value, part).parse().unwrap_or(0.0)
}

fn with_number(takes: &Type, value: &Value, part: usize, number: f64) -> Result<Value, String> {
    let number = Json::Number(number.to_string());
    let json = match value.to_json() {
        Json::List(mut items) => {
            if let Some(item) = items.get_mut(part) {
                *item = number;
            }
            Json::List(items)
        }
        _ => number,
    };
    takes.read(&json)
}

pub fn typed(entry: &Entry, part: usize, text: &str) -> Result<Value, String> {
    match entry.takes {
        Type::Lines { .. } if text.is_empty() => Ok(Value::Lines(Vec::new())),
        Type::Lines { .. } => {
            let lines = text.split('\n').map(str::to_string).collect();
            entry.takes.accept(Value::Lines(lines))
        }
        Type::Text
        | Type::Choice(_)
        | Type::Asset { .. }
        | Type::Object { .. }
        | Type::Level
        | Type::Flag => entry.takes.accept(Value::Text(text.to_string())),
        _ => {
            let unit = unit_text(entry.unit);
            let bare = text.trim();
            let bare = bare.strip_suffix(unit).unwrap_or(bare).trim_end();
            let number = bare
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|number| number.is_finite())
                .ok_or_else(|| format!("should be a number, found {text:?}"))?;
            with_number(&entry.takes, &entry.value, part, number)
        }
    }
}

pub fn dragged(takes: &Type, value: &Value, part: usize, number: f64) -> Option<Value> {
    let (min, max) = bounds(takes)?;
    let number = match takes {
        Type::Whole { .. } => number.round(),
        _ => (number * DRAGGED_DECIMALS).round() / DRAGGED_DECIMALS,
    };
    with_number(takes, value, part, number.clamp(min, max)).ok()
}

pub fn per_point(takes: &Type, unit: Unit, start: f64) -> f64 {
    match (takes, unit) {
        (Type::Real { .. } | Type::Color, _) => (start.abs() * 0.01).max(0.001),
        (_, Unit::Centimetres | Unit::CentimetresASecond | Unit::Percent) => 1.0,
        (_, Unit::Degrees) => 0.5,
        (_, Unit::Seconds) => 0.05,
        (Type::Whole { .. }, Unit::None) => 0.2,
        (_, Unit::None) => 0.01,
    }
}

pub fn about(entry: &Entry) -> String {
    let mut lines = vec![entry.help.clone()];
    let unit = match unit_text(entry.unit) {
        "" => String::new(),
        unit => format!(" {unit}"),
    };
    match (&entry.takes, bounds(&entry.takes)) {
        (Type::Color, _) => lines.push("Red, green and blue, 0 or more".to_string()),
        (_, Some((min, max))) if entry.slot != Slot::Location && entry.slot != Slot::Rotation => {
            lines.push(format!("From {min} to {max}{unit}"));
        }
        (Type::Asset { endings, .. }, _) => {
            lines.push(format!("A file that ends with {}", endings.join(" or ")));
        }
        (Type::Object { kinds, .. }, _) => {
            lines.push(format!(
                "The id of an object of the kind {}",
                kinds.join(" or ")
            ));
        }
        _ => {}
    }
    if let (Slot::Setting(_), Some(default)) = (&entry.slot, &entry.default) {
        let shown = match plain(&default.to_json()) {
            text if text.is_empty() => "none".to_string(),
            text => format!("{text}{unit}"),
        };
        lines.push(format!("Default: {shown}"));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(takes: Type, unit: Unit, value: Value) -> Entry {
        Entry {
            takes,
            unit,
            value,
            ..name("")
        }
    }

    fn lengths() -> Type {
        Type::Vector {
            min: Hundredths::SMALLEST,
            max: Hundredths::MAX,
        }
    }

    #[test]
    fn typed_numbers_may_have_a_comma_or_their_unit() {
        let takes = Type::Fixed {
            min: Hundredths::ZERO,
            max: Hundredths::whole(100),
        };
        let field = entry(takes, Unit::Centimetres, Value::Fixed(Hundredths::ZERO));
        let four_and_a_half = Ok(Value::Fixed(Hundredths::new(450).unwrap()));
        for text in ["4.5", " 4,5 ", "4.5 cm", "4.5cm"] {
            assert_eq!(typed(&field, 0, text), four_and_a_half, "{text}");
        }
        for text in ["", "far", "nan", "inf", "1.2.3", "101", "-1"] {
            assert!(typed(&field, 0, text).is_err(), "{text}");
        }
    }

    #[test]
    fn one_part_of_a_vector_or_colour_changes_alone() {
        let ones = Value::Vector([Hundredths::whole(1); 3]);
        let field = entry(lengths(), Unit::Centimetres, ones);
        let [one, two] = [1, 2].map(Hundredths::whole);
        assert_eq!(typed(&field, 1, "2"), Ok(Value::Vector([one, two, one])));
        assert!(typed(&field, 1, "0").is_err());
        let color = entry(Type::Color, Unit::None, Value::Color([0.0022, 1.0, 7.5]));
        let red = Ok(Value::Color([0.5, 1.0, 7.5]));
        assert_eq!(typed(&color, 0, "0.5"), red);
        assert_eq!(part_text(&color.value, 0), "0.0022");
    }

    #[test]
    fn the_numbers_of_a_lamp_box_show_once_the_lamp_is_in_one() {
        let kinds = Kinds::engine();
        let shown = |set: &[(&str, Value)]| {
            let id = ObjectId::new("point_light-aaaa").unwrap();
            let mut lamp = Object::new(id.clone(), "point_light", [Hundredths::ZERO; 3]);
            for (name, value) in set {
                lamp.set(&kinds, name, value.clone()).unwrap();
            }
            let mut level = Level::new("Room");
            level.insert(&kinds, lamp).unwrap();
            let sections = sections(&level, &kinds, &Target::Object(id)).unwrap();
            let entries = sections.into_iter().flat_map(|section| section.entries);
            let labels = entries.map(|entry| entry.label);
            labels
                .filter(|label| label.starts_with("Box"))
                .collect::<Vec<String>>()
        };
        assert!(shown(&[]).is_empty());
        let fade = ("box_fade", Value::Fixed(Hundredths::whole(5)));
        assert_eq!(shown(&[fade]), ["Box Fade"]);
        let all = ["Box Fade", "Box Offset", "Box Size", "Box Turn"];
        assert_eq!(shown(&[("in_box", Value::Flag(true))]), all);
    }

    #[test]
    fn dragging_stops_at_the_limits() {
        let ones = Value::Vector([Hundredths::whole(1); 3]);
        let low = dragged(&lengths(), &ones, 2, -50.0);
        let [one, least] = [Hundredths::whole(1), Hundredths::SMALLEST];
        assert_eq!(low, Some(Value::Vector([one, one, least])));
        let share = Type::Real { min: 0.0, max: 1.0 };
        let half = Value::Real(0.5);
        assert_eq!(dragged(&share, &half, 0, 4.0), Some(Value::Real(1.0)));
        let fine = dragged(&share, &half, 0, 0.123_456);
        assert_eq!(fine, Some(Value::Real(0.1235)));
        let count = Type::Whole { min: 1, max: 9 };
        let three = dragged(&count, &Value::Whole(2), 0, 3.4);
        assert_eq!(three, Some(Value::Whole(3)));
    }

    #[test]
    fn a_setting_that_letters_do_not_play_shows_there_only_once_it_is_set() {
        let kinds = Kinds::engine();
        let id = ObjectId::new("point_light-aaaa").unwrap();
        let mut lamp = Object::new(id.clone(), "point_light", [Hundredths::ZERO; 3]);
        let shows = |lamp: &Object, with_letters: bool| {
            let mut level = Level::new("Room");
            if with_letters {
                let id = ObjectId::new("tiles-aaaa").unwrap();
                let mut tiles = Object::new(id, "tiles", [Hundredths::ZERO; 3]);
                let rows = Value::Lines(vec!["#".to_string()]);
                tiles.set(&kinds, "rows", rows).unwrap();
                level.insert(&kinds, tiles).unwrap();
            }
            level.insert(&kinds, lamp.clone()).unwrap();
            let shown = sections(&level, &kinds, &Target::Object(id.clone())).unwrap();
            let own = &shown.last().unwrap().entries;
            own.iter().any(|entry| entry.label == "Lit")
        };
        assert!(shows(&lamp, false));
        assert!(!shows(&lamp, true));
        lamp.set(&kinds, "lit", Value::Flag(false)).unwrap();
        assert!(shows(&lamp, true));
    }

    #[test]
    fn every_setting_of_every_kind_reads_back_what_it_shows() {
        let kinds = Kinds::engine();
        for kind in kinds.iter().chain([kinds.world()]) {
            let mut level = Level::new("Room");
            let target = if kind.name() == "world" {
                Target::World
            } else {
                let id = ObjectId::new(&format!("{}-aaaa", kind.name())).unwrap();
                let mut object = Object::new(id.clone(), kind.name(), [Hundredths::ZERO; 3]);
                for needed in kind.settings().filter(|setting| setting.default.is_none()) {
                    let value = match &needed.takes {
                        Type::Asset { endings, .. } => Value::Text(format!("a{}", endings[0])),
                        Type::Lines { .. } => Value::Lines(vec!["#.#".to_string(), String::new()]),
                        other => panic!("{other:?}"),
                    };
                    object.set(&kinds, &needed.name, value).unwrap();
                }
                if kind.setting(IN_BOX).is_some() {
                    object.set(&kinds, IN_BOX, Value::Flag(true)).unwrap();
                }
                level.insert(&kinds, object).unwrap();
                Target::Object(id)
            };
            let shown = sections(&level, &kinds, &target).unwrap();
            let own = shown.last().unwrap();
            assert_eq!(own.title, title(kind.name()));
            let played = kind
                .settings()
                .filter(|it| plays(&level, kind.name(), &it.name));
            assert_eq!(own.entries.len(), played.count());
            for entry in shown.iter().flat_map(|section| &section.entries) {
                let text = match &entry.value {
                    Value::Lines(lines) => lines.join("\n"),
                    Value::Flag(_) => continue,
                    value => part_text(value, 0),
                };
                let back = typed(entry, 0, &text);
                assert_eq!(back.as_ref(), Ok(&entry.value), "{}", entry.label);
            }
        }
    }

    #[test]
    fn a_folder_is_written_without_empty_parts() {
        let id = ObjectId::new("mesh-aaaa").unwrap();
        let typed = Value::Text(" Lights // Upstairs/ ".to_string());
        let made = edit(&Target::Object(id.clone()), &Slot::Folder, Some(typed)).unwrap();
        let folder = Field::Folder("Lights/Upstairs".to_string());
        assert_eq!(made, Edit::Change(id, folder));
    }
}
