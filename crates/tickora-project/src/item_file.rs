use std::collections::BTreeMap;
use std::path::Path;

use crate::described::{
    list, name, needed, needed_number, nothing_else, number, number_json, plain, text, texts_json,
    unknown_members, value, yes_or_no,
};
use crate::engine_kinds::{MODELS, SOUNDS};
use crate::error::{LevelError, Warning};
use crate::folder::files_described;
use crate::json::Json;
use crate::kind::{Type, Value};
use crate::meter_file::Meters;
use crate::number::Hundredths;
use crate::project::Project;
use crate::read::{self, Members};
use crate::text_file::texts_described;
use crate::write;

pub const ITEM_FOLDER: &str = "items/";
pub const ITEM_ENDING: &str = ".item.json";
pub const MOST_ITEMS: usize = 256;
pub const MOST_IN_A_PLACE: u32 = 99;
pub const LONGEST_ITEM_TEXT: usize = 400;
pub const ITEM_MEMBERS: [(&str, &str); 11] = [
    ("label", "its name on the screen, needed"),
    ("text", "what the pack says about it, up to 400 letters"),
    (
        "model",
        "a GLB or glTF file in the assets folder, such as \"meshes/fuse.glb\", needed",
    ),
    (
        "at_most",
        "how many fit in one place of the pack, 1 to 99; usually 1",
    ),
    ("can_drop", "true or false; usually true"),
    (
        "gives",
        "what using it adds to meters: a list of {\"meter\": \"fear\", \"by\": -20}",
    ),
    (
        "made_from",
        "pairs of items it is made from: a list of {\"of\": [\"rag\", \"bottle\"], \"keeps\": [\"rag\"]}; keeps names what is not used up",
    ),
    ("run", "the name of a function that runs when it is used"),
    (
        "on_made",
        "the name of a function that runs when it was made from others",
    ),
    (
        "sound",
        "a sound file in the assets folder, heard when it is used",
    ),
    (
        "loudness",
        "how far that sound carries, 0 to 100; usually 5",
    ),
];
const MOST_PAIRS: usize = 16;
const MOST_GIVEN: usize = 16;
pub(crate) const FORMAT: &str = "tickora-item";
pub(crate) const VERSION: u32 = 0;
const LOUDNESS: Hundredths = Hundredths::whole(5);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gives {
    pub meter: String,
    pub by: Hundredths,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pair {
    pub of: [String; 2],
    pub keeps: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub label: String,
    pub text: String,
    pub model: String,
    pub at_most: u32,
    pub can_drop: bool,
    pub gives: Vec<Gives>,
    pub made_from: Vec<Pair>,
    pub run: String,
    pub on_made: String,
    pub sound: String,
    pub loudness: Hundredths,
    extra: BTreeMap<String, Json>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Items(BTreeMap<String, Item>);

pub fn item_file(name: &str) -> String {
    format!("{ITEM_FOLDER}{name}{ITEM_ENDING}")
}

impl Gives {
    fn read(json: &Json) -> Result<Gives, String> {
        let mut members = Members::of(json)?;
        let meter = plain("meter", members.text("meter")?)?;
        let by = needed_number(&mut members, "by", [Hundredths::MIN, Hundredths::MAX])?;
        nothing_else(members)?;
        if by == Hundredths::ZERO {
            return Err("\"by\" is 0, so it gives nothing".to_string());
        }
        Ok(Gives { meter, by })
    }

    fn to_json(&self) -> Json {
        let mut members = write::Members::default();
        members.add_text("meter", &self.meter);
        members.add("by", number_json(self.by));
        members.finish(&BTreeMap::new())
    }
}

impl Pair {
    pub fn new(of: [&str; 2], keeps: &[&str]) -> Result<Pair, String> {
        let pair = Pair {
            of: [plain("of", of[0])?, plain("of", of[1])?],
            keeps: keeps.iter().map(|name| name.to_string()).collect(),
        };
        let mut left = pair.of.to_vec();
        for kept in &pair.keeps {
            let Some(at) = left.iter().position(|name| name == kept) else {
                return Err(format!(
                    "\"keeps\" names {kept:?}, which is not left among {}",
                    pair.shown()
                ));
            };
            left.remove(at);
        }
        Ok(pair)
    }

    fn read(json: &Json) -> Result<Pair, String> {
        let mut members = Members::of(json)?;
        let names = |json: &Json| {
            let name = json.text();
            name.map(str::to_string)
                .ok_or_else(|| format!("should be the name of an item, found {}", json.what()))
        };
        let of = list(&mut members, "of", 2, names)?;
        let keeps = list(&mut members, "keeps", 2, names)?;
        nothing_else(members)?;
        let [first, second] = of.as_slice() else {
            return Err("needs \"of\", the names of two items".to_string());
        };
        let keeps: Vec<&str> = keeps.iter().map(String::as_str).collect();
        Pair::new([first, second], &keeps)
    }

    fn to_json(&self) -> Json {
        let mut members = write::Members::default();
        members.add("of", texts_json(&self.of));
        if !self.keeps.is_empty() {
            members.add("keeps", texts_json(&self.keeps));
        }
        members.finish(&BTreeMap::new())
    }

    pub fn is_of(&self, one: &str, other: &str) -> bool {
        let [first, second] = &self.of;
        (first == one && second == other) || (first == other && second == one)
    }

    pub fn taken(&self) -> Vec<&str> {
        let mut taken: Vec<&str> = self.of.iter().map(String::as_str).collect();
        for kept in &self.keeps {
            if let Some(at) = taken.iter().position(|name| name == kept) {
                taken.remove(at);
            }
        }
        taken
    }

    fn shown(&self) -> String {
        format!("{} and {}", self.of[0], self.of[1])
    }
}

impl Item {
    pub fn new(label: &str, model: &str) -> Item {
        Item {
            label: label.to_string(),
            text: String::new(),
            model: model.to_string(),
            at_most: 1,
            can_drop: true,
            gives: Vec::new(),
            made_from: Vec::new(),
            run: String::new(),
            on_made: String::new(),
            sound: String::new(),
            loudness: LOUDNESS,
            extra: BTreeMap::new(),
        }
    }

    pub fn read(bytes: &[u8]) -> Result<Item, LevelError> {
        let json = read::parse(bytes)?;
        if let Some(name) = json.repeated_name() {
            return Err(LevelError::new(format!("has {name:?} twice")));
        }
        Item::from_json(&json).map_err(LevelError::new)
    }

    fn from_json(json: &Json) -> Result<Item, String> {
        let mut members = Members::of(json)?;
        read::check_format(members.need("format")?, FORMAT, VERSION, "item")?;
        let label = needed(&mut members, "label", &Type::Text)?;
        let words = text(&mut members, "text", &Type::Text)?;
        let letters = words.chars().count();
        if letters > LONGEST_ITEM_TEXT {
            return Err(format!(
                "\"text\" is longer than {LONGEST_ITEM_TEXT} letters, found {letters}"
            ));
        }
        let model = needed(&mut members, "model", &Type::asset(&MODELS))?;
        let places = Type::Whole {
            min: 1,
            max: MOST_IN_A_PLACE.into(),
        };
        let at_most = match value(&mut members, "at_most", &places)? {
            Some(Value::Whole(count)) => u32::try_from(count).unwrap_or(MOST_IN_A_PLACE),
            _ => 1,
        };
        let percent = [Hundredths::ZERO, Hundredths::whole(100)];
        let item = Item {
            label,
            text: words,
            model,
            at_most,
            can_drop: yes_or_no(&mut members, "can_drop", true)?,
            gives: list(&mut members, "gives", MOST_GIVEN, Gives::read)?,
            made_from: list(&mut members, "made_from", MOST_PAIRS, Pair::read)?,
            run: name(&mut members, "run")?,
            on_made: name(&mut members, "on_made")?,
            sound: text(&mut members, "sound", &Type::asset_or_none(&SOUNDS))?,
            loudness: number(&mut members, "loudness", percent, LOUDNESS)?,
            extra: members.rest(),
        };
        if !item.on_made.is_empty() && item.made_from.is_empty() {
            return Err("has \"on_made\", but nothing under \"made_from\"".to_string());
        }
        Ok(item)
    }

    pub fn write(&self) -> String {
        let mut members = write::Members::default();
        members.add("format", Json::Text(format!("{FORMAT} {VERSION}")));
        members.add_text("label", &self.label);
        members.add_text("text", &self.text);
        members.add_text("model", &self.model);
        if self.at_most != 1 {
            members.add("at_most", Value::Whole(self.at_most.into()).to_json());
        }
        if !self.can_drop {
            members.add("can_drop", Json::Flag(false));
        }
        if !self.gives.is_empty() {
            let gives = self.gives.iter().map(Gives::to_json);
            members.add("gives", Json::List(gives.collect()));
        }
        if !self.made_from.is_empty() {
            let pairs = self.made_from.iter().map(Pair::to_json);
            members.add("made_from", Json::List(pairs.collect()));
        }
        members.add_text("run", &self.run);
        members.add_text("on_made", &self.on_made);
        members.add_text("sound", &self.sound);
        if self.loudness != LOUDNESS {
            members.add("loudness", number_json(self.loudness));
        }
        members.finish(&self.extra).print()
    }

    pub fn can_be_used(&self) -> bool {
        !self.gives.is_empty() || !self.run.is_empty()
    }
}

impl Items {
    pub fn add(&mut self, name: &str, item: Item) -> Result<(), String> {
        let name = plain("the name of an item", name)?;
        if self.0.len() >= MOST_ITEMS && !self.0.contains_key(&name) {
            return Err(format!("a project holds up to {MOST_ITEMS} items"));
        }
        self.0.insert(name, item);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&Item> {
        self.0.get(name)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &Item)> {
        self.0.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn made_of(&self, one: &str, other: &str) -> Option<(&str, &Pair)> {
        let pairs = self.0.iter().flat_map(|(name, item)| {
            let pairs = item.made_from.iter();
            pairs.map(move |pair| (name.as_str(), pair))
        });
        let mut found = pairs.filter(|(_, pair)| pair.is_of(one, other));
        let first = found.next();
        first.filter(|_| found.next().is_none())
    }

    pub fn warnings(&self, meters: &Meters) -> Vec<Warning> {
        let mut told = Vec::new();
        let mut known: Vec<(&str, &Pair)> = Vec::new();
        for (name, item) in &self.0 {
            let mut warn = |reason: String| {
                told.push(Warning {
                    object: None,
                    reason: format!("{}: {reason}", item_file(name)),
                });
            };
            for given in &item.gives {
                if meters.get(&given.meter).is_none() {
                    warn(format!(
                        "gives to the meter {:?}, which is not in this project",
                        given.meter
                    ));
                }
            }
            for pair in &item.made_from {
                for part in &pair.of {
                    if !self.0.contains_key(part) {
                        warn(format!(
                            "is made from {part:?}, which is no item of this project"
                        ));
                    }
                }
                let [first, second] = &pair.of;
                let mut before = known.iter();
                if let Some((other, _)) = before.find(|(_, it)| it.is_of(first, second)) {
                    warn(format!(
                        "is made from {}, and so is {}; neither works",
                        pair.shown(),
                        item_file(other)
                    ));
                }
                known.push((name.as_str(), pair));
            }
        }
        told
    }
}

pub fn missing_item(items: &Items, warnings: &[Warning], name: &str) -> Option<String> {
    if items.get(name).is_some() {
        return None;
    }
    let file = item_file(name);
    let unread = warnings.iter().find(|it| it.reason.starts_with(&file));
    let reason = unread.map(|it| it.reason.clone());
    Some(reason.unwrap_or_else(|| format!("There is no {file} in this project")))
}

impl Items {
    fn take(&mut self, name: &str, bytes: &[u8]) -> Result<Vec<String>, String> {
        let item = Item::read(bytes).map_err(|error| error.to_string())?;
        let unknown = unknown_members(&item.extra);
        self.add(name, item)?;
        Ok(unknown)
    }
}

pub fn project_items(root: &Path) -> (Items, Vec<Warning>) {
    let mut items = Items::default();
    let take = |name: &str, bytes: &[u8]| items.take(name, bytes);
    let warnings = files_described(root, ITEM_FOLDER, ITEM_ENDING, take);
    (items, warnings)
}

pub fn items_of(project: &Project) -> (Items, Vec<Warning>) {
    let mut items = Items::default();
    let take = |name: &str, bytes: &[u8]| items.take(name, bytes);
    let warnings = texts_described(project, ITEM_FOLDER, ITEM_ENDING, take);
    (items, warnings)
}
