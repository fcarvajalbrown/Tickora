use serde::{Deserialize, Serialize};
use tickora_core::console::{IS_BUILT_IN, Line, Word};
use tickora_core::ecs::World;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::path::AssetPath;
use tickora_project::{Hundredths, Meters, Then, level_name};
use tickora_script::{Kept, Thing};

use crate::crossing::Crossing;
use crate::events::hash_text;
use crate::functions::Scripts;
use crate::meter::MeterStates;
use crate::plan::Row;
use crate::stages::Objects;

pub(crate) const BENT: &str = "bent_by_the_console";
pub const OF_A_SCRIPT: &str = "console_";
pub const AFTER_THE_NAME: &str = "console";
const DONE: &str = "done";
const ENDED: &str = "the game has ended; start again first";
const ON_OR_OFF: [&str; 2] = ["on", "off"];

const WORDS: [(&str, &str, &str); 14] = [
    (
        "level",
        "LEVEL [ARRIVAL]",
        "Goes to a level, and there to an arrival",
    ),
    ("go", "OBJECT", "Puts the player where a placed object is"),
    ("give", "ITEM [COUNT]", "Puts an item into the pack"),
    ("take", "ITEM [COUNT]", "Takes an item out of the pack"),
    ("act", "OBJECT ACTION", "Does an action of a placed object"),
    (
        "run",
        "FUNCTION [OBJECT]",
        "Runs a function of the scripts, for an object or the level",
    ),
    (
        "read",
        "OBJECT [READING]",
        "Says what an object answers, or all its readings",
    ),
    (
        "value",
        "NAME [VALUE]",
        "Says or sets a value that scripts keep; alone it lists them",
    ),
    (
        "meter",
        "[METER] [VALUE]",
        "Says or sets a meter; alone it lists them",
    ),
    (
        "fly",
        "[on|off]",
        "Flies where the player looks; walls still stop him",
    ),
    ("noclip", "[on|off]", "Flies through walls"),
    ("freeze", "[on|off]", "Every creature stands still"),
    ("where", "", "Says where the player stands and looks"),
    (
        "objects",
        "[PART OF A NAME]",
        "Lists the placed objects and their kinds",
    ),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bent {
    pub flies: bool,
    pub through_walls: bool,
    pub creatures_stand: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Nothing,
    StandAt(Location),
    FindAFooting,
}

pub struct Here<'a> {
    pub world: &'a mut World,
    pub meters: &'a Meters,
    pub levels: &'a [AssetPath],
    pub feet: Location,
    pub yaw: i32,
}

impl Bent {
    pub(crate) fn hash_into(self, hasher: &mut StateHasher) {
        if self != Bent::default() {
            hash_text(hasher, BENT);
            hasher.write_bool(self.flies);
            hasher.write_bool(self.through_walls);
            hasher.write_bool(self.creatures_stand);
        }
    }
}

pub fn words_of_the_level() -> Vec<Word> {
    if !IS_BUILT_IN {
        return Vec::new();
    }
    WORDS
        .iter()
        .map(|(name, takes, about)| Word::new(name, takes, about))
        .collect()
}

pub fn words_of_the_scripts(scripts: &Scripts) -> Vec<Word> {
    if !IS_BUILT_IN {
        return Vec::new();
    }
    let names = scripts.names().into_iter();
    let ours = names.filter_map(|name| {
        let short = name.strip_prefix(OF_A_SCRIPT)?;
        Some(Word::new(
            short,
            "[WORDS]",
            "A function of this game's scripts",
        ))
    });
    ours.collect()
}

fn shown(value: &Kept) -> String {
    match value {
        Kept::Flag(flag) => (if *flag { "yes" } else { "no" }).to_string(),
        Kept::Whole(whole) => whole.to_string(),
        Kept::Hundredths(count) => {
            Hundredths::new(*count).map_or_else(|| count.to_string(), |it| it.to_string())
        }
        Kept::Text(text) => format!("\"{text}\""),
        Kept::Thing(thing) => format!("{thing:?}"),
    }
}

