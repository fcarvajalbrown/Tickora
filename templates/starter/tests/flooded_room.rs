use std::path::Path;

use serde_json::{Map, Value, json};
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::parts::{Lamp, Outcome};
use tickora_app::Place;
use tickora_core::ecs::Component;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::sim::{Origin, Runner};
use tickora_mcp::game::{Field, Words};
use tickora_objects::{LampState, MeterStates, Placed, WaterState};
use tickora_physics::Body;
use tickora_play::Mover;

const SEED: u64 = 1;
const SCENARIO: &str = include_str!("../scenarios/flooded_room.json");
const STAND: Command = Command::Move {
    forward: 0,
    right: 0,
};
const FORWARD: Command = Command::Move {
    forward: 1,
    right: 0,
};

struct Bot {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
    batches: Vec<(u64, Command)>,
    seen: Vec<(u64, &'static str)>,
}

fn flooded_room() -> Cellar {
    Cellar::at(SEED, Place::named("flooded_room")).unwrap_or_else(|error| panic!("{error}"))
}

fn said(command: &Command) -> Value {
    let (name, values) = command.say();
    let form = Command::FORMS.iter().find(|form| form.name == name);
    let mut said = Map::from_iter([("type".to_string(), json!(name))]);
    for (field, value) in form.unwrap().fields.iter().zip(values) {
        let (name, value) = match field {
            Field::Whole { name, .. } => (name, json!(value)),
            Field::Flag(name) => (name, json!(value != 0)),
            Field::Text { name, .. } => (name, json!("")),
        };
        said.insert(name.to_string(), value);
    }
    Value::Object(said)
}

impl Bot {
    fn new() -> Bot {
        Bot {
            runner: Runner::new(flooded_room(), SEED),
            log: InputLog::new(),
            batches: Vec::new(),
            seen: Vec::new(),
        }
    }

    fn cellar(&self) -> &Cellar {
        self.runner.sim()
    }

    fn feet(&self) -> [f64; 3] {
        let feet: &tickora_core::noise::Location = self.cellar().player();
        [feet.x, feet.y, feet.z].map(Fx::to_f64)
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
        let (feet, ending) = (self.feet(), self.cellar().ending_text());
        panic!("{what}: not after {most} ticks, he is at {feet:?}, {ending:?}");
    }

    fn looks_at(&mut self, [x, y, z]: [f64; 3]) {
        let eye = self.cellar().eye();
        let (dx, dy) = (x - eye.x.to_f64(), y - eye.y.to_f64());
        let yaw = (dy.atan2(dx).to_degrees() * 100.0) as i32;
        let pitch = ((z - eye.z.to_f64()).atan2(dx.hypot(dy)).to_degrees() * 100.0) as i32;
        let mover: Mover = *self.cellar().player();
        let yaw = (yaw - mover.yaw + 18_000).rem_euclid(36_000) - 18_000;
        let pitch = pitch - mover.pitch;
        self.says(Command::Look { yaw, pitch });
    }

    fn faces(&mut self, x: f64, y: f64) {
        let height = self.cellar().eye().z.to_f64();
        self.looks_at([x, y, height]);
    }

    fn state<T: Component>(&self, name: &str) -> &T {
        let level = self.cellar().plan().level();
        let id = level.objects().find(|it| it.name == name).unwrap().id();
        let world = self.cellar().what_there_is();
        let placed = world.query::<Placed>().into_iter();
        let mut placed = placed.filter(|(_, placed)| placed.id == id.as_str());
        world.get(placed.next().unwrap().0).unwrap()
    }

    fn water(&self) -> &WaterState {
        self.state("Pool")
    }

    fn breath(&self) -> f64 {
        let meters: &MeterStates = self.cellar().player();
        meters.get("breath").unwrap().value().to_f64()
    }

    fn shows(&mut self, what: &'static str) {
        self.seen.push((self.runner.tick(), what));
    }

    fn wades_in(&mut self) {
        self.wait(10);
        self.shows("01_the_room");
        self.faces(700.0, 300.0);
        self.says(FORWARD);
        self.waits_until("the shallow part", 300, |bot| bot.feet()[0] > 700.0);
        assert!(!self.cellar().swims());
        self.faces(1_000.0, 130.0);
        self.waits_until("deep water", 400, |bot| bot.cellar().swims());
        assert!(self.water().holds_him && !self.water().covers_his_eyes);
    }

    fn lets_the_water_in(&mut self) {
        self.waits_until("the lever", 400, |bot| bot.feet()[0] > 960.0);
        self.says(STAND);
        self.wait(40);
        self.looks_at([1_000.0, 26.0, -40.0]);
        self.wait(2);
        self.shows("02_the_lever");
        self.says(Command::Use);
        assert!(self.cellar().holds().is_some(), "{:?}", self.feet());
        for _ in 0..40 {
            self.says(Command::Look {
                yaw: 0,
                pitch: -150,
            });
        }
        self.says(Command::LetGo);
        assert!(self.state::<LampState>("Lamp the water puts out").lit);
        self.waits_until("the full pool", 900, |bot| bot.water().share == Fx::ONE);
        self.faces(700.0, 300.0);
        self.wait(2);
        self.shows("03_the_pool_is_full");
        assert!(!self.state::<LampState>("Lamp the water puts out").lit);
        let middle = |bot: &Bot, name: &str| bot.state::<Body>(name).place.at.z.to_f64();
        assert!(middle(self, "Crate that floats") > -50.0);
        assert!(middle(self, "Crate of iron") < -75.0);
    }

