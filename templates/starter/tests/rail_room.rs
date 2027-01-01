use std::path::Path;
use std::sync::Arc;

use serde_json::{Map, Value, json};
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::level::Plan;
use starter_game::parts::Outcome;
use tickora_app::Place;
use tickora_audio::component::audio_rng;
use tickora_core::console::Line;
use tickora_core::ecs::Component;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::sim::{Origin, Runner, Sim};
use tickora_mcp::game::{Field, Words};
use tickora_objects::{CartState, Placed, RopeState};
use tickora_physics::Body;
use tickora_play::Mover;

const SEED: u64 = 1;
const SCENARIO: &str = include_str!("../scenarios/rail_room.json");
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

fn rail_room() -> Cellar {
    Cellar::at(SEED, Place::named("rail_room")).unwrap_or_else(|error| panic!("{error}"))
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
            runner: Runner::new(rail_room(), SEED),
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

    fn place(&self, name: &str) -> [f64; 3] {
        let at = self.state::<Body>(name).place.at;
        [at.x, at.y, at.z].map(Fx::to_f64)
    }

    fn shows(&mut self, what: &'static str) {
        self.seen.push((self.runner.tick(), what));
    }

    fn goes_to(&mut self, x: f64, y: f64) {
        self.faces(x, y);
        self.says(FORWARD);
        self.waits_until(&format!("{x}, {y}"), 900, |bot| {
            let [at_x, at_y, _] = bot.feet();
            (at_x - x).hypot(at_y - y) < 12.0
        });
        self.says(STAND);
        self.wait(10);
    }

    fn pulls(&mut self, lever: [f64; 3]) {
        self.looks_at([lever[0], lever[1], lever[2] + 20.0]);
        self.wait(2);
        self.says(Command::Use);
        assert!(self.cellar().holds().is_some(), "{:?}", self.feet());
        for _ in 0..40 {
            self.says(Command::Look {
                yaw: 0,
                pitch: -150,
            });
        }
        self.says(Command::LetGo);
    }

    fn walks_through_the_rope(&mut self) {
        self.wait(70);
        self.shows("01_the_room");
        assert!(self.state::<RopeState>("Loose rope").rope.is_asleep());
        self.goes_to(200.0, 440.0);
        self.shows("02_in_the_rope");
        assert!(!self.state::<RopeState>("Loose rope").rope.is_asleep());
        self.goes_to(450.0, 430.0);
    }

    fn lifts_the_crates_with_the_winch(&mut self) {
        self.goes_to(440.0, 690.0);
        self.goes_to(430.0, 890.0);
        self.looks_at([430.0, 978.0, 115.0]);
        self.wait(2);
        self.shows("07_the_winch");
        self.says(Command::Use);
        assert_eq!(self.cellar().holds(), Some("wheel-rr53"));
        for step in 0..420_i32 {
            let turn = f64::from(step * 10).to_radians();
            let [yaw, pitch] = [turn.cos(), turn.sin()].map(|part| (part * 120.0) as i32);
            self.says(Command::Look { yaw, pitch });
        }
        self.says(Command::LetGo);
        self.wait(150);
        let lifted = self.place("Crates before the store");
        assert!(
            lifted[2] > 195.0,
            "{lifted:?} {:?}",
            self.state::<RopeState>("Rope of the winch").winch
        );
        self.wait(120);
        let held = self.place("Crates before the store");
        assert!((held[2] - lifted[2]).abs() < 1.0, "{held:?}");
        self.faces(200.0, 910.0);
        self.shows("08_the_crates_hang");
        self.goes_to(110.0, 910.0);
        self.looks_at([60.0, 910.0, 10.0]);
        self.wait(2);
        let before = self.cellar().things().objects().oil_ticks();
        self.says(Command::Use);
        assert!(self.cellar().things().objects().oil_ticks() > before);
        self.goes_to(440.0, 890.0);
        self.goes_to(440.0, 690.0);
        self.goes_to(450.0, 430.0);
    }

    fn sends_the_tub_to_the_side(&mut self) {
        self.goes_to(900.0, 400.0);
        self.pulls([900.0, 307.0, 110.0]);
        self.goes_to(700.0, 400.0);
        self.pulls([700.0, 307.0, 110.0]);
        self.waits_until("the rolling tub", 200, |bot| {
            bot.state::<CartState>("Tub cart").speed > Fx::from_int(150)
        });
        self.faces(900.0, 150.0);
        self.wait(50);
        self.shows("03_the_tub_rolls");
        self.waits_until("the tub at the end", 900, |bot| {
            !bot.state::<CartState>("Tub cart").moves && bot.place("Tub cart")[0] > 1_500.0
        });
        let tub = self.place("Tub cart");
        assert!((tub[1] - 480.0).abs() < 6.0, "{tub:?}");
    }

    fn rides_the_flat_cart(&mut self) {
        self.goes_to(560.0, 690.0);
        self.faces(560.0, 780.0);
        self.says(FORWARD);
        self.says(Command::Jump);
        self.waits_until("the deck", 200, |bot| {
            let [_, y, z] = bot.feet();
            y > 765.0 && z > 29.0
        });
        self.says(STAND);
        self.wait(20);
        self.looks_at([640.0, 725.0, 190.0]);
        self.wait(2);
        self.says(Command::Use);
        assert!(self.cellar().holds().is_some(), "{:?}", self.feet());
        self.shows("04_the_bell_rope");
        for _ in 0..30 {
            self.says(Command::Look {
                yaw: 0,
                pitch: -100,
            });
        }
        self.says(Command::LetGo);
        self.waits_until("the ride", 60, |bot| {
            bot.state::<CartState>("Flat cart").moves
        });
        self.faces(1_400.0, 780.0);
        self.wait(120);
        self.shows("05_the_ride");
        self.waits_until("the end of the ride", 1_200, |bot| {
            !bot.state::<CartState>("Flat cart").moves
        });
        let (feet, cart) = (self.feet(), self.place("Flat cart"));
        assert!(cart[0] > 1_000.0, "{cart:?}");
        assert!((feet[0] - cart[0]).hypot(feet[1] - cart[1]) < 80.0);
        assert!((feet[2] - 30.0).abs() < 2.0, "{feet:?}");
    }

    fn drops_the_crate_and_leaves(&mut self) {
        self.goes_to(1_080.0, 680.0);
        self.looks_at([1_000.0, 520.0, 180.0]);
        self.wait(2);
        self.shows("06_the_chain");
        assert!(self.place("Crate on the chain")[2] > 100.0);
        self.pulls([1_171.0, 680.0, 110.0]);
        self.waits_until("the fallen crate", 200, |bot| {
            bot.place("Crate on the chain")[2] < 3.0
        });
        self.says(Command::Run(true));
        self.goes_to(1_250.0, 330.0);
        self.goes_to(1_690.0, 310.0);
        self.looks_at([1_780.0, 300.0, 120.0]);
        self.wait(2);
        self.says(Command::Use);
        assert_eq!(self.cellar().outcome(), Outcome::Escaped);
        self.wait(20);
    }

    fn plays(&mut self) {
        self.walks_through_the_rope();
        self.lifts_the_crates_with_the_winch();
        self.sends_the_tub_to_the_side();
        self.rides_the_flat_cart();
        self.drops_the_crate_and_leaves();
    }

    fn scenario(&self, name: &str, expect: &[Value]) -> String {
        let batches = self.batches.iter();
        let batches = batches.map(|(tick, command)| json!({"at": tick, "inputs": [said(command)]}));
        let lines = |lines: Vec<String>| lines.join(",\n    ");
        let batches = batches.map(|it| it.to_string()).collect();
        let expect = expect.iter().map(Value::to_string).collect();
        format!(
            "{{\n  \"name\": \"{name}\",\n  \"host\": \"starter-game\",\n  \"seed\": {SEED},\n  \"start\": \"rail_room\",\n  \"inputs\": [\n    {}\n  ],\n  \"run_to\": {},\n  \"expect\": [\n    {}\n  ]\n}}\n",
            lines(batches),
            self.runner.tick(),
            lines(expect),
        )
    }
}