fn number(text: &str) -> Result<Hundredths, String> {
    let wrong = || format!("{text:?} is no number with at most two places after the point");
    let (sign, rest) = text.strip_prefix('-').map_or((1, text), |rest| (-1, rest));
    let (whole, part) = rest.split_once('.').unwrap_or((rest, "0"));
    let is_plain = |text: &str| !text.is_empty() && text.bytes().all(|it| it.is_ascii_digit());
    if !is_plain(whole) || !is_plain(part) || part.len() > 2 {
        return Err(wrong());
    }
    let whole: i64 = whole.parse().map_err(|_| wrong())?;
    let part: i64 = format!("{part:0<2}").parse().map_err(|_| wrong())?;
    let count = whole.checked_mul(100).and_then(|it| it.checked_add(part));
    count
        .and_then(|count| Hundredths::new(count * sign))
        .ok_or_else(wrong)
}

fn kept(text: &str) -> Kept {
    match text {
        "yes" | "true" => Kept::Flag(true),
        "no" | "false" => Kept::Flag(false),
        _ => match (text.parse(), number(text)) {
            (Ok(whole), _) => Kept::Whole(whole),
            (_, Ok(number)) => Kept::Hundredths(number.count()),
            _ => Kept::Text(text.to_string()),
        },
    }
}

fn count(text: Option<&String>) -> Result<u32, String> {
    text.map_or(Ok(1), |text| {
        let count = text.parse().ok().filter(|count| *count > 0);
        count.ok_or_else(|| format!("{text:?} is no count"))
    })
}

fn switched(now: bool, rest: &[String]) -> Result<bool, String> {
    match rest {
        [] => Ok(!now),
        [word] if word == "on" => Ok(true),
        [word] if word == "off" => Ok(false),
        _ => Err("say on, off or nothing".to_string()),
    }
}

fn says(what: &str, is_on: bool) -> String {
    format!("{what}: {}", if is_on { "on" } else { "off" })
}

fn wants(name: &str) -> String {
    let word = words_of_the_level().into_iter().find(|it| it.name == name);
    word.map_or_else(String::new, |word| format!("it is: {}", word.usage()))
}

impl Objects {
    pub fn told_in_the_console(&self) -> &[Result<String, String>] {
        self.answers()
    }

    pub fn answer_in_the_console(&mut self, answer: Result<String, String>) {
        self.answers_mut().push(answer);
    }

    pub fn hear_the_console(&mut self, line: Line, here: Here, scripts: &Scripts) -> Asked {
        if !IS_BUILT_IN {
            return Asked::Nothing;
        }
        let words = line.words();
        let Some((name, rest)) = words.split_first() else {
            return Asked::Nothing;
        };
        if self.has_ended() {
            self.answer_in_the_console(Err(ENDED.to_string()));
            return Asked::Nothing;
        }
        let (answer, asked) = match self.ordered(name, rest, here, scripts) {
            Ok((said, asked)) => (Ok(said), asked),
            Err(why) => (Err(why), Asked::Nothing),
        };
        self.answer_in_the_console(answer);
        asked
    }

