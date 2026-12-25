use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use tickora_core::hash::StateHasher;
use tickora_project::Hundredths;
use tickora_script::rhai::{Dynamic, Engine, EvalAltResult, ImmutableString};
use tickora_script::{Language, Mistake, number};

pub mod proof;
pub mod write;

pub const LAMPS: [&str; 4] = ["Corridor lamp", "Cellar lamp", "Lamp", "Lámpara"];
const TICKS_PER_SECOND: i64 = 60;

type Outcome<T> = Result<T, Box<EvalAltResult>>;

#[derive(Clone, Copy)]
pub struct Lamp(usize);

#[derive(Default)]
pub struct Cellar {
    lit: [bool; LAMPS.len()],
    pub table: BTreeMap<String, Dynamic>,
    pub waiting: Vec<(i64, String)>,
    said: Vec<String>,
}

pub struct Played {
    pub language: Language,
    pub cellar: Rc<RefCell<Cellar>>,
    pub hasher: StateHasher,
    pub succeeded: usize,
    pub mistakes: BTreeMap<String, usize>,
}

fn kept(value: Dynamic) -> Outcome<Dynamic> {
    if value.is_int() || value.is_decimal() {
        return number::from_script(&value)
            .map(number::to_script)
            .ok_or_else(|| format!("{value} is beyond 10,000,000").into());
    }
    Ok(value)
}

fn add_words(engine: &mut Engine, cellar: &Rc<RefCell<Cellar>>) {
    engine.register_type_with_name::<Lamp>("lamp").register_fn(
        "object",
        |name: &str| -> Outcome<Lamp> {
            let at = LAMPS.iter().position(|lamp| *lamp == name);
            at.map(Lamp)
                .ok_or_else(|| format!("no object is called \"{name}\"").into())
        },
    );
    engine.register_get("is_long", |text: &mut ImmutableString| text.len() > 1000);
    let world = Rc::clone(cellar);
    engine.register_get("is_lit", move |lamp: &mut Lamp| world.borrow().lit[lamp.0]);
    let world = Rc::clone(cellar);
    engine.register_fn("put_out", move |lamp: &mut Lamp| {
        world.borrow_mut().lit[lamp.0] = false;
    });
    let world = Rc::clone(cellar);
    engine.register_fn("light", move |lamp: &mut Lamp| {
        world.borrow_mut().lit[lamp.0] = true;
    });
    let world = Rc::clone(cellar);
    engine.register_fn("get", move |name: &str, missing: Dynamic| {
        let known = world.borrow().table.get(name).cloned();
        known.unwrap_or(missing)
    });
    let world = Rc::clone(cellar);
    engine.register_fn("set", move |name: &str, value: Dynamic| -> Outcome<()> {
        let value = kept(value)?;
        world.borrow_mut().table.insert(name.to_string(), value);
        Ok(())
    });
    let world = Rc::clone(cellar);
    engine.register_fn(
        "after",
        move |seconds: Dynamic, name: &str| -> Outcome<()> {
            let seconds = number::from_script(&seconds).ok_or("that is no length of time")?;
            let ticks = seconds.count() * TICKS_PER_SECOND / Hundredths::whole(1).count();
            let mut world = world.borrow_mut();
            if world.waiting.len() == 256 {
                return Err("256 calls are waiting already".into());
            }
            world.waiting.push((ticks.max(1), name.to_string()));
            Ok(())
        },
    );
    let world = Rc::clone(cellar);
    engine.register_fn("say", move |text: &str| {
        let mut world = world.borrow_mut();
        world.said.clear();
        world.said.push(text.to_string());
    });
}

pub fn hash_value(hasher: &mut StateHasher, value: &Dynamic) {
    hasher.write_len_prefixed(value.type_name().as_bytes());
    if let Ok(whole) = value.as_int() {
        hasher.write_i64(whole);
    } else if let Ok(decimal) = value.as_decimal() {
        hasher.write_bytes(&decimal.mantissa().to_le_bytes());
        hasher.write_u32(decimal.scale());
    } else {
        hasher.write_len_prefixed(value.to_string().as_bytes());
    }
    match number::to_fx(value) {
        Some(number) => number.hash_into(hasher),
        None => hasher.write_u8(0),
    }
}

impl Played {
    pub fn new() -> Played {
        let cellar = Rc::new(RefCell::new(Cellar::default()));
        Played {
            language: Language::new(|engine| add_words(engine, &cellar)),
            cellar,
            hasher: StateHasher::new(),
            succeeded: 0,
            mistakes: BTreeMap::new(),
        }
    }

    pub fn run(&mut self, name: &str) -> Result<Dynamic, Mistake> {
        self.language
            .run(name, Dynamic::from(Lamp(0)), Dynamic::UNIT)
    }

    pub fn run_and_hash(&mut self, name: &str) {
        let outcome = self.run(name);
        self.hasher.write_u64(self.language.spent());
        match outcome {
            Ok(value) => {
                self.succeeded += 1;
                hash_value(&mut self.hasher, &value);
            }
            Err(mistake) => {
                self.hasher
                    .write_len_prefixed(mistake.to_string().as_bytes());
                let reason = mistake.reason.to_string();
                let kind = reason.split(':').next().unwrap_or_default();
                let kind = kind.replace(|c: char| c.is_ascii_digit() || "-.()".contains(c), "");
                *self.mistakes.entry(kind).or_default() += 1;
            }
        }
    }

    pub fn hash_cellar(&mut self) {
        let cellar = self.cellar.borrow();
        for lit in cellar.lit {
            self.hasher.write_bool(lit);
        }
        for (name, value) in &cellar.table {
            self.hasher.write_len_prefixed(name.as_bytes());
            hash_value(&mut self.hasher, value);
        }
        for (ticks, name) in &cellar.waiting {
            self.hasher.write_i64(*ticks);
            self.hasher.write_len_prefixed(name.as_bytes());
        }
        for text in &cellar.said {
            self.hasher.write_len_prefixed(text.as_bytes());
        }
    }
}
