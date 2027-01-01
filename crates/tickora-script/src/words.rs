use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use rhai::{Dynamic, Engine, EvalAltResult, INT, ImmutableString, NativeCallContext};
use tickora_project::{Hundredths, Kind, Kinds, SCRIPT_FOLDER};

use crate::number;

pub const WORDS: [(&str, usize); 21] = [
    ("object", 1),
    ("level", 0),
    ("after", 2),
    ("cancel", 1),
    ("cancel_all", 1),
    ("run", 1),
    ("get", 2),
    ("set", 2),
    ("say", 1),
    ("tell_game", 2),
    ("dice", 1),
    ("has", 1),
    ("count_of", 1),
    ("give", 2),
    ("take_away", 2),
    ("round", 1),
    ("floor", 1),
    ("abs", 1),
    ("min", 2),
    ("max", 2),
    ("to_string", 1),
];
pub(crate) const CANCELS: [&str; 2] = ["cancel", "cancel_all"];
pub const SETTING: &str = "setting";
pub const IS_PLAYER: &str = "is_player";
pub const IS_CREATURE: &str = "is_creature";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Thing {
    Level,
    Player,
    Object(String),
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Kept {
    Flag(bool),
    Whole(i64),
    Hundredths(i64),
    Text(String),
    Thing(Thing),
}

pub type Handed = BTreeMap<String, Kept>;

pub trait Hands: 'static {
    fn object(&mut self, name: &str) -> Result<Thing, String>;
    fn is_creature(&self, thing: &Thing) -> bool;
    fn act(&mut self, thing: &Thing, action: &str) -> Result<(), String>;
    fn read(&self, thing: &Thing, reading: &str) -> Result<Kept, String>;
    fn setting(&self, thing: &Thing, name: &str) -> Result<Kept, String>;
    fn after(&mut self, seconds: Hundredths, function: &str) -> Result<(), String>;
    fn cancel(&mut self, function: &str);
    fn cancel_all(&mut self, function: &str);
    fn get(&self, name: &str) -> Option<Kept>;
    fn set(&mut self, name: &str, value: Kept) -> Result<(), String>;
    fn say(&mut self, text: &str);
    fn tell_game(&mut self, _about: &str, _value: Kept) {}
    fn count_of(&self, item: &str) -> Result<u32, String>;
    fn give(&mut self, item: &str, count: u32) -> Result<u32, String>;
    fn take_away(&mut self, item: &str, count: u32) -> Result<u32, String>;
    fn dice(&mut self, sides: u32) -> u32;
    fn object_by_id(&mut self, id: &str) -> Result<Thing, String>;
    fn wait(
        &mut self,
        seconds: Hundredths,
        function: &str,
        at: &str,
        values: Handed,
    ) -> Result<(), String>;
    fn ran(&mut self, _function: &str, _at: &str) {}
    fn called(&mut self, _function: &str) {}
    fn all_kept(&self) -> Vec<(String, Kept)> {
        Vec::new()
    }
}

type Outcome<T> = Result<T, Box<EvalAltResult>>;

pub(crate) const NOBODY: &str = "who is nobody here, so there is nothing to ask or tell";

fn told<T>(answer: Result<T, String>) -> Outcome<T> {
    answer.map_err(|reason| EvalAltResult::ErrorRuntime(reason.into(), rhai::Position::NONE).into())
}

impl Thing {
    pub fn shown(&self) -> &str {
        match self {
            Thing::Level => "level",
            Thing::Player => "player",
            Thing::Object(id) => id,
        }
    }
}

impl Kept {
    pub fn shown(&self) -> String {
        match self {
            Kept::Flag(flag) => (if *flag { "yes" } else { "no" }).to_string(),
            Kept::Whole(whole) => whole.to_string(),
            Kept::Hundredths(count) => {
                Hundredths::new(*count).map_or_else(|| count.to_string(), |it| it.to_string())
            }
            Kept::Text(text) => format!("\"{text}\""),
            Kept::Thing(thing) => thing.shown().to_string(),
        }
    }

    pub fn from_script(value: &Dynamic) -> Result<Kept, String> {
        if let Ok(flag) = value.as_bool() {
            return Ok(Kept::Flag(flag));
        }
        if let Some(number) = number::from_script(value) {
            return Ok(value
                .as_int()
                .map_or(Kept::Hundredths(number.count()), Kept::Whole));
        }
        if value.is_int() || value.is_decimal() {
            return Err(format!("{value} is beyond 10,000,000"));
        }
        if let Ok(text) = value.as_immutable_string_ref() {
            return Ok(Kept::Text(text.to_string()));
        }
        match value.read_lock::<Thing>() {
            Some(thing) => Ok(Kept::Thing(thing.clone())),
            None => Err("only a number, yes or no, a text or an object can be kept".to_string()),
        }
    }

    pub fn to_script(&self) -> Dynamic {
        match self {
            Kept::Flag(flag) => (*flag).into(),
            Kept::Whole(whole) => (*whole).into(),
            Kept::Hundredths(count) => {
                Hundredths::new(*count).map_or(Dynamic::UNIT, number::to_script)
            }
            Kept::Text(text) => text.clone().into(),
            Kept::Thing(thing) => Dynamic::from(thing.clone()),
        }
    }
}

fn names<'a>(kinds: &'a Kinds, of: impl Fn(&'a Kind) -> Vec<String>) -> BTreeSet<String> {
    let all = kinds.iter().chain([kinds.world()]);
    all.flat_map(of).collect()
}

