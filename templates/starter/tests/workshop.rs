use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command as Process;
use std::time::Duration;

use serde_json::{Map, Value, json};
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::game::Window;
use tickora_app::{
    ButtonInput, Game, KeyCode, KeyInput, MouseButton, MouseScrollDelta, Options, Place, Running,
    advance,
};
use tickora_core::ecs::{Component, FieldValue};
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::sim::{Origin, Runner};
use tickora_mcp::game::{Field, Words};
use tickora_objects::{CreatureState, HungState, Placed};
use tickora_physics::Body;
use tickora_play::Mover;

const SEED: u64 = 1;
const STAND: Command = Command::Move {
    forward: 0,
    right: 0,
};
const AFTER_THE_THROW: u32 = 420;

struct Bot {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
    batches: Vec<(u64, Command)>,
}

fn workshop() -> Cellar {
    Cellar::at(SEED, Place::named("workshop")).unwrap_or_else(|error| panic!("{error}"))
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

fn apart(a: Location, b: Location) -> f64 {
    let (x, y) = ((a.x - b.x).to_f64(), (a.y - b.y).to_f64());
    x.hypot(y)
}

impl Bot {
    fn new() -> Bot {
        Bot {
            runner: Runner::new(workshop(), SEED),
            log: InputLog::new(),
            batches: Vec::new(),
        }
    }

    fn cellar(&self) -> &Cellar {
        self.runner.sim()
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

    fn walks_to(&mut self, x: f64, y: f64) {
        self.looks_at(x, y, 110.0);
        self.says(Command::Move {
            forward: 1,
            right: 0,
        });
        let goal = Location::new(
            Fx::from_ratio((x * 100.0) as i64, 100),
            Fx::from_ratio((y * 100.0) as i64, 100),
            Fx::ZERO,
        );
        let mut nearest = f64::MAX;
        for _ in 0..400 {
            let left = apart(*self.cellar().player(), goal);
            if left > nearest || left < 3.0 {
                break;
            }
            nearest = left;
            self.wait(1);
        }
        self.says(STAND);
    }

    fn named<'a, T: Component>(&'a self, id: &str) -> &'a T {
        let world = self.cellar().what_there_is();
        let placed = world.query::<Placed>().into_iter();
        let mut placed = placed.filter(|(_, placed)| placed.id == id);
        world.get(placed.next().unwrap().0).unwrap()
    }

    fn id_of(&self, name: &str) -> String {
        let level = self.cellar().plan().level();
        let object = level.objects().find(|it| it.name == name).unwrap();
        object.id().to_string()
    }

    fn place(&self, name: &str) -> Location {
        self.named::<Body>(&self.id_of(name)).place.at
    }

    fn holds(&self, name: &str) -> bool {
        self.cellar().holds() == Some(self.id_of(name).as_str())
    }

    fn creature(&self) -> Location {
        let objects = self.cellar().things().objects();
        let world = self.cellar().what_there_is();
        objects.creatures(world).next().unwrap().at
    }

    fn sets_the_crate_before_the_door(&mut self) {
        self.wait(30);
        let at = self.place("Crate");
        self.looks_at(at.x.to_f64(), at.y.to_f64(), 25.0);
        self.says(Command::Use);
        assert!(self.holds("Crate"));
        self.looks_at(at.x.to_f64(), at.y.to_f64(), 80.0);
        self.wait(40);
        self.walks_to(255.0, 215.0);
        self.says(Command::Farther { notches: 3 });
        self.looks_at(300.0, 320.0, 60.0);
        self.wait(40);
        self.looks_at(300.0, 320.0, 15.0);
        self.wait(60);
        self.says(Command::LetGo);
        self.wait(60);
        assert_eq!(self.cellar().holds(), None);
    }

    fn pulls_the_drawer_open(&mut self) {
        self.walks_to(240.0, 110.0);
        self.looks_at(342.0, 110.0, 80.0);
        self.says(Command::Use);
        assert!(self.holds("Drawer"), "{:?}", self.cellar().holds());
        for _ in 0..40 {
            self.says(Command::Look {
                yaw: 0,
                pitch: -120,
            });
        }
        self.says(Command::LetGo);
        self.wait(20);
    }

    fn throws_the_stone(&mut self) {
        let at = self.place("Stone");
        self.looks_at(at.x.to_f64(), at.y.to_f64(), at.z.to_f64() + 5.0);
        self.says(Command::Use);
        assert!(self.holds("Stone"), "{:?}", self.cellar().holds());
        self.looks_at(240.0, 0.0, 190.0);
        self.wait(60);
        self.looks_at(100.0, 400.0, 170.0);
        self.wait(60);
        self.says(Command::Throw);
        assert_eq!(self.cellar().holds(), None);
    }

    fn plays(&mut self) {
        self.sets_the_crate_before_the_door();
        self.pulls_the_drawer_open();
        self.throws_the_stone();
    }

    fn goes_to_look(&self) -> String {
        let world = self.cellar().what_there_is();
        let creature = world.query::<CreatureState>()[0].1;
        let mode = creature.fields().into_iter().find(|it| it.0 == "mode");
        match mode.unwrap().1 {
            FieldValue::Text(mode) => mode,
            other => panic!("{other:?}"),
        }
    }

    fn inputs(&self) -> Value {
        let batches = self.batches.iter();
        batches
            .map(|(tick, command)| json!({"at": tick, "inputs": [said(command)]}))
            .collect()
    }
}

