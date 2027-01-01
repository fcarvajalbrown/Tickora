use std::collections::BTreeMap;
use std::path::Path;

use crate::described::{
    chosen, list, name, name_of, needed, needed_number, nothing_else, number, number_json, plain,
    text, unknown_members, yes_or_no,
};
use crate::engine_kinds::SOUNDS;
use crate::error::{LevelError, Warning};
use crate::folder::files_described;
use crate::json::Json;
use crate::kind::Type;
use crate::number::Hundredths;
use crate::project::Project;
use crate::read::{self, Members};
use crate::text_file::texts_described;
use crate::write;

pub const METER_FOLDER: &str = "meters/";
pub const METER_ENDING: &str = ".meter.json";
pub const MOST_METERS: usize = 16;
pub const MOST_MARKS: usize = 16;
pub const METER_MEMBERS: [(&str, &str); 9] = [
    ("label", "its name on the screen, needed"),
    ("from", "its lowest number; usually 0"),
    ("to", "its highest number; usually 100"),
    ("starts_at", "where it begins; usually its lowest number"),
    (
        "moves",
        "what moves it, by how much a second: a list of {\"while\": \"in_the_dark\", \"by\": 0.5}; while is always, in_the_dark, in_the_light, running, lamp_is_on, creature_near with \"within\" in cm, hunted, in_water with his feet, or under_water with his eyes",
    ),
    (
        "marks",
        "what happens when it passes a number: a list of {\"at\": 80, \"going\": \"up\", \"run\": \"tremble\", \"once\": true}; \"ends\" with an ending in place of \"run\"",
    ),
    (
        "shows",
        "effects that grow with it: a list of {\"effect\": \"dark_edges\", \"from\": 50, \"to\": 100, \"strength\": 80}; effect is dark_edges, grain, less_colour, or sound with \"file\"",
    ),
    ("on_screen", "never, when_it_moves or always; usually never"),
    (
        "is_the_lamp",
        "true for the one meter that is the lamp's charge",
    ),
];
const MOST_MOVES: usize = 16;
const MOST_SHOWN: usize = 16;
pub(crate) const FORMAT: &str = "tickora-meter";
pub(crate) const VERSION: u32 = 0;
const ANY: [Hundredths; 2] = [Hundredths::MIN, Hundredths::MAX];
const FULL: Hundredths = Hundredths::whole(100);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum While {
    Always,
    InTheDark,
    InTheLight,
    Running,
    LampIsOn,
    CreatureNear,
    Hunted,
    InWater,
    UnderWater,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Going {
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    DarkEdges,
    Grain,
    LessColour,
    Sound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnScreen {
    Never,
    WhenItMoves,
    Always,
}

pub const WHILES: [(&str, While); 9] = [
    ("always", While::Always),
    ("in_the_dark", While::InTheDark),
    ("in_the_light", While::InTheLight),
    ("running", While::Running),
    ("lamp_is_on", While::LampIsOn),
    ("creature_near", While::CreatureNear),
    ("hunted", While::Hunted),
    ("in_water", While::InWater),
    ("under_water", While::UnderWater),
];
pub const GOINGS: [(&str, Going); 2] = [("up", Going::Up), ("down", Going::Down)];
pub const EFFECTS: [(&str, Effect); 4] = [
    ("dark_edges", Effect::DarkEdges),
    ("grain", Effect::Grain),
    ("less_colour", Effect::LessColour),
    ("sound", Effect::Sound),
];
pub const ON_SCREEN: [(&str, OnScreen); 3] = [
    ("never", OnScreen::Never),
    ("when_it_moves", OnScreen::WhenItMoves),
    ("always", OnScreen::Always),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    pub when: While,
    pub within: Hundredths,
    pub by: Hundredths,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Then {
    Run(String),
    Ends(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub at: Hundredths,
    pub going: Going,
    pub then: Then,
    pub once: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Show {
    pub effect: Effect,
    pub file: String,
    pub from: Hundredths,
    pub to: Hundredths,
    pub strength: Hundredths,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Meter {
    pub label: String,
    pub from: Hundredths,
    pub to: Hundredths,
    pub starts_at: Hundredths,
    pub moves: Vec<Move>,
    pub marks: Vec<Mark>,
    pub shows: Vec<Show>,
    pub on_screen: OnScreen,
    pub is_the_lamp: bool,
    extra: BTreeMap<String, Json>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meters(BTreeMap<String, Meter>);

pub fn meter_file(name: &str) -> String {
    format!("{METER_FOLDER}{name}{METER_ENDING}")
}

impl Move {
    fn read(json: &Json) -> Result<Move, String> {
        let mut members = Members::of(json)?;
        let when = chosen("while", members.text("while")?, &WHILES)?;
        let near = [Hundredths::ZERO, Hundredths::MAX];
        let within = number(&mut members, "within", near, Hundredths::ZERO)?;
        let by = needed_number(&mut members, "by", ANY)?;
        nothing_else(members)?;
        match (when == While::CreatureNear, within > Hundredths::ZERO) {
            (true, false) => Err("\"creature_near\" needs \"within\", in cm".to_string()),
            (false, true) => Err("\"within\" goes only with \"creature_near\"".to_string()),
            _ => Ok(Move { when, within, by }),
        }
    }

    fn to_json(&self) -> Json {
        let mut members = write::Members::default();
        members.add_text("while", name_of(self.when, &WHILES));
        if self.within > Hundredths::ZERO {
            members.add("within", number_json(self.within));
        }
        members.add("by", number_json(self.by));
        members.finish(&BTreeMap::new())
    }
}

impl Mark {
    fn read(json: &Json) -> Result<Mark, String> {
        let mut members = Members::of(json)?;
        let at = needed_number(&mut members, "at", ANY)?;
        let going = chosen("going", members.text("going")?, &GOINGS)?;
        let run = name(&mut members, "run")?;
        let ends = members.text("ends")?.to_string();
        let once = members.flag("once")?;
        nothing_else(members)?;
        let then = match (run.is_empty(), ends.is_empty()) {
            (false, true) => Then::Run(run),
            (true, false) => Then::Ends(ends),
            _ => return Err("needs either \"run\" or \"ends\"".to_string()),
        };
        Ok(Mark {
            at,
            going,
            then,
            once,
        })
    }

    fn to_json(&self) -> Json {
        let mut members = write::Members::default();
        members.add("at", number_json(self.at));
        members.add_text("going", name_of(self.going, &GOINGS));
        match &self.then {
            Then::Run(function) => members.add_text("run", function),
            Then::Ends(ending) => members.add_text("ends", ending),
        }
        if self.once {
            members.add("once", Json::Flag(true));
        }
        members.finish(&BTreeMap::new())
    }
}

impl Show {
    fn read(json: &Json) -> Result<Show, String> {
        let mut members = Members::of(json)?;
        let effect = chosen("effect", members.text("effect")?, &EFFECTS)?;
        let file = text(&mut members, "file", &Type::asset_or_none(&SOUNDS))?;
        let from = needed_number(&mut members, "from", ANY)?;
        let to = needed_number(&mut members, "to", ANY)?;
        let percent = [Hundredths::ZERO, FULL];
        let strength = number(&mut members, "strength", percent, FULL)?;
        nothing_else(members)?;
        match (effect == Effect::Sound, file.is_empty()) {
            (true, true) => return Err("\"sound\" needs \"file\"".to_string()),
            (false, false) => return Err("\"file\" goes only with \"sound\"".to_string()),
            _ => {}
        }
        if from == to {
            return Err(format!("goes from {from} to {to}, so it never grows"));
        }
        Ok(Show {
            effect,
            file,
            from,
            to,
            strength,
        })
    }

    fn to_json(&self) -> Json {
        let mut members = write::Members::default();
        members.add_text("effect", name_of(self.effect, &EFFECTS));
        members.add_text("file", &self.file);
        members.add("from", number_json(self.from));
        members.add("to", number_json(self.to));
        if self.strength != FULL {
            members.add("strength", number_json(self.strength));
        }
        members.finish(&BTreeMap::new())
    }
}

impl Meter {
    pub fn new(label: &str) -> Meter {
        Meter {
            label: label.to_string(),
            from: Hundredths::ZERO,
            to: FULL,
            starts_at: Hundredths::ZERO,
            moves: Vec::new(),
            marks: Vec::new(),
            shows: Vec::new(),
            on_screen: OnScreen::Never,
            is_the_lamp: false,
            extra: BTreeMap::new(),
        }
    }

    pub fn read(bytes: &[u8]) -> Result<Meter, LevelError> {
        let json = read::parse(bytes)?;
        if let Some(name) = json.repeated_name() {
            return Err(LevelError::new(format!("has {name:?} twice")));
        }
        Meter::from_json(&json).map_err(LevelError::new)
    }

    fn from_json(json: &Json) -> Result<Meter, String> {
        let mut members = Members::of(json)?;
        read::check_format(members.need("format")?, FORMAT, VERSION, "meter")?;
        let label = needed(&mut members, "label", &Type::Text)?;
        let from = number(&mut members, "from", ANY, Hundredths::ZERO)?;
        let to = number(&mut members, "to", ANY, FULL)?;
        if from >= to {
            return Err(format!(
                "\"from\" is {from}, not below \"to\", which is {to}"
            ));
        }
        let starts_at = number(&mut members, "starts_at", [from, to], from)?;
        let on_screen = match members.text("on_screen")? {
            "" => OnScreen::Never,
            found => chosen("on_screen", found, &ON_SCREEN)?,
        };
        let meter = Meter {
            label,
            from,
            to,
            starts_at,
            moves: list(&mut members, "moves", MOST_MOVES, Move::read)?,
            marks: list(&mut members, "marks", MOST_MARKS, Mark::read)?,
            shows: list(&mut members, "shows", MOST_SHOWN, Show::read)?,
            on_screen,
            is_the_lamp: yes_or_no(&mut members, "is_the_lamp", false)?,
            extra: members.rest(),
        };
        let marks = meter.marks.iter().map(|mark| ("marks", mark.at));
        let shows = meter.shows.iter();
        let shows = shows.flat_map(|show| [("shows", show.from), ("shows", show.to)]);
        for (list, at) in marks.chain(shows) {
            if at < from || at > to {
                return Err(format!(
                    "{list:?} names {at}, outside the meter, which goes from {from} to {to}"
                ));
            }
        }
        Ok(meter)
    }

    pub fn write(&self) -> String {
        let mut members = write::Members::default();
        members.add("format", Json::Text(format!("{FORMAT} {VERSION}")));
        members.add_text("label", &self.label);
        members.add("from", number_json(self.from));
        members.add("to", number_json(self.to));
        members.add("starts_at", number_json(self.starts_at));
        let mut add = |name: &str, items: Vec<Json>| {
            if !items.is_empty() {
                members.add(name, Json::List(items));
            }
        };
        add("moves", self.moves.iter().map(Move::to_json).collect());
        add("marks", self.marks.iter().map(Mark::to_json).collect());
        add("shows", self.shows.iter().map(Show::to_json).collect());
        if self.on_screen != OnScreen::Never {
            members.add_text("on_screen", name_of(self.on_screen, &ON_SCREEN));
        }
        if self.is_the_lamp {
            members.add("is_the_lamp", Json::Flag(true));
        }
        members.finish(&self.extra).print()
    }
}

impl Meter {
    pub fn is_moved_by_water(&self) -> bool {
        let wet = |it: &Move| matches!(it.when, While::InWater | While::UnderWater);
        self.moves.iter().any(wet)
    }
}

impl Meters {
    pub fn without_water(mut self) -> Meters {
        self.0.retain(|_, meter| !meter.is_moved_by_water());
        self
    }

    pub fn add(&mut self, name: &str, meter: Meter) -> Result<(), String> {
        let name = plain("the name of a meter", name)?;
        if self.0.len() >= MOST_METERS && !self.0.contains_key(&name) {
            return Err(format!("a project holds up to {MOST_METERS} meters"));
        }
        let mut others = self.0.iter().filter(|(other, _)| **other != name);
        if meter.is_the_lamp
            && let Some((other, _)) = others.find(|(_, other)| other.is_the_lamp)
        {
            return Err(format!(
                "\"is_the_lamp\" is said by {} already, and there is one lamp",
                meter_file(other)
            ));
        }
        self.0.insert(name, meter);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&Meter> {
        self.0.get(name)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &Meter)> {
        self.0.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Meters {
    fn take(&mut self, name: &str, bytes: &[u8]) -> Result<Vec<String>, String> {
        let meter = Meter::read(bytes).map_err(|error| error.to_string())?;
        let unknown = unknown_members(&meter.extra);
        self.add(name, meter)?;
        Ok(unknown)
    }
}

pub fn project_meters(root: &Path) -> (Meters, Vec<Warning>) {
    let mut meters = Meters::default();
    let take = |name: &str, bytes: &[u8]| meters.take(name, bytes);
    let warnings = files_described(root, METER_FOLDER, METER_ENDING, take);
    (meters, warnings)
}

pub fn meters_of(project: &Project) -> (Meters, Vec<Warning>) {
    let mut meters = Meters::default();
    let take = |name: &str, bytes: &[u8]| meters.take(name, bytes);
    let warnings = texts_described(project, METER_FOLDER, METER_ENDING, take);
    (meters, warnings)
}
