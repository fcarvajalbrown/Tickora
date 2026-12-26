pub mod bots;
pub mod sight;

use coal_mine::seen::Seen;
use serde_json::{Map, Value, json};
use tickora_audio::{AudioFormat, Block, Capture, Mixer};
use tickora_core::ecs::World;
use tickora_core::input::InputLog;
use tickora_core::save::Save;
use tickora_core::sim::{Origin, Runner};
use tickora_mcp::host;
use tickora_mcp::scenario::Batch;
use tickora_mcp::{Host, Registry};
use tickora_mine::command::MAX_LOOK;
use tickora_mine::{Command, Mine, Start, look, sounds};
use tickora_render::{PixelRect, Scene3, Viewport};

pub fn registry() -> Registry {
    Registry::builtin().with(
        "mine",
        "the coal-mine game, with move, run, look, lamp, wind, use, hold, shutter, restart and begin inputs",
        MineHost::new,
    )
}

pub fn command(value: &Value) -> Result<Command, String> {
    let input = value
        .as_object()
        .ok_or_else(|| format!("input {value} must be an object"))?;
    let kind = input
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("input {value} needs a string \"type\""))?;
    let keys: &[&str] = match kind {
        "move" => &["forward", "right"],
        "run" => &["on"],
        "look" => &["yaw", "pitch"],
        "wind" | "hold" | "creep" => &["on"],
        "lamp" | "shutter" | "use" | "restart" | "begin" => &[],
        other => {
            return Err(format!(
                "unknown input type {other:?}; expected \"move\", \"run\", \"look\", \"lamp\", \"shutter\", \"use\", \"restart\", \"begin\", \"wind\", \"hold\" or \"creep\""
            ));
        }
    };
    if let Some(unknown) = input
        .keys()
        .find(|key| *key != "type" && !keys.contains(&key.as_str()))
    {
        return Err(format!(
            "{kind} input {value} has an unknown key {unknown:?}"
        ));
    }
    Ok(match kind {
        "move" => Command::Move {
            forward: axis(input, "forward")?,
            right: axis(input, "right")?,
        },
        "run" => Command::Run(
            input
                .get("on")
                .and_then(Value::as_bool)
                .ok_or_else(|| format!("run input {value} needs a boolean \"on\""))?,
        ),
        "look" => Command::Look {
            yaw: whole(input, "yaw", MAX_LOOK)?,
            pitch: whole(input, "pitch", MAX_LOOK)?,
        },
        "wind" => Command::Wind(
            input
                .get("on")
                .and_then(Value::as_bool)
                .ok_or_else(|| format!("wind input {value} needs a boolean \"on\""))?,
        ),
        "hold" => Command::Hold(
            input
                .get("on")
                .and_then(Value::as_bool)
                .ok_or_else(|| format!("hold input {value} needs a boolean \"on\""))?,
        ),
        "creep" => Command::Creep(
            input
                .get("on")
                .and_then(Value::as_bool)
                .ok_or_else(|| format!("creep input {value} needs a boolean \"on\""))?,
        ),
        "lamp" => Command::Lamp,
        "shutter" => Command::Shutter,
        "use" => Command::Use,
        "begin" => Command::Begin,
        _ => Command::Restart,
    })
}

fn axis(input: &Map<String, Value>, key: &str) -> Result<i8, String> {
    whole(input, key, 1).map(|value| value as i8)
}

fn whole(input: &Map<String, Value>, key: &str, limit: i32) -> Result<i32, String> {
    input
        .get(key)
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
        .filter(|value| (-limit..=limit).contains(value))
        .ok_or_else(|| format!("\"{key}\" must be an integer from {} to {limit}", -limit))
}