    fn ordered(
        &mut self,
        name: &str,
        rest: &[String],
        here: Here,
        scripts: &Scripts,
    ) -> Result<(String, Asked), String> {
        if !IS_BUILT_IN {
            return Err(String::new());
        }
        let world = here.world;
        let plan = self.plan();
        let mut asked = Asked::Nothing;
        let said = match (name, rest) {
            ("level", [level, at @ ..]) if at.len() < 2 => {
                let file = here.levels.iter().find(|file| {
                    file.as_str() == level || level_name(file) == Some(level.as_str())
                });
                let into = file.ok_or_else(|| {
                    format!(
                        "no exit of this game leads to {level:?}, so it cannot be reached from here"
                    )
                })?;
                self.leave(Crossing {
                    exit: String::new(),
                    into: into.to_string(),
                    arrives_at: at.first().cloned().unwrap_or_default(),
                    sound: String::new(),
                    is_followed: false,
                });
                format!("goes to {level}")
            }
            ("go", [object]) => {
                let row = plan.find(object)?;
                asked = Asked::StandAt(row.at);
                format!("goes to {}", row.shown())
            }
            ("give", [item, rest @ ..]) if rest.len() < 2 => {
                let given = self.give_carried(world, item, count(rest.first())?)?;
                format!("{given} {item} put into the pack")
            }
            ("take", [item, rest @ ..]) if rest.len() < 2 => {
                let count = count(rest.first())?;
                self.known_item(item)?;
                let gone = self.take_away_carried(world, item, count);
                format!("{gone} {item} taken out of the pack")
            }
            ("act", [object, action]) => {
                let thing = Thing::Object(plan.find(object)?.id.clone());
                self.act(world, &thing, action)?;
                let last = self.trace().last().map(|entry| entry.what.clone());
                last.unwrap_or_else(|| DONE.to_string())
            }
            ("run", [function, rest @ ..]) if rest.len() < 2 => {
                let me = match rest.first() {
                    Some(object) => Thing::Object(plan.find(object)?.id.clone()),
                    None => Thing::Level,
                };
                self.run_if_known(function, me, scripts)?
            }
            ("read", [object]) => {
                let row = plan.find(object)?;
                let thing = Thing::Object(row.id.clone());
                let readings = row.kind.readings().iter().map(|reading| {
                    let answer = self.read(world, &thing, &reading.name);
                    let answer = answer.map_or_else(|why| why, |answer| shown(&answer));
                    format!("{} = {answer}", reading.name)
                });
                readings.collect::<Vec<_>>().join(", ")
            }
            ("read", [object, reading]) => {
                let thing = Thing::Object(plan.find(object)?.id.clone());
                let answer = self.read(world, &thing, reading);
                let answer = answer.or_else(|why| plan.setting(&thing, reading).map_err(|_| why));
                format!("{reading} = {}", shown(&answer?))
            }
            ("value", []) => {
                let all = self.table().iter();
                let all: Vec<String> = all
                    .map(|(name, value)| format!("{name} = {}", shown(value)))
                    .collect();
                if all.is_empty() {
                    "the scripts keep nothing".to_string()
                } else {
                    all.join(", ")
                }
            }
            ("value", [name]) => match self.table().get(name) {
                Some(value) => format!("{name} = {}", shown(value)),
                None => return Err(format!("the scripts keep no {name:?}")),
            },
            ("value", [name, value]) => {
                let value = kept(value);
                let said = format!("{name} = {}", shown(&value));
                self.set_in_the_table(name, value)?;
                said
            }
            ("meter", rest) if rest.len() < 3 => self.meter_said(world, here.meters, rest)?,
            ("fly" | "noclip", rest) => {
                let now = self.bent();
                let is_noclip = name == "noclip";
                let is_on = now.flies && now.through_walls == is_noclip;
                let flies = switched(is_on, rest)?;
                self.let_go_of_the_climb();
                *self.bent_mut() = Bent {
                    flies,
                    through_walls: flies && is_noclip,
                    ..now
                };
                if !flies || !is_noclip {
                    asked = Asked::FindAFooting;
                }
                says(name, flies)
            }
            ("freeze", rest) => {
                let stand = switched(self.bent().creatures_stand, rest)?;
                self.bent_mut().creatures_stand = stand;
                says(name, stand)
            }
            ("where", []) => {
                let at = [here.feet.x, here.feet.y, here.feet.z].map(|it| it.floor_to_int());
                let [x, y, z] = at;
                format!("{}: {x} {y} {z}, turned {}", self.file(), here.yaw / 100)
            }
            ("objects", rest) if rest.len() < 2 => {
                let part = rest.first().map_or("", String::as_str).to_lowercase();
                let named = plan.rows.iter().filter(|row| {
                    let name = if row.name.is_empty() {
                        &row.id
                    } else {
                        &row.name
                    };
                    name.to_lowercase().contains(&part)
                });
                named.map(|row| row.shown()).collect::<Vec<_>>().join(", ")
            }
            (other, _) if WORDS.iter().any(|(name, ..)| *name == other) => {
                return Err(wants(other));
            }
            (other, rest) => {
                let function = format!("{OF_A_SCRIPT}{other}");
                if !scripts.names().contains(&function) {
                    return Err(format!("there is no command {other:?}; help lists them"));
                }
                if !rest.is_empty() {
                    let after = Kept::Text(rest.join(" "));
                    self.set_in_the_table(AFTER_THE_NAME, after)?;
                }
                self.run_if_known(&function, Thing::Level, scripts)?
            }
        };
        Ok((said, asked))
    }

