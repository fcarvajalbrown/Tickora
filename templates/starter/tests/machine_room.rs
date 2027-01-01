use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command as Process;
use std::sync::Arc;

use serde_json::{Map, Value, json};
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::level::Plan;
use starter_game::parts::Outcome;
use tickora_app::Place;
use tickora_audio::component::audio_rng;
use tickora_core::ecs::Component;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::sim::{Origin, Runner};
use tickora_mcp::game::{Field, Words};
use tickora_objects::{CrankState, DoorState, Placed};
use tickora_physics::{Axes, Body};
use tickora_play::Mover;

const SEED: u64 = 1;
const STAND: Command = Command::Move {
    forward: 0,
    right: 0,
};
const LEVEL: &str = include_str!("../levels/machine_room.level.json");
const SCENARIO: &str = include_str!("../scenarios/machine_room.json");

struct Bot {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
    batches: Vec<(u64, Command)>,
    seen: Vec<(u64, &'static str)>,
}

fn machine_room() -> Cellar {
    Cellar::at(SEED, Place::named("machine_room")).unwrap_or_else(|error| panic!("{error}"))
}

fn said(command: &Command) -> Value {
    let (name, values) = command.say();
    let form = Command::FORMS.iter().find(|form| form.name == name);
    let mut said = Map::from_iter([("type".to_string(), json!(name))]);
    for (field, value) in form.unwrap().fields.iter().zip(values) {
        let name = match field {
            Field::Whole { name, .. } | Field::Flag(name) | Field::Text { name, .. } => name,
        };
        said.insert(name.to_string(), json!(value));
    }
    Value::Object(said)
}

impl Bot {
    fn of(cellar: Cellar) -> Bot {
        Bot {
            runner: Runner::new(cellar, SEED),
            log: InputLog::new(),
            batches: Vec::new(),
            seen: Vec::new(),
        }
    }

    fn cellar(&self) -> &Cellar {
        self.runner.sim()
    }

    fn feet(&self) -> Location {
        *self.cellar().player()
    }

    fn says(&mut self, command: Command) {
        self.batches.push((self.runner.tick(), command));
        self.log.push(self.runner.tick(), command);
        self.wait(1);
    }

    fn wait(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.runner.step(&self.log);
        }
    }

    fn waits_until(&mut self, what: &str, most: u32, is_so: impl Fn(&Bot) -> bool) {
        for _ in 0..most {
            if is_so(self) {
                return;
            }
            self.wait(1);
        }
        panic!("{what}: not after {most} ticks, he is at {:?}", self.feet());
    }

    fn looks_at(&mut self, x: f64, y: f64, z: f64) {
        let eye = self.cellar().eye();
        let (dx, dy) = (x - eye.x.to_f64(), y - eye.y.to_f64());
        let yaw = (dy.atan2(dx).to_degrees() * 100.0) as i32;
        let pitch = ((z - eye.z.to_f64()).atan2(dx.hypot(dy)).to_degrees() * 100.0) as i32;
        let mover: Mover = *self.cellar().player();
        let yaw = (yaw - mover.yaw + 18_000).rem_euclid(36_000) - 18_000;
        let pitch = pitch - mover.pitch;
        self.says(Command::Look { yaw, pitch });
    }

    fn goes_forward(&mut self) {
        self.says(Command::Move {
            forward: 1,
            right: 0,
        });
    }

    fn walks_to(&mut self, x: f64, y: f64) {
        let height = self.feet().z.to_f64() + 130.0;
        self.looks_at(x, y, height);
        self.goes_forward();
        let mut nearest = f64::MAX;
        for _ in 0..400 {
            let at = self.feet();
            let left = (at.x.to_f64() - x).hypot(at.y.to_f64() - y);
            if left > nearest || left < 3.0 {
                break;
            }
            nearest = left;
            self.wait(1);
        }
        self.says(STAND);
    }

    fn state<T: Component>(&self, name: &str) -> &T {
        let level = self.cellar().plan().level();
        let id = level.objects().find(|it| it.name == name).unwrap().id();
        let world = self.cellar().what_there_is();
        let placed = world.query::<Placed>().into_iter();
        let mut placed = placed.filter(|(_, placed)| placed.id == id.as_str());
        world.get(placed.next().unwrap().0).unwrap()
    }

    fn climbs(&self) -> bool {
        self.cellar().things().objects().is_climbing()
    }