fn add_things<H: Hands>(engine: &mut Engine, kinds: &Kinds, hands: &Rc<RefCell<H>>) {
    engine
        .register_type_with_name::<Thing>("object")
        .register_fn("==", |a: Thing, b: Thing| a == b)
        .register_fn("!=", |a: Thing, b: Thing| a != b)
        .register_get(IS_PLAYER, |thing: &mut Thing| *thing == Thing::Player)
        .register_get(IS_PLAYER, |(): &mut ()| false)
        .register_get(IS_CREATURE, |(): &mut ()| false);
    let here = Rc::clone(hands);
    engine.register_get(IS_CREATURE, move |thing: &mut Thing| {
        here.borrow().is_creature(thing)
    });
    let actions = |kind: &Kind| kind.actions().iter().map(|it| it.name.clone()).collect();
    for action in names(kinds, actions) {
        engine.register_fn(action.as_str(), |(): &mut ()| -> Outcome<()> {
            told(Err(NOBODY.to_string()))
        });
        let here = Rc::clone(hands);
        let name = action.clone();
        engine.register_fn(action.as_str(), move |thing: &mut Thing| -> Outcome<()> {
            told(here.borrow_mut().act(thing, &name))
        });
    }
    let readings = |kind: &Kind| kind.readings().iter().map(|it| it.name.clone()).collect();
    for reading in names(kinds, readings) {
        engine.register_get(reading.as_str(), |(): &mut ()| -> Outcome<Dynamic> {
            told(Err(NOBODY.to_string()))
        });
        let here = Rc::clone(hands);
        let name = reading.clone();
        engine.register_get(
            reading.as_str(),
            move |thing: &mut Thing| -> Outcome<Dynamic> {
                told(here.borrow().read(thing, &name)).map(|answer| answer.to_script())
            },
        );
    }
    let here = Rc::clone(hands);
    engine.register_fn(
        SETTING,
        move |thing: &mut Thing, name: &str| -> Outcome<Dynamic> {
            told(here.borrow().setting(thing, name)).map(|answer| answer.to_script())
        },
    );
}

fn how_many(count: INT) -> Result<u32, String> {
    let whole = u32::try_from(count).ok();
    whole.ok_or_else(|| format!("{count} is no number of things"))
}

fn add_the_pack<H: Hands>(engine: &mut Engine, hands: &Rc<RefCell<H>>) {
    let here = Rc::clone(hands);
    engine.register_fn("has", move |item: &str| -> Outcome<bool> {
        told(here.borrow().count_of(item)).map(|count| count > 0)
    });
    let here = Rc::clone(hands);
    engine.register_fn("count_of", move |item: &str| -> Outcome<INT> {
        told(here.borrow().count_of(item)).map(INT::from)
    });
    let here = Rc::clone(hands);
    engine.register_fn("give", move |item: &str, count: INT| -> Outcome<INT> {
        let given = how_many(count).and_then(|count| here.borrow_mut().give(item, count));
        told(given).map(INT::from)
    });
    let here = Rc::clone(hands);
    engine.register_fn("take_away", move |item: &str, count: INT| -> Outcome<INT> {
        let gone = how_many(count).and_then(|count| here.borrow_mut().take_away(item, count));
        told(gone).map(INT::from)
    });
}

pub fn add_words<H: Hands>(engine: &mut Engine, kinds: &Kinds, hands: &Rc<RefCell<H>>) {
    add_things(engine, kinds, hands);
    add_the_pack(engine, hands);
    engine.register_fn("level", || Thing::Level);
    let here = Rc::clone(hands);
    engine.register_fn(
        "object",
        move |context: NativeCallContext, name: &str| -> Outcome<Thing> {
            let file = context.call_source().unwrap_or_default();
            if file.starts_with(SCRIPT_FOLDER) {
                let reason = "a shared script cannot name an object of a level; use me or who";
                return told(Err(reason.to_string()));
            }
            told(here.borrow_mut().object(name))
        },
    );
    let here = Rc::clone(hands);
    engine.register_fn(
        "after",
        move |seconds: Dynamic, function: &str| -> Outcome<()> {
            let seconds = number::from_script(&seconds)
                .filter(|seconds| *seconds >= Hundredths::ZERO)
                .ok_or_else(|| format!("{seconds} is no length of time in seconds"));
            told(seconds.and_then(|seconds| here.borrow_mut().after(seconds, function)))
        },
    );
    let here = Rc::clone(hands);
    engine.register_fn("cancel", move |function: &str| {
        here.borrow_mut().cancel(function);
    });
    let here = Rc::clone(hands);
    engine.register_fn("cancel_all", move |function: &str| {
        here.borrow_mut().cancel_all(function);
    });
    let here = Rc::clone(hands);
    engine.register_fn("get", move |name: &str, missing: Dynamic| {
        let known = here.borrow().get(name);
        known.map_or(missing, |value| value.to_script())
    });
    let here = Rc::clone(hands);
    engine.register_fn("set", move |name: &str, value: Dynamic| -> Outcome<()> {
        let value = Kept::from_script(&value);
        told(value.and_then(|value| here.borrow_mut().set(name, value)))
    });
    let here = Rc::clone(hands);
    engine.register_fn("say", move |text: ImmutableString| {
        here.borrow_mut().say(&text);
    });
    let here = Rc::clone(hands);
    engine.register_fn(
        "tell_game",
        move |about: &str, value: Dynamic| -> Outcome<()> {
            let value = Kept::from_script(&value);
            told(value.map(|value| here.borrow_mut().tell_game(about, value)))
        },
    );
    let here = Rc::clone(hands);
    engine.register_fn("dice", move |sides: INT| -> Outcome<INT> {
        let count = u32::try_from(sides).ok().filter(|sides| *sides > 0);
        let count = count.ok_or_else(|| format!("a die of {sides} sides cannot be thrown"));
        told(count).map(|sides| INT::from(here.borrow_mut().dice(sides)))
    });
}