pub fn to_json(command: Command) -> Value {
    match command {
        Command::Move { forward, right } => {
            json!({ "type": "move", "forward": forward, "right": right })
        }
        Command::Run(on) => json!({ "type": "run", "on": on }),
        Command::Look { yaw, pitch } => json!({ "type": "look", "yaw": yaw, "pitch": pitch }),
        Command::Lamp => json!({ "type": "lamp" }),
        Command::Shutter => json!({ "type": "shutter" }),
        Command::Use => json!({ "type": "use" }),
        Command::Restart => json!({ "type": "restart" }),
        Command::Begin => json!({ "type": "begin" }),
        Command::Wind(on) => json!({ "type": "wind", "on": on }),
        Command::Hold(on) => json!({ "type": "hold", "on": on }),
        Command::Creep(on) => json!({ "type": "creep", "on": on }),
    }
}

pub struct MineHost {
    seed: u64,
    start: Start,
    runner: Runner<Mine>,
    log: InputLog<Command>,
    mixer: Mixer,
    capture: Capture,
    loaded: Option<Save>,
    seen: Seen,
}

impl MineHost {
    pub fn new(seed: u64) -> Self {
        MineHost::starting(seed, Start::Surface)
    }

    pub fn starting(seed: u64, start: Start) -> Self {
        let mine = Mine::starting(seed, start);
        MineHost {
            seed,
            start,
            seen: Seen::new(&mine, seed),
            runner: Runner::new(mine, seed),
            log: InputLog::new(),
            mixer: sounds::mixer(),
            capture: Capture::new(AudioFormat::DEFAULT),
            loaded: None,
        }
    }

    pub fn mine(&self) -> &Mine {
        self.runner.sim()
    }

    pub fn log(&self) -> &InputLog<Command> {
        &self.log
    }
}

impl Host for MineHost {
    fn input_schema(&self) -> Value {
        let plain = |kind: &str| {
            json!({
                "type": "object",
                "properties": { "type": { "const": kind } },
                "required": ["type"],
                "additionalProperties": false,
            })
        };
        let with = |kind: &str, fields: Value| {
            let mut properties = Map::new();
            properties.insert("type".to_string(), json!({ "const": kind }));
            let mut required = vec!["type".to_string()];
            for (name, schema) in fields.as_object().into_iter().flatten() {
                required.push(name.clone());
                properties.insert(name.clone(), schema.clone());
            }
            json!({
                "type": "object",
                "properties": properties,
                "required": required,
                "additionalProperties": false,
            })
        };
        let range = |limit: i32| json!({ "type": "integer", "minimum": -limit, "maximum": limit });
        json!({ "oneOf": [
            with("move", json!({ "forward": range(1), "right": range(1) })),
            with("run", json!({ "on": { "type": "boolean" } })),
            with("look", json!({ "yaw": range(MAX_LOOK), "pitch": range(MAX_LOOK) })),
            plain("lamp"),
            plain("shutter"),
            plain("use"),
            plain("restart"),
            plain("begin"),
            with("wind", json!({ "on": { "type": "boolean" } })),
            with("hold", json!({ "on": { "type": "boolean" } })),
            with("creep", json!({ "on": { "type": "boolean" } })),
        ] })
    }

    fn reset(&mut self, seed: u64) {
        *self = MineHost::new(seed);
    }

    fn start_at(&mut self, start: &str) -> Result<(), String> {
        let start = Start::from_name(start).ok_or_else(|| {
            format!(
                "start {start:?} is unknown; expected \"surface\", \"underground\" or \"dream\""
            )
        })?;
        *self = MineHost::starting(self.seed, start);
        Ok(())
    }

    fn start(&self) -> Option<&str> {
        Some(self.start.name())
    }

    fn start_of_unmarked_logs(&self) -> Option<&str> {
        Some(Start::Underground.name())
    }