#[test]
fn a_bot_throws_the_switch_rides_a_cart_and_drops_the_crate() {
    let mut bot = Bot::new();
    bot.plays();
    let mistakes: Vec<&str> = bot.cellar().things().mistakes().collect();
    assert_eq!(mistakes, Vec::<&str>::new());
    let last = bot.runner.tick();
    let played = bot.scenario(
        "walk through a rope, lift crates with a winch, send a tub to the side track, ride a cart and drop a crate from its chain",
        &[
            json!({"at": last, "state_hash": bot.runner.state_hash().to_string()}),
            json!({"at": last, "replay_hash": bot.runner.replay_hash().hash.to_string()}),
        ],
    );
    let pictures = bot.seen.iter().map(|(tick, name)| {
        json!({"at": tick, "screenshot": format!("../work/look/{name}"), "width": 960, "height": 540, "tolerance": "low"})
    });
    let pictures: Vec<Value> = pictures.collect();
    let look = bot.scenario("pictures of the rail room", &pictures);
    if let Some(folder) = std::env::var_os("STARTER_RAIL_ROOM_SCENARIOS") {
        let folder = Path::new(&folder);
        std::fs::write(folder.join("rail_room.json"), &played).unwrap();
        std::fs::write(folder.join("look_rail_room.json"), &look).unwrap();
        return;
    }
    assert_eq!(played, SCENARIO.replace("\r\n", "\n"));
}