fn scenario() -> Value {
    serde_json::from_str(include_str!("../scenarios/workshop.json")).unwrap()
}

#[test]
fn a_crate_before_the_door_a_drawer_and_a_thrown_stone_that_calls_the_creature() {
    let mut bot = Bot::new();
    bot.sets_the_crate_before_the_door();
    let set_down = bot.place("Crate");
    let wanted = Location::new(Fx::from_int(300), Fx::from_int(330), Fx::ZERO);
    assert!(apart(set_down, wanted) < 45.0, "{set_down:?}");
    assert!(set_down.z < Fx::from_int(3), "{set_down:?}");
    let in_the_drawer = bot.place("Stone").x;
    bot.pulls_the_drawer_open();
    let drawer: &HungState = bot.named(&bot.id_of("Drawer"));
    assert!(drawer.open && drawer.at > Fx::from_int(30), "{drawer:?}");
    assert!(bot.place("Stone").x < in_the_drawer - Fx::from_int(25));
    assert_eq!(bot.goes_to_look(), "patrol");
    bot.throws_the_stone();
    let door = Location::new(Fx::from_int(300), Fx::from_int(400), Fx::ZERO);
    let before = apart(bot.creature(), door);
    let mut modes = BTreeSet::new();
    let mut nearest = before;
    for _ in 0..AFTER_THE_THROW {
        bot.wait(1);
        modes.insert(bot.goes_to_look());
        nearest = nearest.min(apart(bot.creature(), door));
    }
    assert!(modes.contains("investigate"), "{modes:?}");
    assert!(nearest < 130.0 && before > 200.0, "{before} {nearest}");
    if let Some(file) = std::env::var_os("STARTER_WORKSHOP_INPUTS") {
        let told = json!({"inputs": bot.inputs(), "run_to": bot.runner.tick()});
        std::fs::write(file, told.to_string()).unwrap();
    }
    let scenario = scenario();
    assert_eq!(scenario["inputs"], bot.inputs());
    let is_in = |name: &str, hash: u64| {
        let expected = scenario["expect"].as_array().unwrap().iter();
        let mut expected = expected.filter_map(|it| it[name].as_str());
        assert_eq!(expected.next_back(), Some(hash.to_string().as_str()));
    };
    is_in("state_hash", bot.runner.state_hash());
    is_in("replay_hash", bot.runner.replay_hash().hash);
}

#[test]
fn saved_at_any_moment_with_something_in_the_hand_it_goes_on_the_same() {
    let mut bot = Bot::new();
    bot.plays();
    bot.wait(120);
    let last = bot.runner.tick();
    let mut runner = Runner::new(workshop(), SEED);
    let mut hashes = Vec::new();
    let mut saves = Vec::new();
    let mut held = BTreeSet::new();
    for tick in 0..last {
        let holds = runner.sim().holds().map(str::to_string);
        if tick % 97 == 0 || !held.contains(&holds) {
            held.insert(holds);
            saves.push((tick, runner.save(Origin::default(), &bot.log).unwrap()));
        }
        runner.step(&bot.log);
        hashes.push(runner.state_hash());
    }
    assert_eq!(held.len(), 4, "{held:?}");
    for (after, save) in saves {
        let (mut loaded, _) = Runner::load(workshop(), &save).unwrap();
        for tick in after..last {
            loaded.step(&bot.log);
            let same = hashes[tick as usize];
            assert_eq!(loaded.state_hash(), same, "saved after {after}, at {tick}");
        }
    }
}