    fn step(&mut self, inputs: &[Value]) -> Result<(), String> {
        let commands = inputs.iter().map(command).collect::<Result<Vec<_>, _>>()?;
        let restarted = commands.iter().any(|command| command.starts_over());
        for input in commands {
            self.log.push(self.runner.tick(), input);
        }
        self.runner.step(&self.log);
        self.seen
            .follow(self.runner.sim(), self.runner.tick(), restarted);
        let block = sounds::render(&mut self.mixer, self.runner.sim());
        self.capture.push(block.summary);
        Ok(())
    }

    fn save(&self, game: &str) -> Result<Save, String> {
        let origin = Origin {
            game,
            start: Some(self.start.name()),
            seed: self.seed,
        };
        host::saved(&self.runner, &self.log, origin)
    }

    fn load(&mut self, save: &Save) -> Result<(), String> {
        let seen = Seen::new(&Mine::starting(save.seed, self.start), save.seed);
        let loaded = Runner::load(Mine::starting(save.seed, self.start), save);
        (self.runner, self.log) = loaded.map_err(|error| error.to_string())?;
        self.seed = save.seed;
        let mut restarts = self.log.events().iter().rev();
        let restart = restarts.find(|event| event.input.starts_over());
        let began = restart.map_or(0, |event| event.tick + 1);
        self.seen = seen.resumed(self.runner.sim(), save.tick, began);
        self.mixer = sounds::mixer();
        self.capture = Capture::starting_at(AudioFormat::DEFAULT, save.tick);
        self.loaded = Some(save.clone());
        Ok(())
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
        let mine = self.runner.sim();
        look::scene3(mine, self.runner.tick(), look::eye(mine))
    }

    fn overlay(&self, size: (u32, u32)) -> Vec<PixelRect> {
        self.seen
            .overlay(self.runner.sim(), self.runner.tick(), size)
    }

    fn audio(&self) -> &Capture {
        &self.capture
    }

    fn input_log(&self) -> Vec<u8> {
        self.log.to_bytes()
    }

    fn read_log(&self, bytes: &[u8]) -> Result<Vec<Batch>, String> {
        host::batches(bytes, |command: &Command| to_json(*command))
    }

