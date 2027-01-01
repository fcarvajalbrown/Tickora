use serde_json::{Map, Value, json};
use tickora_assets::AssetSet;
use tickora_audio::{AudioFormat, Block, Capture, Levels, Mixer};
use tickora_core::debugging::{Values, Watched};
use tickora_core::ecs::World;
use tickora_core::input::{InputCodec, InputLog};
use tickora_core::save::Save;
use tickora_core::sim::{Loaded, Origin, Runner, Sim};
use tickora_play::minds::{CreatureMind, Glance, Watcher};
use tickora_render::{PixelRect, Scene3, Viewport};

use crate::host::{self, Host};
use crate::scenario::Batch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Whole { name: &'static str, limit: i32 },
    Flag(&'static str),
    Text { name: &'static str, most: usize },
}

impl Field {
    fn name(self) -> &'static str {
        match self {
            Field::Whole { name, .. } | Field::Flag(name) | Field::Text { name, .. } => name,
        }
    }

    fn allows(self, value: i32) -> bool {
        match self {
            Field::Whole { limit, .. } => (-limit..=limit).contains(&value),
            Field::Flag(_) => (0..=1).contains(&value),
            Field::Text { .. } => false,
        }
    }

    fn schema(self) -> Value {
        match self {
            Field::Whole { limit, .. } => {
                json!({ "type": "integer", "minimum": -limit, "maximum": limit })
            }
            Field::Flag(_) => json!({ "type": "boolean" }),
            Field::Text { most, .. } => json!({ "type": "string", "maxLength": most }),
        }
    }

    fn write(self, value: i32) -> Value {
        match self {
            Field::Whole { .. } => json!(value),
            Field::Flag(_) => json!(value != 0),
            Field::Text { .. } => Value::Null,
        }
    }

    fn read(self, value: Option<&Value>) -> Result<i32, String> {
        let found = match self {
            Field::Whole { .. } => value
                .and_then(Value::as_i64)
                .and_then(|value| i32::try_from(value).ok()),
            Field::Flag(_) => value.and_then(Value::as_bool).map(i32::from),
            Field::Text { .. } => None,
        };
        found
            .filter(|value| self.allows(*value))
            .ok_or_else(|| self.rule())
    }

    fn rule(self) -> String {
        match self {
            Field::Whole { name, limit } => {
                format!("\"{name}\" must be an integer from {} to {limit}", -limit)
            }
            Field::Flag(name) => format!("\"{name}\" must be true or false"),
            Field::Text { name, most } => {
                format!("\"{name}\" must be one line of at most {most} letters")
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Form {
    pub name: &'static str,
    pub fields: &'static [Field],
}

pub trait Words: Sized + 'static {
    const FORMS: &'static [Form];

    fn say(&self) -> (&'static str, Vec<i32>);

    fn hear(name: &str, values: &[i32]) -> Option<Self>;

    fn say_text(&self) -> Option<(&'static str, &str)> {
        None
    }

    fn hear_text(_name: &str, _text: &str) -> Option<Self> {
        None
    }
}

fn form<W: Words>(name: &str) -> Option<(u8, &'static Form)> {
    (0..).zip(W::FORMS).find(|(_, form)| form.name == name)
}

fn spoken<W: Words>(word: &W) -> (u8, &'static Form, Vec<i32>) {
    let (name, values) = word.say();
    let (tag, form) = form::<W>(name).expect("say names one of the forms");
    assert_eq!(values.len(), form.fields.len(), "{name} says every field");
    (tag, form, values)
}

fn told<W: Words>(word: &W) -> Option<(u8, &'static Form, &str)> {
    let (name, text) = word.say_text()?;
    let (tag, form) = form::<W>(name).expect("say_text names one of the forms");
    Some((tag, form, text))
}

fn takes_text(form: &Form) -> bool {
    matches!(form.fields, [Field::Text { .. }])
}

pub fn refusal<W: Words>(word: &W) -> Option<String> {
    if let Some((_, form, text)) = told(word) {
        let is_heard = W::hear_text(form.name, text).is_some();
        return (!is_heard).then(|| format!("{} input is not understood", form.name));
    }
    let (_, form, values) = spoken(word);
    let mut said = form.fields.iter().zip(&values);
    if let Some((field, value)) = said.find(|(field, value)| !field.allows(**value)) {
        return Some(format!("{}, and {} had {value}", field.rule(), form.name));
    }
    let is_heard = W::hear(form.name, &values).is_some();
    (!is_heard).then(|| format!("{} input is not understood", form.name))
}

pub fn encode<W: Words>(word: &W, out: &mut Vec<u8>) {
    if let Some((tag, _, text)) = told(word) {
        out.push(tag);
        out.extend_from_slice(text.as_bytes());
        return;
    }
    let (tag, _, values) = spoken(word);
    out.push(tag);
    out.extend(values.iter().flat_map(|value| value.to_le_bytes()));
}

pub fn decode<W: Words>(bytes: &[u8]) -> Option<W> {
    let (tag, rest) = bytes.split_first()?;
    let form = W::FORMS.get(usize::from(*tag))?;
    if takes_text(form) {
        let text = std::str::from_utf8(rest).ok()?;
        return W::hear_text(form.name, text);
    }
    if rest.len() != form.fields.len() * 4 {
        return None;
    }
    let values: Vec<i32> = rest
        .chunks_exact(4)
        .map(|chunk| i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect();
    let allowed = form.fields.iter().zip(&values).all(|(f, v)| f.allows(*v));
    allowed.then(|| W::hear(form.name, &values)).flatten()
}

pub fn to_json<W: Words>(word: &W) -> Value {
    if let Some((_, form, text)) = told(word) {
        return json!({ "type": form.name, form.fields[0].name(): text });
    }
    let (_, form, values) = spoken(word);
    let mut object = Map::from_iter([("type".to_string(), json!(form.name))]);
    for (field, value) in form.fields.iter().zip(values) {
        object.insert(field.name().to_string(), field.write(value));
    }
    Value::Object(object)
}

pub fn from_json<W: Words>(value: &Value) -> Result<W, String> {
    let object = value
        .as_object()
        .ok_or_else(|| format!("input {value} must be an object"))?;
    let name = object
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("input {value} needs a string \"type\""))?;
    let (_, form) = form::<W>(name).ok_or_else(|| {
        let known: Vec<&str> = W::FORMS.iter().map(|form| form.name).collect();
        format!(
            "unknown input type {name:?}; expected one of {}",
            known.join(", ")
        )
    })?;
    let known = |key: &String| key == "type" || form.fields.iter().any(|f| f.name() == key);
    if let Some(unknown) = object.keys().find(|key| !known(key)) {
        return Err(format!(
            "{name} input {value} has an unknown key {unknown:?}"
        ));
    }
    if takes_text(form) {
        let field = form.fields[0];
        let text = object.get(field.name()).and_then(Value::as_str);
        let heard = text.and_then(|text| W::hear_text(form.name, text));
        return heard.ok_or_else(|| field.rule());
    }
    let values = form
        .fields
        .iter()
        .map(|field| field.read(object.get(field.name())))
        .collect::<Result<Vec<_>, _>>()?;
    W::hear(name, &values).ok_or_else(|| format!("{name} input {value} is not understood"))
}

pub fn schema<W: Words>() -> Value {
    let shape = |form: &Form| {
        let mut properties = Map::from_iter([("type".to_string(), json!({ "const": form.name }))]);
        let mut required = vec!["type"];
        for field in form.fields {
            properties.insert(field.name().to_string(), field.schema());
            required.push(field.name());
        }
        json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        })
    };
    json!({ "oneOf": W::FORMS.iter().map(shape).collect::<Vec<_>>() })
}

pub trait Playable: Sim<Input: InputCodec + Words> + Sized + 'static {
    fn start(seed: u64) -> Self;

    fn start_at(_seed: u64, start: &str) -> Result<Self, String> {
        Err(host::only_one_start(start))
    }

    fn world(&self) -> &World;

    fn picture(&self, tick: u64) -> Scene3;

    fn glance(&self) -> Option<Glance> {
        None
    }

    fn minds(&self) -> Option<Vec<CreatureMind>> {
        None
    }

    fn be_watched(&mut self, _by: Option<&Watched>) {}

    fn script(&self, _file: &str) -> Option<&str> {
        None
    }

    fn values(&self, _object: Option<&str>) -> Option<Values> {
        None
    }

    fn overlay(
        &self,
        _tick: u64,
        _log: &InputLog<Self::Input>,
        _size: (u32, u32),
    ) -> Vec<PixelRect> {
        Vec::new()
    }

    fn mixer() -> Mixer;

    fn assets() -> Option<&'static AssetSet> {
        None
    }

    fn sound(mixer: &mut Mixer, sim: &Self) -> Block;
}

pub struct GameHost<P: Playable> {
    seed: u64,
    start: Option<String>,
    runner: Runner<P>,
    log: InputLog<P::Input>,
    mixer: Mixer,
    capture: Capture,
    loaded: Option<Save>,
    watcher: Watcher,
    debugger: Option<Watched>,
    is_debugged: bool,
}

impl<P: Playable> GameHost<P> {
    pub fn new(seed: u64) -> Self {
        GameHost::playing(P::start(seed), seed, None)
    }

    fn playing(sim: P, seed: u64, start: Option<String>) -> Self {
        GameHost {
            seed,
            start,
            runner: Runner::new(sim, seed),
            log: InputLog::new(),
            mixer: P::mixer(),
            capture: Capture::new(AudioFormat::DEFAULT),
            loaded: None,
            watcher: Watcher::default(),
            debugger: None,
            is_debugged: false,
        }
    }

    fn begin_debugging(&mut self) -> Option<Watched> {
        let debugger = self.debugger.as_ref()?;
        let looks = debugger.borrow().looks_at_lines();
        let by = looks.then(|| debugger.clone());
        if by.is_some() || self.is_debugged {
            self.runner.sim_mut().be_watched(by.as_ref());
            self.is_debugged = by.is_some();
        }
        match &by {
            Some(by) => by.borrow_mut().begin_tick(),
            None if debugger.borrow().stands() => debugger.borrow_mut().let_go(),
            None => {}
        }
        by
    }

    pub fn sim(&self) -> &P {
        self.runner.sim()
    }

    fn fresh(&self, seed: u64) -> Result<P, String> {
        match &self.start {
            Some(start) => P::start_at(seed, start),
            None => Ok(P::start(seed)),
        }
    }
}

impl<P: Playable> Host for GameHost<P> {
    fn input_schema(&self) -> Value {
        schema::<P::Input>()
    }

    fn reset(&mut self, seed: u64) {
        *self = GameHost::new(seed);
    }

    fn start_at(&mut self, start: &str) -> Result<(), String> {
        let sim = P::start_at(self.seed, start)?;
        *self = GameHost::playing(sim, self.seed, Some(start.to_string()));
        Ok(())
    }

    fn start(&self) -> Option<&str> {
        self.start.as_deref()
    }

    fn step(&mut self, inputs: &[Value]) -> Result<(), String> {
        let inputs = inputs
            .iter()
            .map(from_json::<P::Input>)
            .collect::<Result<Vec<_>, _>>()?;
        for input in inputs {
            self.log.push(self.runner.tick(), input);
        }
        let debugger = self.begin_debugging();
        self.runner.step(&self.log);
        if let Some(debugger) = debugger {
            debugger.borrow_mut().end_tick();
        }
        if let Some(glance) = self.runner.sim().glance() {
            self.watcher.look(glance);
        }
        let block = P::sound(&mut self.mixer, self.runner.sim());
        self.capture.push(block.summary);
        Ok(())
    }

    fn asset_faults(&self) -> Vec<String> {
        let faults = P::assets().into_iter().flat_map(|assets| &assets.faults);
        faults.map(ToString::to_string).collect()
    }

    fn asset_notes(&self) -> Vec<String> {
        let notes = P::assets().into_iter().flat_map(|assets| &assets.dropped);
        notes.map(ToString::to_string).collect()
    }

    fn save(&self, game: &str) -> Result<Save, String> {
        let origin = Origin {
            game,
            start: self.start.as_deref(),
            seed: self.seed,
        };
        host::saved(&self.runner, &self.log, origin)
    }

    fn load(&mut self, save: &Save) -> Result<Loaded, String> {
        let opened = Runner::open(self.fresh(save.seed)?, save);
        let opened = opened.map_err(|error| error.to_string())?;
        (self.runner, self.log) = (opened.runner, opened.log);
        self.seed = save.seed;
        self.mixer = P::mixer();
        self.capture = Capture::starting_at(AudioFormat::DEFAULT, save.tick);
        self.loaded = Some(save.clone());
        self.watcher = Watcher::default();
        Ok(opened.loaded)
    }

    fn began_at(&self) -> u64 {
        self.runner.began_at()
    }

    fn seed(&self) -> u64 {
        self.seed
    }

    fn tick(&self) -> u64 {
        self.runner.tick()
    }

    fn state_hash(&self) -> u64 {
        self.runner.state_hash()
    }

    fn replay_hash(&self) -> u64 {
        self.runner.replay_hash().hash
    }

    fn world(&self) -> &World {
        self.runner.sim().world()
    }

    fn default_viewport(&self) -> Viewport {
        Viewport::Perspective
    }

    fn scene3(&self) -> Scene3 {
        self.runner.sim().picture(self.runner.tick())
    }

    fn watched(&self) -> Option<Watcher> {
        let minds = self.runner.sim().minds()?;
        let mut watcher = self.watcher.clone();
        watcher.minds = Some(minds);
        Some(watcher)
    }

    fn be_debugged(&mut self, by: &Watched) {
        self.debugger = Some(by.clone());
    }

    fn script(&self, file: &str) -> Option<String> {
        self.runner.sim().script(file).map(str::to_string)
    }

    fn values(&self, object: Option<&str>) -> Option<Values> {
        self.runner.sim().values(object)
    }

    fn overlay(&self, size: (u32, u32)) -> Vec<PixelRect> {
        let tick = self.runner.tick();
        self.runner.sim().overlay(tick, &self.log, size)
    }

    fn audio(&self) -> &Capture {
        &self.capture
    }

    fn input_log(&self) -> Vec<u8> {
        self.log.to_bytes()
    }

    fn read_log(&self, bytes: &[u8]) -> Result<Vec<Batch>, String> {
        host::batches(bytes, to_json::<P::Input>)
    }

    fn replay_mixed(
        &self,
        levels: Levels,
        to: u64,
        sink: &mut dyn FnMut(u64, &Block, &Mixer) -> Result<(), String>,
    ) -> Result<(), String> {
        self.capture.range(self.capture.first(), to)?;
        let sim = self.fresh(self.seed)?;
        let mut runner = host::first_tick(sim, self.seed, self.loaded.as_ref())?;
        let mut mixer = P::mixer();
        mixer.set_levels(levels);
        for tick in self.capture.first()..to {
            runner.step(&self.log);
            let block = P::sound(&mut mixer, runner.sim());
            sink(tick, &block, &mixer)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Order {
        Go { forward: i8, right: i8 },
        Crouch(bool),
        Shout,
    }

    impl Words for Order {
        const FORMS: &'static [Form] = &[
            Form {
                name: "go",
                fields: &[
                    Field::Whole {
                        name: "forward",
                        limit: 1,
                    },
                    Field::Whole {
                        name: "right",
                        limit: 1,
                    },
                ],
            },
            Form {
                name: "crouch",
                fields: &[Field::Flag("on")],
            },
            Form {
                name: "shout",
                fields: &[],
            },
        ];

        fn say(&self) -> (&'static str, Vec<i32>) {
            match *self {
                Order::Go { forward, right } => ("go", vec![forward.into(), right.into()]),
                Order::Crouch(on) => ("crouch", vec![on.into()]),
                Order::Shout => ("shout", vec![]),
            }
        }

        fn hear(name: &str, values: &[i32]) -> Option<Self> {
            match (name, values) {
                ("go", &[forward, right]) => Some(Order::Go {
                    forward: forward as i8,
                    right: right as i8,
                }),
                ("crouch", &[on]) => Some(Order::Crouch(on != 0)),
                ("shout", []) => Some(Order::Shout),
                _ => None,
            }
        }
    }

    const ORDERS: [Order; 5] = [
        Order::Go {
            forward: -1,
            right: 1,
        },
        Order::Go {
            forward: 0,
            right: 0,
        },
        Order::Crouch(true),
        Order::Crouch(false),
        Order::Shout,
    ];

    #[test]
    fn every_order_survives_json_and_bytes() {
        for order in ORDERS {
            assert_eq!(from_json(&to_json(&order)), Ok(order));
            let mut bytes = Vec::new();
            encode(&order, &mut bytes);
            assert_eq!(decode(&bytes), Some(order));
            bytes.push(0);
            assert_eq!(decode::<Order>(&bytes), None);
        }
        assert_eq!(
            to_json(&ORDERS[0]),
            json!({ "type": "go", "forward": -1, "right": 1 })
        );
    }

    #[test]
    fn bytes_out_of_range_are_not_an_order() {
        assert_eq!(decode::<Order>(&[]), None);
        assert_eq!(decode::<Order>(&[9]), None);
        assert_eq!(decode::<Order>(&[1, 2, 0, 0, 0]), None);
    }

    #[test]
    fn a_wrong_order_says_what_is_wrong() {
        for (value, word) in [
            (json!(1), "must be an object"),
            (json!({}), "needs a string"),
            (json!({ "type": "fly" }), "go, crouch, shout"),
            (
                json!({ "type": "go", "forward": 2, "right": 0 }),
                "from -1 to 1",
            ),
            (json!({ "type": "go", "forward": 1 }), "\"right\""),
            (json!({ "type": "crouch", "on": 1 }), "true or false"),
            (json!({ "type": "shout", "on": true }), "unknown key \"on\""),
        ] {
            let error = from_json::<Order>(&value).unwrap_err();
            assert!(error.contains(word), "{error}");
        }
    }

    #[test]
    fn a_word_over_its_limit_is_refused_in_the_words_of_a_wrong_order() {
        let over = Order::Go {
            forward: 2,
            right: 0,
        };
        assert_eq!(
            refusal(&over).as_deref(),
            Some("\"forward\" must be an integer from -1 to 1, and go had 2")
        );
        assert!(ORDERS.iter().all(|order| refusal(order).is_none()));
    }

    #[test]
    fn the_schema_lists_every_form_with_its_limits() {
        let schema = schema::<Order>();
        let forms = schema["oneOf"].as_array().unwrap();
        assert_eq!(forms.len(), Order::FORMS.len());
        assert_eq!(forms[0]["properties"]["forward"]["minimum"], -1);
        assert_eq!(forms[0]["required"], json!(["type", "forward", "right"]));
        assert_eq!(forms[1]["properties"]["on"]["type"], "boolean");
        assert_eq!(forms[2]["additionalProperties"], false);
    }
}
