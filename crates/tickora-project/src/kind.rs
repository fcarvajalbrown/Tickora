use std::collections::BTreeMap;
use std::fmt::Display;

use tickora_core::path::AssetPath;

use crate::engine_kinds;
use crate::id::ObjectId;
use crate::json::Json;
use crate::line::Line;
use crate::number::Hundredths;
use crate::project::check_name;

pub const RESERVED_WORDS: [&str; 59] = [
    "as",
    "async",
    "await",
    "break",
    "call",
    "case",
    "catch",
    "const",
    "continue",
    "curry",
    "debug",
    "default",
    "do",
    "else",
    "eval",
    "export",
    "false",
    "fn",
    "for",
    "go",
    "goto",
    "if",
    "import",
    "in",
    "is",
    "is_def_fn",
    "is_def_var",
    "let",
    "loop",
    "match",
    "module",
    "new",
    "nil",
    "null",
    "package",
    "print",
    "private",
    "protected",
    "public",
    "return",
    "shared",
    "spawn",
    "static",
    "super",
    "switch",
    "sync",
    "this",
    "thread",
    "throw",
    "true",
    "try",
    "type_of",
    "until",
    "use",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Flag(bool),
    Whole(i64),
    Fixed(Hundredths),
    Real(f64),
    Color([f64; 3]),
    Vector([Hundredths; 3]),
    Text(String),
    Lines(Vec<String>),
    Unknown(Json),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Type {
    Flag,
    Whole {
        min: i64,
        max: i64,
    },
    Fixed {
        min: Hundredths,
        max: Hundredths,
    },
    Real {
        min: f64,
        max: f64,
    },
    Color,
    Vector {
        min: Hundredths,
        max: Hundredths,
    },
    Text,
    Lines {
        most: Option<usize>,
    },
    Choice(Vec<String>),
    Asset {
        endings: Vec<String>,
        optional: bool,
    },
    Object {
        kinds: Vec<String>,
        optional: bool,
    },
    Level,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    None,
    Centimetres,
    CentimetresASecond,
    Degrees,
    Seconds,
    Percent,
}

impl Unit {
    pub const ALL: [Unit; 5] = [
        Unit::Centimetres,
        Unit::CentimetresASecond,
        Unit::Degrees,
        Unit::Seconds,
        Unit::Percent,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Unit::None => "",
            Unit::Centimetres => "centimetres",
            Unit::CentimetresASecond => "centimetres a second",
            Unit::Degrees => "degrees",
            Unit::Seconds => "seconds",
            Unit::Percent => "percent",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub name: String,
    pub takes: Type,
    pub unit: Unit,
    pub default: Option<Value>,
    pub help: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub name: String,
    pub help: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answers {
    YesOrNo,
    Number,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub name: String,
    pub answers: Answers,
    pub help: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Kind {
    name: String,
    help: String,
    base: Option<String>,
    on: Vec<Line>,
    settings: BTreeMap<String, Setting>,
    events: Vec<Word>,
    actions: Vec<Word>,
    readings: Vec<Reading>,
    at_most: Option<usize>,
    stands_upright: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Kinds {
    world: Kind,
    kinds: BTreeMap<String, Kind>,
}

fn whole(json: &Json) -> Option<i64> {
    let Json::Number(text) = json else {
        return None;
    };
    let exact = 2f64.powi(53);
    text.parse().ok().or_else(|| {
        json.number()
            .filter(|n| n.fract() == 0.0 && n.abs() <= exact)
            .map(|n| n as i64)
    })
}

fn three<T>(json: &Json, read: impl Fn(&Json) -> Option<T>) -> Option<[T; 3]> {
    let Json::List(items) = json else {
        return None;
    };
    let [x, y, z] = items.as_slice() else {
        return None;
    };
    Some([read(x)?, read(y)?, read(z)?])
}

pub(crate) fn fixed(json: &Json) -> Option<Hundredths> {
    json.number().and_then(Hundredths::nearest)
}

pub(crate) fn vector(json: &Json) -> Option<[Hundredths; 3]> {
    three(json, fixed)
}

fn lines(json: &Json) -> Option<Vec<String>> {
    let Json::List(items) = json else {
        return None;
    };
    items
        .iter()
        .map(|item| item.text().map(str::to_string))
        .collect()
}

fn outside(min: impl Display, max: impl Display, found: impl Display) -> String {
    format!("should be from {min} to {max}, found {found}")
}

fn within<T: PartialOrd + Display>(value: T, min: T, max: T) -> Result<(), String> {
    if value >= min && value <= max {
        Ok(())
    } else {
        Err(outside(min, max, value))
    }
}

fn told(json: &Json) -> String {
    match json {
        Json::Number(text) if text.len() <= 40 => text.clone(),
        Json::List(items) => format!("a list of {}", items.len()),
        other => other.what().to_string(),
    }
}

impl Type {
    pub fn choice(names: &[&str]) -> Type {
        Type::Choice(names.iter().map(|name| name.to_string()).collect())
    }

    pub fn asset(endings: &[&str]) -> Type {
        Type::Asset {
            endings: endings.iter().map(|ending| ending.to_string()).collect(),
            optional: false,
        }
    }

    pub fn asset_or_none(endings: &[&str]) -> Type {
        Type::Asset {
            endings: endings.iter().map(|ending| ending.to_string()).collect(),
            optional: true,
        }
    }

    pub fn object_or_none(kinds: &[&str]) -> Type {
        Type::Object {
            kinds: kinds.iter().map(|kind| kind.to_string()).collect(),
            optional: true,
        }
    }

    pub(crate) fn anywhere() -> Type {
        Type::Fixed {
            min: Hundredths::MIN,
            max: Hundredths::MAX,
        }
    }

    pub fn wants(&self) -> &'static str {
        match self {
            Type::Flag => "true or false",
            Type::Whole { .. } => "a whole number",
            Type::Fixed { .. } | Type::Real { .. } => "a number",
            Type::Color => "a colour: three numbers for red, green and blue",
            Type::Vector { .. } => "three numbers for x, y and z",
            Type::Text => "text",
            Type::Lines { .. } => "a list of texts",
            Type::Choice(_) => "the name of a choice",
            Type::Asset { .. } => "the path of a file",
            Type::Object { .. } => "the id of an object",
            Type::Level => "the file of a level",
        }
    }

    pub fn read(&self, json: &Json) -> Result<Value, String> {
        let value = match self {
            Type::Flag => match json {
                Json::Flag(flag) => Some(Value::Flag(*flag)),
                _ => None,
            },
            Type::Whole { .. } => whole(json).map(Value::Whole),
            Type::Fixed { .. } => fixed(json).map(Value::Fixed),
            Type::Real { .. } => json.number().map(Value::Real),
            Type::Color => three(json, Json::number).map(Value::Color),
            Type::Vector { .. } => vector(json).map(Value::Vector),
            Type::Text
            | Type::Choice(_)
            | Type::Asset { .. }
            | Type::Object { .. }
            | Type::Level => json.text().map(|text| Value::Text(text.to_string())),
            Type::Lines { .. } => lines(json).map(Value::Lines),
        };
        let value = value.ok_or_else(|| self.unsuitable(json))?;
        self.accept(value)
    }

    fn unsuitable(&self, json: &Json) -> String {
        self.too_far(json)
            .unwrap_or_else(|| format!("should be {}, found {}", self.wants(), told(json)))
    }

    fn too_far(&self, json: &Json) -> Option<String> {
        let (min, max, numbers) = match (self, json) {
            (Type::Fixed { min, max }, number) => (min, max, std::slice::from_ref(number)),
            (Type::Vector { min, max }, Json::List(items)) if items.len() == 3 => {
                (min, max, items.as_slice())
            }
            _ => return None,
        };
        if !numbers.iter().all(|item| matches!(item, Json::Number(_))) {
            return None;
        }
        let far = numbers.iter().find(|number| fixed(number).is_none())?;
        Some(outside(min, max, told(far)))
    }

    pub fn accept(&self, value: Value) -> Result<Value, String> {
        match (self, &value) {
            (Type::Flag, Value::Flag(_)) | (Type::Text, Value::Text(_)) => {}
            (
                Type::Asset { optional: true, .. }
                | Type::Object { optional: true, .. }
                | Type::Level,
                Value::Text(text),
            ) if text.is_empty() => {}
            (Type::Lines { most }, Value::Lines(lines)) => {
                let breaks = lines.len().saturating_sub(1);
                let letters = breaks + lines.iter().map(|line| line.chars().count()).sum::<usize>();
                if let Some(most) = most.filter(|most| letters > *most) {
                    return Err(format!("is longer than {most} letters, found {letters}"));
                }
            }
            (Type::Object { .. }, Value::Text(text)) => {
                ObjectId::new(text)?;
            }
            (Type::Level, Value::Text(text)) => check_name(&AssetPath::new(text)?)?,
            (Type::Whole { min, max }, Value::Whole(number)) => within(*number, *min, *max)?,
            (Type::Fixed { min, max }, Value::Fixed(number)) => within(*number, *min, *max)?,
            (Type::Real { min, max }, Value::Real(number)) => within(*number, *min, *max)?,
            (Type::Color, Value::Color(parts)) => {
                for part in parts {
                    within(*part, 0.0, f64::from(f32::MAX))?;
                }
            }
            (Type::Vector { min, max }, Value::Vector(parts)) => {
                for part in parts {
                    within(*part, *min, *max)?;
                }
            }
            (Type::Choice(names), Value::Text(text)) => {
                if !names.contains(text) {
                    return Err(format!(
                        "should be one of {}, found {text:?}",
                        names.join(", ")
                    ));
                }
            }
            (Type::Asset { endings, .. }, Value::Text(text)) => {
                AssetPath::new(text)?;
                let lower = text.to_ascii_lowercase();
                if !endings.iter().any(|ending| lower.ends_with(ending)) {
                    let endings = endings.join(" or ");
                    return Err(format!("should end with {endings}, found {text:?}"));
                }
            }
            _ => return Err(format!("should be {}", self.wants())),
        }
        Ok(value.without_minus_zero())
    }
}

impl Value {
    fn without_minus_zero(self) -> Value {
        match self {
            Value::Real(number) => Value::Real(number + 0.0),
            Value::Color(parts) => Value::Color(parts.map(|part| part + 0.0)),
            other => other,
        }
    }

    pub fn to_json(&self) -> Json {
        let number = |text: String| Json::Number(text);
        match self {
            Value::Flag(flag) => Json::Flag(*flag),
            Value::Whole(value) => number(value.to_string()),
            Value::Fixed(value) => number(value.to_string()),
            Value::Real(value) => number(value.to_string()),
            Value::Color(parts) => {
                Json::List(parts.iter().map(|part| number(part.to_string())).collect())
            }
            Value::Vector(parts) => vector_json(parts),
            Value::Text(text) => Json::Text(text.clone()),
            Value::Lines(lines) => Json::List(lines.iter().cloned().map(Json::Text).collect()),
            Value::Unknown(json) => json.clone(),
        }
    }
}

pub(crate) fn vector_json(parts: &[Hundredths; 3]) -> Json {
    Json::List(
        parts
            .iter()
            .map(|part| Json::Number(part.to_string()))
            .collect(),
    )
}

pub(crate) fn is_plain_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.len() <= 40
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

impl Kind {
    pub fn new(name: &str, help: &str) -> Kind {
        Kind {
            name: name.to_string(),
            help: help.to_string(),
            base: None,
            on: Vec::new(),
            settings: BTreeMap::new(),
            events: Vec::new(),
            actions: Vec::new(),
            readings: Vec::new(),
            at_most: None,
            stands_upright: false,
        }
    }

    pub fn built_on(&self, name: &str, help: &str) -> Kind {
        let help = if help.is_empty() { &self.help } else { help };
        Kind {
            name: name.to_string(),
            help: help.to_string(),
            base: Some(self.base().to_string()),
            ..self.clone()
        }
    }

    pub fn base(&self) -> &str {
        self.base.as_deref().unwrap_or(&self.name)
    }

    pub fn on(&self) -> &[Line] {
        &self.on
    }

    pub(crate) fn runs(self, on: Vec<Line>) -> Kind {
        Kind { on, ..self }
    }

    pub(crate) fn set_default(&mut self, name: &str, json: &Json) -> Result<(), String> {
        let value = self.read(name, json)?;
        if let Some(setting) = self.settings.get_mut(name) {
            setting.default = Some(value);
        }
        Ok(())
    }

    pub fn needs(self, name: &str, takes: Type, unit: Unit, help: &str) -> Result<Kind, String> {
        self.with(name, takes, unit, None, help)
    }

    pub fn has(
        self,
        name: &str,
        takes: Type,
        unit: Unit,
        default: Value,
        help: &str,
    ) -> Result<Kind, String> {
        self.with(name, takes, unit, Some(default), help)
    }

    fn with(
        mut self,
        name: &str,
        takes: Type,
        unit: Unit,
        default: Option<Value>,
        help: &str,
    ) -> Result<Kind, String> {
        let place = format!("{:?} of the kind {:?}", name, self.name);
        if !is_plain_name(name) {
            return Err(format!("{place} should be small letters, digits and _"));
        }
        if self.settings.contains_key(name) {
            return Err(format!("{place} is there twice"));
        }
        let default = default
            .map(|value| takes.accept(value))
            .transpose()
            .map_err(|reason| format!("the default of {place} {reason}"))?;
        let setting = Setting {
            name: name.to_string(),
            takes,
            unit,
            default,
            help: help.to_string(),
        };
        self.settings.insert(name.to_string(), setting);
        Ok(self)
    }

    fn check_word<'a>(
        &self,
        what: &str,
        name: &str,
        mut taken: impl Iterator<Item = &'a str>,
    ) -> Result<(), String> {
        let place = format!("the {what} {name:?} of the kind {:?}", self.name);
        if !is_plain_name(name) {
            return Err(format!("{place} should be small letters, digits and _"));
        }
        if RESERVED_WORDS.contains(&name) {
            return Err(format!("{place} is a reserved word of the script language"));
        }
        if taken.any(|other| other == name) {
            return Err(format!("{place} is there twice"));
        }
        Ok(())
    }

    pub fn event(mut self, name: &str, help: &str) -> Result<Kind, String> {
        self.check_word("event", name, self.events.iter().map(|it| it.name.as_str()))?;
        self.events.push(Word::new(name, help));
        Ok(self)
    }

    pub fn action(mut self, name: &str, help: &str) -> Result<Kind, String> {
        self.check_word(
            "action",
            name,
            self.actions.iter().map(|it| it.name.as_str()),
        )?;
        self.actions.push(Word::new(name, help));
        Ok(self)
    }

    pub fn reading(mut self, name: &str, answers: Answers, help: &str) -> Result<Kind, String> {
        self.check_word(
            "reading",
            name,
            self.readings.iter().map(|it| it.name.as_str()),
        )?;
        self.readings.push(Reading {
            name: name.to_string(),
            answers,
            help: help.to_string(),
        });
        Ok(self)
    }

    pub fn at_most(mut self, count: usize) -> Kind {
        self.at_most = Some(count);
        self
    }

    pub fn upright(mut self) -> Kind {
        self.stands_upright = true;
        self
    }

    pub fn events(&self) -> &[Word] {
        &self.events
    }

    pub fn actions(&self) -> &[Word] {
        &self.actions
    }

    pub fn readings(&self) -> &[Reading] {
        &self.readings
    }

    pub fn is_working(&self) -> bool {
        !(self.events.is_empty() && self.actions.is_empty() && self.readings.is_empty())
    }

    pub(crate) fn check_turn(&self, turn: &[Hundredths; 3]) -> Result<(), String> {
        let [pitch, _, roll] = turn;
        if self.stands_upright && (*pitch, *roll) != (Hundredths::ZERO, Hundredths::ZERO) {
            return Err(format!(
                "stands upright and turns around its upright axis only, found pitch {pitch} and roll {roll}"
            ));
        }
        Ok(())
    }

    pub(crate) fn check_room(&self, there: impl FnOnce() -> usize) -> Result<(), String> {
        match self.at_most {
            Some(most) if there() >= most => Err(format!(
                "is one too many: a level holds up to {most} of the kind {:?}",
                self.base()
            )),
            _ => Ok(()),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn help(&self) -> &str {
        &self.help
    }

    pub fn setting(&self, name: &str) -> Option<&Setting> {
        self.settings.get(name)
    }

    pub(crate) fn known(&self, name: &str) -> Result<&Setting, String> {
        self.setting(name)
            .ok_or_else(|| format!("the kind {:?} has no setting {name:?}", self.name))
    }

    pub fn read(&self, name: &str, json: &Json) -> Result<Value, String> {
        self.known(name)?
            .takes
            .read(json)
            .map_err(|reason| format!("{name:?} {reason}"))
    }

    pub fn settings(&self) -> impl Iterator<Item = &Setting> {
        self.settings.values()
    }
}

impl Word {
    fn new(name: &str, help: &str) -> Word {
        Word {
            name: name.to_string(),
            help: help.to_string(),
        }
    }
}

pub(crate) const MAP_OF_LETTERS: &str = "tiles";

pub fn no_longer_played(kind: &str) -> Option<&'static str> {
    (kind == MAP_OF_LETTERS).then_some(
        "is a map of letters, which Tickora no longer plays. Build its rooms from placed pieces, \
         as in the cellar of a new game, then delete this object",
    )
}

impl Kinds {
    pub fn new(world: Kind) -> Kinds {
        Kinds {
            world,
            kinds: BTreeMap::new(),
        }
    }

    pub fn engine() -> Kinds {
        engine_kinds::all().expect("the engine's own kinds are valid")
    }

    pub fn add(&mut self, kind: Kind) -> Result<(), String> {
        if !is_plain_name(&kind.name) {
            return Err(format!(
                "the kind {:?} should be small letters, digits and _",
                kind.name
            ));
        }
        if self.kinds.contains_key(&kind.name) {
            return Err(format!(
                "there is a kind {:?} already; choose another name, for example \"my_{}\"",
                kind.name, kind.name
            ));
        }
        self.kinds.insert(kind.name.clone(), kind);
        Ok(())
    }

    pub(crate) fn forget(&mut self, name: &str) {
        self.kinds.remove(name);
    }

    pub fn world(&self) -> &Kind {
        &self.world
    }

    pub fn get(&self, name: &str) -> Option<&Kind> {
        self.kinds.get(name)
    }

    pub fn base_of<'a>(&'a self, name: &'a str) -> &'a str {
        self.get(name).map_or(name, Kind::base)
    }

    pub(crate) fn known(&self, name: &str) -> Result<&Kind, String> {
        self.get(name)
            .ok_or_else(|| format!("the kind {name:?} is not known here"))
    }

    pub fn iter(&self) -> impl Iterator<Item = &Kind> {
        self.kinds.values()
    }
}

pub const COLLISIONS: [&str; 5] = ["auto", "triangles", "convex", "box", "none"];
pub const COLLISION_PROFILES: [&str; 3] = ["block_all", "characters_only", "see_through"];
pub const PHYSICAL_MATERIALS: [&str; 5] = ["default", "wood", "stone", "metal", "flesh"];
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engine_brings_the_kinds_of_the_design() {
        let kinds = Kinds::engine();
        let names: Vec<&str> = kinds.iter().map(Kind::name).collect();
        assert_eq!(
            names,
            [
                "animated_mesh",
                "area",
                "arrival",
                "box_shape",
                "cart",
                "checkpoint",
                "creature",
                "cylinder_shape",
                "decal",
                "door",
                "drawer",
                "drips",
                "dust",
                "echo_zone",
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
                "mesh",
                "no_go_area",
                "note",
                "particles",
                "path_node",
                "point_light",
                "prefab",
                "rail",
                "rope",
                "save_place",
                "smoke",
                "sound",
                "sparks",
                "spot_light",
                "stair_shape",
                "start",
                "steam",
                "stick_area",
                "trigger",
                "trolley",
                "water",
                "wedge_shape",
                "wheel",
                "zoom_area"
            ]
        );
        for kind in kinds.iter().chain([kinds.world()]) {
            assert!(!kind.help().is_empty(), "{}", kind.name());
            for setting in kind.settings() {
                assert!(!setting.help.is_empty(), "{}", setting.name);
            }
            let words = kind.events().iter().chain(kind.actions());
            let words = words.map(|it| (&it.name, &it.help));
            let readings = kind.readings().iter().map(|it| (&it.name, &it.help));
            for (name, help) in words.chain(readings) {
                assert!(!name.is_empty() && !help.is_empty(), "{name}");
            }
        }
    }

    #[test]
    fn a_game_cannot_add_a_kind_that_would_not_work() {
        let mut kinds = Kinds::engine();
        assert!(kinds.add(Kind::new("mesh", "again")).is_err());
        assert!(kinds.add(Kind::new("Big Monster", "bad name")).is_err());
        assert!(kinds.add(Kind::new("ghost", "It hunts")).is_ok());
        let range = Type::Whole { min: 1, max: 5 };
        let low = Value::Whole(0);
        let kind = Kind::new("door", "A door");
        assert!(
            kind.clone()
                .has("speed", range.clone(), Unit::None, low, "")
                .is_err()
        );
        let once = kind.needs("speed", range.clone(), Unit::None, "").unwrap();
        assert!(once.needs("speed", range, Unit::None, "").is_err());
    }

    #[test]
    fn a_kind_refuses_a_word_twice_and_a_word_of_the_script_language() {
        let door = Kind::new("door", "A door")
            .event("opened", "")
            .and_then(|kind| kind.action("open", ""))
            .and_then(|kind| kind.reading("is_open", Answers::YesOrNo, ""))
            .unwrap();
        assert!(door.is_working() && !Kind::new("wall", "").is_working());
        let again = [
            door.clone().event("opened", ""),
            door.clone().action("open", ""),
            door.clone().reading("is_open", Answers::Number, ""),
        ];
        for refused in again {
            assert!(refused.unwrap_err().ends_with("is there twice"));
        }
        assert!(door.clone().action("opened", "").is_ok());
        for word in RESERVED_WORDS {
            let said = door.clone().action(word, "").unwrap_err();
            assert!(said.ends_with("is a reserved word of the script language"));
            assert!(door.clone().event(word, "").is_err());
            assert!(door.clone().reading(word, Answers::YesOrNo, "").is_err());
        }
        assert!(door.action("Slam it", "").is_err());
    }

    #[test]
    fn a_setting_can_name_an_object_a_file_or_nothing() {
        let key = Type::object_or_none(&["key"]);
        let sound = Type::asset_or_none(&[".wav"]);
        let read = |takes: &Type, text: &str| takes.read(&Json::Text(text.to_string()));
        for (takes, good, bad) in [(&key, "key-x7mp", "The key"), (&sound, "a.wav", "a.txt")] {
            assert_eq!(read(takes, good), Ok(Value::Text(good.to_string())));
            assert_eq!(read(takes, ""), Ok(Value::Text(String::new())));
            assert!(read(takes, bad).is_err());
        }
        assert!(read(&Type::asset(&[".wav"]), "").is_err());
        assert!(
            key.read(&Json::Null)
                .unwrap_err()
                .contains("the id of an object")
        );
    }

    #[test]
    fn lines_can_have_a_longest_length_counted_in_letters() {
        let takes = Type::Lines { most: Some(5) };
        let lines = |texts: &[&str]| Value::Lines(texts.iter().map(|it| it.to_string()).collect());
        for good in [lines(&[]), lines(&["ñandú"]), lines(&["ab", "cd"])] {
            assert!(takes.accept(good).is_ok());
        }
        assert_eq!(
            takes.accept(lines(&["abc", "de"])).unwrap_err(),
            "is longer than 5 letters, found 6"
        );
    }

    #[test]
    fn a_number_out_of_range_is_told_apart_from_no_number() {
        let kinds = Kinds::engine();
        let said = |kind: &str, name: &str, text: &str| {
            let json = Json::parse(text).unwrap();
            let kind = kinds.get(kind).unwrap();
            kind.read(name, &json).unwrap_err()
        };
        let radius = |text: &str| said("point_light", "attenuation_radius", text);
        for far in ["1000000000", "1e999"] {
            assert_eq!(
                radius(far),
                format!("\"attenuation_radius\" should be from 0.01 to 10000000, found {far}")
            );
        }
        assert!(radius("\"far\"").ends_with("should be a number, found text"));
        let size = |text: &str| said("area", "size", text);
        assert_eq!(
            size("[1, 1000000000, 1]"),
            "\"size\" should be from 0.01 to 10000000, found 1000000000"
        );
        for bad in ["[1, 2]", "[1, 1000000000, null]", "3"] {
            assert!(size(bad).contains("three numbers"), "{bad}");
        }
    }

    #[test]
    fn whole_numbers_may_be_written_with_a_point() {
        let range = Type::Whole { min: 0, max: 1_000 };
        for text in ["200", "200.0", "2e2"] {
            let json = Json::Number(text.to_string());
            assert_eq!(range.read(&json), Ok(Value::Whole(200)));
        }
        assert!(range.read(&Json::Number("1.5".to_string())).is_err());
    }

    #[test]
    fn a_value_that_is_not_a_number_is_refused() {
        let light = Type::Real { min: 0.0, max: 1.0 };
        assert!(light.accept(Value::Real(f64::NAN)).is_err());
        assert!(Type::Color.accept(Value::Color([0.0, -1.0, 0.0])).is_err());
    }
}