    fn replay_audio(
        &self,
        to: u64,
        sink: &mut dyn FnMut(u64, &Block, &Mixer) -> Result<(), String>,
    ) -> Result<(), String> {
        self.capture.range(self.capture.first(), to)?;
        let sim = Mine::starting(self.seed, self.start);
        let mut runner = host::first_tick(sim, self.seed, self.loaded.as_ref())?;
        let mut mixer = sounds::mixer();
        for tick in self.capture.first()..to {
            runner.step(&self.log);
            let block = sounds::render(&mut mixer, runner.sim());
            sink(tick, &block, &mixer)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_round_trips_through_json() {
        for input in [
            Command::Move {
                forward: -1,
                right: 1,
            },
            Command::Run(true),
            Command::Look {
                yaw: -9_000,
                pitch: 8,
            },
            Command::Lamp,
            Command::Shutter,
            Command::Use,
            Command::Restart,
            Command::Begin,
            Command::Wind(true),
            Command::Hold(true),
        ] {
            assert_eq!(command(&to_json(input)), Ok(input));
        }
    }

    #[test]
    fn a_named_start_moves_the_player_and_a_reset_returns_to_the_surface() {
        let mut host = MineHost::new(5);
        assert_eq!(host.start(), Some("surface"));
        assert!(host.mine().on_surface());
        host.start_at("underground").unwrap();
        assert_eq!((host.start(), host.seed()), (Some("underground"), 5));
        assert!(!host.mine().on_surface() && host.mine().has_lamp());
        assert!(host.start_at("cellar").unwrap_err().contains("surface"));
        host.reset(6);
        assert!(host.mine().on_surface());
    }

    fn matches_schema(schema: &Value, value: &Value) -> bool {
        if let Some(choices) = schema.get("oneOf").and_then(Value::as_array) {
            return choices
                .iter()
                .filter(|choice| matches_schema(choice, value))
                .count()
                == 1;
        }
        if let Some(expected) = schema.get("const") {
            return expected == value;
        }
        match schema["type"].as_str() {
            Some("boolean") => value.is_boolean(),
            Some("integer") => value.as_i64().is_some_and(|number| {
                number >= schema["minimum"].as_i64().unwrap()
                    && number <= schema["maximum"].as_i64().unwrap()
            }),
            Some("object") => value.as_object().is_some_and(|object| {
                schema["required"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|name| object.contains_key(name.as_str().unwrap()))
                    && object.iter().all(|(name, field)| {
                        schema["properties"]
                            .get(name)
                            .is_some_and(|schema| matches_schema(schema, field))
                    })
            }),
            _ => panic!("the test does not know the schema {schema}"),
        }
    }

    #[test]
    fn every_accepted_command_validates_against_the_schema() {
        let schema = MineHost::new(1).input_schema();
        let mut accepted = vec![
            Command::Run(true),
            Command::Run(false),
            Command::Lamp,
            Command::Shutter,
            Command::Use,
            Command::Restart,
            Command::Begin,
            Command::Wind(true),
            Command::Wind(false),
            Command::Hold(true),
            Command::Hold(false),
            Command::Creep(true),
            Command::Creep(false),
        ];
        for forward in -1..=1 {
            for right in -1..=1 {
                accepted.push(Command::Move { forward, right });
            }
        }
        for angle in [-MAX_LOOK, 0, MAX_LOOK] {
            accepted.push(Command::Look {
                yaw: angle,
                pitch: -angle,
            });
        }
        let mut kinds = std::collections::BTreeSet::new();
        for input in accepted {
            let value = to_json(input);
            assert_eq!(command(&value), Ok(input));
            assert!(matches_schema(&schema, &value), "{value}");
            kinds.insert(match input {
                Command::Move { .. } => "move",
                Command::Run(_) => "run",
                Command::Look { .. } => "look",
                Command::Lamp => "lamp",
                Command::Shutter => "shutter",
                Command::Use => "use",
                Command::Restart => "restart",
                Command::Begin => "begin",
                Command::Wind(_) => "wind",
                Command::Hold(_) => "hold",
                Command::Creep(_) => "creep",
            });
        }
        assert_eq!(kinds.len(), schema["oneOf"].as_array().unwrap().len());
    }

    #[test]
    fn malformed_inputs_are_refused_and_change_nothing() {
        let mut host = MineHost::new(1);
        for bad in [
            json!(1),
            json!({}),
            json!({ "type": "jump" }),
            json!({ "type": "move", "forward": 2, "right": 0 }),
            json!({ "type": "move", "forward": 1 }),
            json!({ "type": "run", "on": 1 }),
            json!({ "type": "look", "yaw": 0.5, "pitch": 0 }),
            json!({ "type": "look", "yaw": 36_001, "pitch": 0 }),
            json!({ "type": "use", "on": true }),
        ] {
            assert!(!matches_schema(&host.input_schema(), &bad), "{bad}");
            assert!(
                host.step(&[json!({ "type": "lamp" }), bad.clone()])
                    .is_err(),
                "{bad}"
            );
        }
        assert_eq!(host.tick(), 0);
        assert!(host.log().is_empty());
    }

    #[test]
    fn the_replayed_audio_matches_the_captured_audio() {
        let mut host = MineHost::new(3);
        host.step(&[
            json!({ "type": "lamp" }),
            json!({ "type": "move", "forward": 1, "right": 0 }),
        ])
        .unwrap();
        for _ in 0..90 {
            host.step(&[]).unwrap();
        }
        let mut replayed = Vec::new();
        host.replay_audio(host.tick(), &mut |_, block, _| {
            replayed.push(block.summary);
            Ok(())
        })
        .unwrap();
        assert_eq!(replayed, host.audio().range(0, host.tick()).unwrap());
        assert_eq!(host.scene3().tick, 91);
    }
}