#[test]
fn the_left_button_holds_a_crate_the_wheel_moves_it_and_the_right_one_throws_it() {
    let options = Options {
        start: Some("workshop".to_string()),
        skip_menu: true,
        ..Options::default()
    };
    let mut running = Running::<Window>::start(SEED, &options).unwrap();
    running.focus(true);
    running.hold_mouse(true);
    let game = running.game_mut();
    let frames = |game: &mut Window, count: u32| {
        for _ in 0..count {
            advance(game, Duration::from_millis(17), |_, _| {});
        }
    };
    let press = |game: &mut Window, button: MouseButton, pressed: bool| {
        game.button(ButtonInput { button, pressed });
    };
    let holds = |game: &Window| game.stage().sim().holds().map(str::to_string);
    let pose = |game: &Window| {
        let world = game.stage().sim().what_there_is();
        world.query::<Body>()[0].1.place
    };
    frames(game, 20);
    for _ in 0..40 {
        if game.stage().sim().prompt().is_some() {
            break;
        }
        game.mouse(0.0, 60.0);
        frames(game, 1);
    }
    press(game, MouseButton::Left, true);
    frames(game, 60);
    let held = holds(game).expect("he took the crate before him");
    assert!(held.starts_with("loose_thing"), "{held}");
    let near = pose(game);
    game.wheel(MouseScrollDelta::LineDelta(0.0, 4.0));
    frames(game, 60);
    assert_ne!(pose(game).at, near.at);
    let before = pose(game);
    let mover: Mover = *game.stage().sim().player();
    game.key(KeyInput {
        code: KeyCode::KeyQ,
        pressed: true,
        repeat: false,
        synthetic: false,
    });
    game.mouse(300.0, 0.0);
    frames(game, 30);
    assert_eq!(game.stage().sim().player::<Mover>().yaw, mover.yaw);
    assert_ne!(pose(game).turn, before.turn);
    press(game, MouseButton::Left, false);
    frames(game, 2);
    assert_eq!(holds(game), None);
    frames(game, 90);
    press(game, MouseButton::Left, true);
    frames(game, 30);
    if holds(game).is_some() {
        press(game, MouseButton::Right, true);
        frames(game, 2);
        assert_eq!(holds(game), None);
    }
}

#[test]
fn what_he_holds_stays_behind_when_he_leaves_the_level() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("held_at_the_exit");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("levels")).unwrap();
    let level = |into: &str, more: &str| {
        let floors = [100, 300].map(|x| {
            format!(
                r#"{{"id": "mesh-{x}", "kind": "mesh", "at": [{x}, 100, 0], "set": {{"mesh": "meshes/floor.glb"}}}}"#
            )
        });
        format!(
            r#"{{"format": "tickora-level 0", "on": [{{"when": "entered", "run": "entered"}}], "objects": [{},
                {{"id": "exit-a", "kind": "exit", "name": "Way", "at": [380, 100, 100], "set": {{"leads_to": "levels/{into}.level.json"}}}},
                {{"id": "start-a", "kind": "start", "at": [100, 100, 0]}}{more}]}}"#,
            floors.join(",")
        )
    };
    let stone = r#", {"id": "loose_thing-a", "kind": "loose_thing", "at": [180, 100, 0.5], "set": {"model": "meshes/stone.glb", "size": [20, 11, 9], "weight": 3}}"#;
    let goes = "fn entered(me, who) { after(1, \"goes\"); }\nfn goes(me, who) { object(\"Way\").leave(); }";
    for (file, text) in [
        (
            "tickora.json",
            r#"{"format": "tickora-project 0", "name": "Test"}"#.to_string(),
        ),
        ("levels/hall.level.json", level("yard", stone)),
        ("levels/yard.level.json", level("hall", "")),
        ("levels/hall.rhai", goes.to_string()),
        ("levels/yard.rhai", goes.to_string()),
    ] {
        std::fs::write(root.join(file), text).unwrap();
    }
    let place = Place {
        project: Some(&root),
        start: Some("hall"),
    };
    let cellar = Cellar::at(SEED, place).unwrap_or_else(|error| panic!("{error}"));
    let mut bot = Bot {
        runner: Runner::new(cellar, SEED),
        ..Bot::new()
    };
    bot.wait(10);
    bot.looks_at(180.0, 100.0, 5.0);
    bot.says(Command::Use);
    assert_eq!(bot.cellar().holds(), Some("loose_thing-a"));
    bot.wait(70);
    let here = |bot: &Bot| bot.cellar().plan().file().to_string();
    assert_eq!(here(&bot), "levels/yard.level.json");
    assert_eq!(bot.cellar().holds(), None);
    bot.wait(62);
    assert_eq!(here(&bot), "levels/hall.level.json");
    bot.wait(40);
    let stone: &Body = bot.named("loose_thing-a");
    assert!(stone.place.at.z < Fx::from_int(3), "{stone:?}");
}

#[test]
fn the_scenario_of_the_workshop_passes() {
    let run = Process::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["scenario", "scenarios/workshop.json"])
        .output()
        .expect("the scenario runner starts");
    let report = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success(), "{report}");
}