    fn run_if_known(
        &mut self,
        function: &str,
        me: Thing,
        scripts: &Scripts,
    ) -> Result<String, String> {
        if !scripts.names().iter().any(|name| name == function) {
            return Err(format!(
                "no script of this level has a function {function:?}"
            ));
        }
        self.run_next_tick_for(function, me);
        Ok(format!("{function} runs"))
    }

    fn meter_said(
        &mut self,
        world: &mut World,
        meters: &Meters,
        rest: &[String],
    ) -> Result<String, String> {
        let mut states = world.query_mut::<MeterStates>().into_iter();
        let states = states.next().map(|(_, states)| states);
        let states = states.ok_or("this game has no meters here")?;
        let Some(name) = rest.first() else {
            let all = meters
                .iter()
                .filter_map(|(name, _)| Some(format!("{name} = {}", states.get(name)?.value())));
            return Ok(all.collect::<Vec<_>>().join(", "));
        };
        let known = || format!("there is no meter {name:?} here");
        let meter = meters.get(name).ok_or_else(known)?;
        let state = states.get_mut(name).ok_or_else(known)?;
        let mut reached = Vec::new();
        if let Some(value) = rest.get(1) {
            let by = number(value)?.count() - state.value().count();
            let by = Hundredths::new(by).ok_or("that is too far away")?;
            reached = state.give(meter, by);
        }
        let said = format!("{name} = {}", state.value());
        self.follow_the_marks(reached);
        Ok(said)
    }

    pub(crate) fn follow_the_marks(&mut self, reached: Vec<Then>) {
        for then in reached {
            match then {
                Then::Ends(text) => self.end(false, &text),
                Then::Run(function) => self.run_next_tick(&function),
            }
        }
    }

    pub fn could_follow(
        &self,
        before: &[String],
        scripts: &Scripts,
        meters: &Meters,
    ) -> Vec<String> {
        if !IS_BUILT_IN {
            return Vec::new();
        }
        let plan = self.plan();
        let objects = |is_one: fn(&Row) -> bool| {
            let rows = plan.rows.iter().filter(|row| is_one(row));
            let names = rows.map(|row| {
                if row.name.is_empty() {
                    &row.id
                } else {
                    &row.name
                }
            });
            names.cloned().collect::<Vec<String>>()
        };
        let before: Vec<&str> = before.iter().map(String::as_str).collect();
        match before.as_slice() {
            ["go"] | ["run", _] => objects(|_| true),
            ["act"] => objects(|row| !row.kind.actions().is_empty()),
            ["read"] => objects(|row| !row.kind.readings().is_empty()),
            ["act", object] => plan.find(object).map_or(Vec::new(), |row| {
                row.kind
                    .actions()
                    .iter()
                    .map(|it| it.name.clone())
                    .collect()
            }),
            ["read", object] => plan.find(object).map_or(Vec::new(), |row| {
                row.kind
                    .readings()
                    .iter()
                    .map(|it| it.name.clone())
                    .collect()
            }),
            ["give" | "take"] => self.items().iter().map(|(name, _)| name.clone()).collect(),
            ["run"] => scripts.names(),
            ["meter"] => meters.iter().map(|(name, _)| name.clone()).collect(),
            ["value"] => self.table().keys().cloned().collect(),
            ["fly" | "noclip" | "freeze"] => ON_OR_OFF.map(str::to_string).to_vec(),
            _ => Vec::new(),
        }
    }

    pub fn is_flying(&self) -> bool {
        self.bent().flies
    }
}