#[test]
fn saved_at_any_moment_ropes_and_carts_go_on_the_same() {
    let mut bot = Bot::new();
    bot.plays();
    let last = bot.runner.tick();
    let mut runner = Runner::new(rail_room(), SEED);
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
        let (mut loaded, _) = Runner::load(rail_room(), &save).unwrap();
        for tick in after..last.min(after + 150) {
            loaded.step(&bot.log);
            let same = hashes[tick as usize];
            assert_eq!(loaded.state_hash(), same, "saved after {after}, at {tick}");
        }
    }
}

#[test]
fn a_wound_winch_winds_itself_up_again_after_an_update_of_the_game() {
    let text = include_str!("../levels/rail_room.level.json");
    let driven = r#""drives": "rope-rr44","#;
    assert!(text.contains(driven));
    let plan = Plan::read(text.replace(driven, "").as_bytes()).unwrap();
    let plan = Arc::new(plan);
    let fresh = || Cellar::new(plan.clone(), audio_rng(SEED));
    let mut runner = Runner::new(fresh(), SEED);
    let mut log = InputLog::new();
    let line = Line::new("act rope-rr44 wind_up").unwrap();
    log.push(5, Command::Console(line));
    runner.run(&log, 400);
    let height = |runner: &Runner<Cellar>| {
        let world = runner.sim().what_there_is();
        let placed = world.query::<Placed>().into_iter();
        let mut crates = placed.filter(|(_, placed)| placed.id == "loose_thing-rr37");
        let body: &Body = world.get(crates.next().unwrap().0).unwrap();
        body.place.at.z.to_f64()
    };
    assert!(height(&runner) > 195.0, "{}", height(&runner));
    let kept = runner.sim().progress().unwrap().unwrap();
    let mut told = Vec::new();
    let next = fresh().with_progress(kept, &mut told).unwrap();
    assert_eq!(told, [""; 0]);
    let mut next = Runner::new(next, SEED);
    next.run(&InputLog::new(), 10);
    assert!(height(&next) < 30.0, "{}", height(&next));
    next.run(&InputLog::new(), 400);
    assert!(height(&next) > 195.0, "{}", height(&next));
}