    fn holds(&self) -> Option<&str> {
        self.cellar().holds()
    }

    fn shows(&mut self, what: &'static str) {
        self.seen.push((self.runner.tick(), what));
    }

    fn climbs_the_ladder(&mut self) {
        self.wait(10);
        self.shows("01_the_ladder");
        self.walks_to(100.0, 325.0);
        self.looks_at(100.0, 392.0, 120.0);
        self.says(Command::Use);
        assert!(self.climbs(), "{:?}", self.cellar().prompt());
        self.goes_forward();
        self.wait(80);
        self.shows("02_on_the_ladder");
        self.waits_until("the top of the ladder", 300, |bot| !bot.climbs());
        self.says(STAND);
        assert!(self.feet().z > Fx::from_int(245), "{:?}", self.feet());
    }

    fn pulls_himself_up(&mut self) {
        self.walks_to(100.0, 535.0);
        self.looks_at(100.0, 592.0, 340.0);
        self.says(Command::Use);
        assert!(self.climbs(), "{:?}", self.cellar().prompt());
        self.waits_until("the ledge", 90, |bot| !bot.climbs());
        assert!(self.feet().z > Fx::from_int(395), "{:?}", self.feet());
    }

    fn calls_the_lift(&mut self) {
        self.walks_to(110.0, 715.0);
        self.looks_at(26.0, 720.0, 530.0);
        self.wait(2);
        self.shows("03_the_lever");
        self.says(Command::Use);
        assert_eq!(self.holds(), Some("lever-mr01"));
        for _ in 0..40 {
            self.says(Command::Look {
                yaw: 0,
                pitch: -150,
            });
        }
        self.shows("04_the_lever_pulled");
        self.says(Command::LetGo);
        assert!(self.state::<CrankState>("Lever").open);
        self.waits_until("the lift above", 500, |bot| {
            bot.state::<Body>("Lift").place.at.z > Fx::from_ratio(3_899, 10)
        });
    }

    fn rides_down(&mut self) {
        self.walks_to(100.0, 760.0);
        self.shows("05_the_lift");
        self.walks_to(100.0, 900.0);
        assert!(self.feet().z > Fx::from_int(395), "{:?}", self.feet());
        self.looks_at(100.0, 945.0, 402.0);
        self.says(Command::Use);
        self.waits_until("the lift below", 500, |bot| bot.feet().z < Fx::from_int(11));
        self.wait(30);
    }

    fn opens_the_gate(&mut self) {
        self.walks_to(110.0, 1_105.0);
        self.looks_at(32.0, 1_110.0, 115.0);
        self.wait(2);
        self.shows("06_the_valve");
        self.says(Command::Use);
        assert_eq!(self.holds(), Some("wheel-mr01"));
        for tick in 0..260 {
            if self.state::<CrankState>("Valve").end == Some(true) {
                break;
            }
            let way = Axes::from_degrees(Fx::ZERO, Fx::from_int(tick * 12), Fx::ZERO).forward;
            let [yaw, pitch] = [way.x, way.y].map(|part| part * Fx::from_int(300));
            let [yaw, pitch] = [yaw, pitch].map(|part| part.floor_to_int() as i32);
            self.says(Command::Look { yaw, pitch });
        }
        self.says(Command::LetGo);
        assert_eq!(self.state::<CrankState>("Valve").end, Some(true));
        self.waits_until("the gate", 200, |bot| {
            bot.state::<DoorState>("Gate").swing == 90
        });
    }

    fn gets_out(&mut self) {
        self.looks_at(100.0, 1_200.0, 110.0);
        self.wait(2);
        self.shows("07_the_gate_open");
        self.walks_to(100.0, 1_180.0);
        self.walks_to(100.0, 1_310.0);
        self.looks_at(100.0, 1_385.0, 110.0);
        self.says(Command::Use);
        assert_eq!(self.cellar().outcome(), Outcome::Escaped);
        self.wait(20);
    }

    fn plays(&mut self) {
        self.climbs_the_ladder();
        self.pulls_himself_up();
        self.calls_the_lift();
        self.rides_down();
        self.opens_the_gate();
        self.gets_out();
    }