    fn dives_under_the_wall(&mut self) {
        if !self.cellar().player::<Lamp>().on {
            self.says(Command::Lamp);
        }
        assert!(self.cellar().player::<Lamp>().on);
        self.faces(960.0, 300.0);
        self.says(FORWARD);
        self.waits_until("the middle of the pool", 300, |bot| bot.feet()[1] > 290.0);
        self.says(STAND);
        self.faces(1_400.0, 300.0);
        self.says(Command::Crouch(true));
        self.wait(60);
        self.shows("04_two_metres_before_the_opening");
        self.says(FORWARD);
        self.waits_until("the wall", 300, |bot| bot.feet()[0] > 1_090.0);
        self.shows("04_under_water");
        assert!(self.water().covers_his_eyes);
        assert!(!self.cellar().player::<Lamp>().on);
        assert!(self.breath() < 100.0);
        self.waits_until("the other side", 400, |bot| bot.feet()[0] > 1_260.0);
        self.says(Command::Crouch(false));
        self.looks_at([1_450.0, 300.0, 40.0]);
        self.shows("05_the_surface_from_below");
        self.waits_until("air", 400, |bot| !bot.water().covers_his_eyes);
        assert!(self.breath() > 0.0 && self.breath() < 90.0);
    }

    fn climbs_out_and_leaves(&mut self) {
        self.faces(1_700.0, 300.0);
        self.waits_until("the far shore", 600, |bot| bot.feet()[2] > 29.0);
        self.waits_until("the way out", 300, |bot| bot.feet()[0] > 1_790.0);
        self.says(STAND);
        assert_eq!(self.breath(), 100.0);
        self.looks_at([1_890.0, 300.0, 150.0]);
        self.shows("06_the_way_out");
        self.says(Command::Use);
        assert_eq!(self.cellar().outcome(), Outcome::Escaped);
        self.wait(20);
    }

    fn plays(&mut self) {
        self.wades_in();
        self.lets_the_water_in();
        self.dives_under_the_wall();
        self.climbs_out_and_leaves();
    }

    fn scenario(&self, name: &str, expect: &[Value]) -> String {
        let batches = self.batches.iter();
        let batches = batches.map(|(tick, command)| json!({"at": tick, "inputs": [said(command)]}));
        let lines = |lines: Vec<String>| lines.join(",\n    ");
        let batches = batches.map(|it| it.to_string()).collect();
        let expect = expect.iter().map(Value::to_string).collect();
        format!(
            "{{\n  \"name\": \"{name}\",\n  \"host\": \"starter-game\",\n  \"seed\": {SEED},\n  \"start\": \"flooded_room\",\n  \"inputs\": [\n    {}\n  ],\n  \"run_to\": {},\n  \"expect\": [\n    {}\n  ]\n}}\n",
            lines(batches),
            self.runner.tick(),
            lines(expect),
        )
    }
}

#[test]
fn a_bot_wades_swims_dives_and_climbs_out_of_the_flooded_room() {
    let mut bot = Bot::new();
    bot.plays();
    let mistakes: Vec<&str> = bot.cellar().things().mistakes().collect();
    assert_eq!(mistakes, Vec::<&str>::new());
    let last = bot.runner.tick();
    let played = bot.scenario(
        "wade in, let the water rise, dive under a wall and climb out on the far shore",
        &[
            json!({"at": last, "state_hash": bot.runner.state_hash().to_string()}),
            json!({"at": last, "replay_hash": bot.runner.replay_hash().hash.to_string()}),
        ],
    );
    let pictures = bot.seen.iter().map(|(tick, name)| {
        json!({"at": tick, "screenshot": format!("../work/look/{name}"), "width": 960, "height": 540, "tolerance": "low"})
    });
    let pictures: Vec<Value> = pictures.collect();
    let look = bot.scenario("pictures of the flooded room", &pictures);
    if let Some(folder) = std::env::var_os("STARTER_FLOODED_ROOM_SCENARIOS") {
        let folder = Path::new(&folder);
        std::fs::write(folder.join("flooded_room.json"), &played).unwrap();
        std::fs::write(folder.join("look_flooded_room.json"), &look).unwrap();
        return;
    }
    assert_eq!(played, SCENARIO.replace("\r\n", "\n"));
}

#[test]
fn saved_at_any_moment_the_water_goes_on_the_same() {
    let mut bot = Bot::new();
    bot.plays();
    let last = bot.runner.tick();
    let mut runner = Runner::new(flooded_room(), SEED);
    let (mut hashes, mut saves) = (Vec::new(), Vec::new());
    for tick in 0..last {
        if tick % 97 == 0 {
            saves.push((tick, runner.save(Origin::default(), &bot.log).unwrap()));
        }
        runner.step(&bot.log);
        hashes.push(runner.state_hash());
    }
    assert_eq!(hashes.last(), Some(&bot.runner.state_hash()));
    for (after, save) in saves {
        let (mut loaded, _) = Runner::load(flooded_room(), &save).unwrap();
        for tick in after..last.min(after + 150) {
            loaded.step(&bot.log);
            let same = hashes[tick as usize];
            assert_eq!(loaded.state_hash(), same, "saved after {after}, at {tick}");
        }
    }
}

#[test]
fn who_stays_under_runs_out_of_air() {
    let mut bot = Bot::new();
    bot.wades_in();
    bot.says(STAND);
    bot.says(Command::Crouch(true));
    bot.waits_until("no air", 1_600, |bot| {
        bot.cellar().outcome() == Outcome::Caught
    });
    assert_eq!(bot.cellar().ending_text(), Some("There was no air left."));
}

#[test]
fn a_level_without_water_has_no_meter_for_air() {
    let cellar = Cellar::at(SEED, Place::default()).unwrap();
    assert!(cellar.plan().meters.is_empty());
    assert!(!flooded_room().plan().meters.is_empty());
}