    fn scenario(&self, name: &str, expect: &[Value]) -> String {
        let batches = self.batches.iter();
        let batches = batches.map(|(tick, command)| json!({"at": tick, "inputs": [said(command)]}));
        let lines = |lines: Vec<String>| lines.join(",\n    ");
        let batches = batches.map(|it| it.to_string()).collect();
        let expect = expect.iter().map(Value::to_string).collect();
        format!(
            "{{\n  \"name\": \"{name}\",\n  \"host\": \"starter-game\",\n  \"seed\": {SEED},\n  \"start\": \"machine_room\",\n  \"inputs\": [\n    {}\n  ],\n  \"run_to\": {},\n  \"expect\": [\n    {}\n  ]\n}}\n",
            lines(batches),
            self.runner.tick(),
            lines(expect),
        )
    }
}

#[test]
fn a_bot_wins_the_machine_room_with_all_five_machines() {
    let mut bot = Bot::of(machine_room());
    bot.plays();
    let mistakes: Vec<&str> = bot.cellar().things().mistakes().collect();
    assert_eq!(mistakes, Vec::<&str>::new());
    let last = bot.runner.tick();
    let played = bot.scenario(
        "climb a ladder and a ledge, call a lift with a lever, ride it down and open the gate with a valve",
        &[
            json!({"at": last, "state_hash": bot.runner.state_hash().to_string()}),
            json!({"at": last, "replay_hash": bot.runner.replay_hash().hash.to_string()}),
        ],
    );
    let pictures = bot.seen.iter().map(|(tick, name)| {
        json!({"at": tick, "screenshot": format!("../work/look/{name}"), "width": 960, "height": 540, "tolerance": "low"})
    });
    let pictures: Vec<Value> = pictures.collect();
    let look = bot.scenario("pictures of the machine room", &pictures);
    if let Some(folder) = std::env::var_os("STARTER_MACHINE_ROOM_SCENARIOS") {
        let folder = Path::new(&folder);
        std::fs::write(folder.join("machine_room.json"), &played).unwrap();
        std::fs::write(folder.join("look_machine_room.json"), &look).unwrap();
        return;
    }
    assert_eq!(played, SCENARIO.replace("\r\n", "\n"));
}

#[test]
fn saved_at_any_moment_the_machines_go_on_the_same() {
    let mut bot = Bot::of(machine_room());
    bot.plays();
    let last = bot.runner.tick();
    let mut runner = Runner::new(machine_room(), SEED);
    let mut hashes = Vec::new();
    let mut saves = Vec::new();
    let mut busy = BTreeSet::new();
    for tick in 0..last {
        let cellar = runner.sim();
        let climbs = cellar.things().objects().climbs();
        let does = (
            cellar.holds().map(str::to_string),
            climbs.map(str::to_string),
        );
        if tick % 151 == 0 || busy.insert(does) {
            saves.push((tick, runner.save(Origin::default(), &bot.log).unwrap()));
        }
        runner.step(&bot.log);
        hashes.push(runner.state_hash());
    }
    assert_eq!(busy.len(), 5, "{busy:?}");
    for (after, save) in saves {
        let (mut loaded, _) = Runner::load(machine_room(), &save).unwrap();
        for tick in after..last.min(after + 200) {
            loaded.step(&bot.log);
            let same = hashes[tick as usize];
            assert_eq!(loaded.state_hash(), same, "saved after {after}, at {tick}");
        }
    }
}

#[test]
fn he_pushes_a_crate_only_where_the_level_says_so() {
    for (pushes, moved) in [(true, true), (false, false)] {
        let setting = format!(r#""pushes_things": {pushes}"#);
        let text = LEVEL.replace(r#""pushes_things": true"#, &setting);
        let plan = Plan::read(text.as_bytes()).unwrap();
        let mut bot = Bot::of(Cellar::new(Arc::new(plan), audio_rng(SEED)));
        bot.wait(30);
        let at = |bot: &Bot| bot.state::<Body>("Crate").place.at;
        let before = at(&bot);
        bot.looks_at(150.0, 60.0, 20.0);
        bot.goes_forward();
        bot.wait(90);
        let after = at(&bot);
        let far = (after.x - before.x)
            .to_f64()
            .hypot((after.y - before.y).to_f64());
        assert_eq!(far > 5.0, moved, "{far} cm where pushing is {pushes}");
    }
}

#[test]
fn the_scenario_of_the_machine_room_passes() {
    if std::env::var_os("STARTER_MACHINE_ROOM_SCENARIOS").is_some() {
        return;
    }
    let run = Process::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["scenario", "scenarios/machine_room.json"])
        .output()
        .expect("the scenario runner starts");
    let report = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success(), "{report}");
}
