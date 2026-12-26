use std::path::PathBuf;
use std::time::Instant;

use starter_game::cellar::{Cellar, Wanted};
use starter_game::command::Command;
use starter_game::level::home;
use starter_game::parts::Outcome;
use tickora_app::Place;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::save::Save;
use tickora_core::sim::{Origin, Runner};
use tickora_mcp::Playable;
use tickora_objects::{Drawn, Entry};
use tickora_play::{Charge, Mover};
use tickora_project::{Kinds, Level, Object};
use tickora_render::{AdapterChoice, Display, Renderer, ViewMode};

const SEED: u64 = 1;
const STORE: &str = "levels/store_room.level.json";
const SMALL_ROOM: &str = "levels/small_room.level.json";
const HASH_ON_EVERY_SYSTEM: u64 = 2_846_966_866_229_716_403;
const STAND: Command = Command::Move {
    forward: 0,
    right: 0,
};

struct Bot {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
    hashes: Vec<u64>,
}

fn small_room() -> Cellar {
    Cellar::at(SEED, Place::named("small_room")).unwrap_or_else(|error| panic!("{error}"))
}

impl Bot {
    fn new() -> Bot {
        Bot {
            runner: Runner::new(small_room(), SEED),
            log: InputLog::new(),
            hashes: Vec::new(),
        }
    }

    fn cellar(&self) -> &Cellar {
        self.runner.sim()
    }

    fn here(&self) -> &str {
        self.cellar().plan().file().as_str()
    }

    fn says(&mut self, command: Command) {
        self.log.push(self.runner.tick(), command);
        self.wait(1);
    }

    fn wait(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.runner.step(&self.log);
            self.hashes.push(self.runner.state_hash());
        }
    }

    fn turn_to(&mut self, yaw: i32, pitch: i32) {
        let mover: Mover = *self.cellar().player();
        let yaw = (yaw - mover.yaw + 18_000).rem_euclid(36_000) - 18_000;
        let pitch = pitch - mover.pitch;
        self.says(Command::Look { yaw, pitch });
    }

    fn walk(&mut self, ticks: u32) {
        self.says(Command::Move {
            forward: 1,
            right: 0,
        });
        self.wait(ticks - 1);
        self.says(STAND);
    }

    fn uses(&mut self, prompt: &str) {
        let offered = self.cellar().prompt().map(|it| it.text.to_string());
        assert_eq!(offered.as_deref(), Some(prompt));
        self.says(Command::Use);
    }

    fn at(&self) -> [i64; 2] {
        let at: &Location = self.cellar().player();
        [at.x, at.y].map(Fx::floor_to_int)
    }

    fn takes_the_key(&mut self) {
        self.turn_to(2_660, 0);
        self.walk(122);
        self.turn_to(2_660, -6_500);
        self.uses("take the door key");
    }

    fn goes_to_the_store_room(&mut self) {
        self.turn_to(-13_150, 0);
        self.walk(172);
        self.turn_to(-9_000, 0);
        self.uses("go into the store room");
        assert_eq!(self.here(), SMALL_ROOM);
        assert!(self.cellar().is_leaving());
        self.wait(1);
        assert_eq!(self.here(), STORE);
    }

    fn takes_the_oil(&mut self) {
        self.turn_to(-9_000, 0);
        self.walk(25);
        self.turn_to(-9_000, -5_000);
        self.uses("fill the lamp");
        self.turn_to(9_000, 0);
        self.walk(25);
    }

    fn goes_back(&mut self) {
        self.uses("go back");
        self.wait(1);
        assert_eq!(self.here(), SMALL_ROOM);
    }

    fn save(&self) -> Save {
        let save = self.runner.save(Origin::default(), &self.log).unwrap();
        Save::from_bytes(&save.to_bytes().unwrap()).unwrap()
    }

    fn drawn(&self) -> Vec<Drawn> {
        let cellar = self.cellar();
        let objects = cellar.things().unwrap().objects();
        objects.drawn(cellar.what_there_is()).collect()
    }
}

fn is_mistake(entry: &&Entry) -> bool {
    entry.is_mistake
}

#[test]
fn he_comes_back_and_finds_the_room_as_he_left_it() {
    let mut bot = Bot::new();
    bot.takes_the_key();
    bot.goes_to_the_store_room();
    assert_eq!(bot.at(), [300, 320]);
    let oil = bot.cellar().player::<Charge>().left;
    bot.takes_the_oil();
    assert!(bot.cellar().player::<Charge>().left > oil);
    let waiting = |bot: &Bot| {
        let objects = bot.cellar().things().unwrap().objects();
        objects.waiting().first().map(|call| call.ticks_left)
    };
    assert_eq!(waiting(&bot), None);
    bot.goes_back();
    let objects = bot.cellar().things().unwrap().objects();
    let world = bot.cellar().what_there_is();
    assert_eq!(
        objects.brightness(world, "point_light-w8de"),
        Some(Fx::ZERO)
    );
    let models = bot.drawn();
    assert!(models.iter().all(|it| it.id != "key-x7mp"));
    let prints: Vec<_> = bot.cellar().shelf().crossed().collect();
    let [left, away, back] = prints.as_slice() else {
        panic!("{prints:?}");
    };
    assert_eq!(
        (left.level.as_str(), away.level.as_str()),
        (SMALL_ROOM, STORE)
    );
    assert_eq!((back.level.as_str(), back.is_return), (SMALL_ROOM, true));
    assert_eq!(left.print, back.print);
    bot.wait(1);
    bot.goes_to_the_store_room_again();
    assert!(bot.drawn().iter().all(|it| it.id != "lamp_oil-st5f"));
    let mistakes = bot.cellar().things().unwrap().objects().trace();
    assert_eq!(mistakes.filter(is_mistake).count(), 0);
    assert_eq!(bot.cellar().outcome(), Outcome::Playing);
    let hash = bot.runner.state_hash();
    assert_eq!(hash, HASH_ON_EVERY_SYSTEM, "{hash}");
}

impl Bot {
    fn goes_to_the_store_room_again(&mut self) {
        self.turn_to(-9_000, 0);
        self.uses("go into the store room");
        self.wait(1);
        assert_eq!(self.here(), STORE);
    }
}

#[test]
fn a_game_of_two_levels_saved_at_any_moment_goes_on_the_same() {
    let mut bot = Bot::new();
    let mut saves = vec![(0, bot.save())];
    bot.takes_the_key();
    saves.push((bot.hashes.len(), bot.save()));
    bot.goes_to_the_store_room();
    saves.push((bot.hashes.len(), bot.save()));
    bot.takes_the_oil();
    saves.push((bot.hashes.len(), bot.save()));
    bot.uses("go back");
    assert!(bot.cellar().is_leaving());
    saves.push((bot.hashes.len(), bot.save()));
    bot.wait(1);
    saves.push((bot.hashes.len(), bot.save()));
    bot.wait(120);
    for (after, save) in saves {
        let (mut loaded, _) = Runner::load(small_room(), &save).unwrap();
        for (tick, hash) in bot.hashes.iter().enumerate().skip(after) {
            loaded.step(&bot.log);
            assert_eq!(loaded.state_hash(), *hash, "saved after {after}, at {tick}");
        }
    }
}

#[test]
fn coming_in_asks_for_a_checkpoint_and_starting_again_goes_back_to_the_first_level() {
    let mut bot = Bot::new();
    bot.takes_the_key();
    bot.goes_to_the_store_room();
    assert_eq!(bot.cellar().wanted_saves(), []);
    bot.wait(1);
    assert_eq!(bot.cellar().wanted_saves(), [Wanted::Checkpoint]);
    bot.says(Command::Restart);
    assert_eq!(bot.here(), SMALL_ROOM);
    assert!(bot.cellar().shelf().is_empty());
    assert_eq!(bot.at(), [150, 400]);
}

fn large_levels() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("large_levels");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("levels")).unwrap();
    let mut objects = Vec::new();
    for tile in 0..1_600 {
        let (x, y) = (100 + tile % 40 * 200, 100 + tile / 40 * 200);
        objects.push(format!(
            r#"{{"id": "mesh-{tile}", "kind": "mesh", "at": [{x}, {y}, 0], "set": {{"mesh": "meshes/floor.glb"}}}}"#
        ));
        if tile % 8 == 0 {
            objects.push(format!(
                r#"{{"id": "mesh-c{tile}", "kind": "mesh", "at": [{x}, {y}, 0], "set": {{"mesh": "meshes/crates.glb"}}}}"#
            ));
            objects.push(format!(
                r#"{{"id": "point_light-{tile}", "kind": "point_light", "at": [{x}, {y}, 200]}}"#
            ));
        }
    }
    objects.push(
        r#"{"id": "creature-a", "kind": "creature", "at": [4300, 4300, 0], "set": {"asleep": true}}"#
            .to_string(),
    );
    objects.push(r#"{"id": "start-a", "kind": "start", "at": [500, 300, 0]}"#.to_string());
    for (here, there) in [("one", "two"), ("two", "one")] {
        let exit = format!(
            r#"{{"id": "exit-a", "kind": "exit", "at": [560, 300, 150], "set": {{"leads_to": "levels/{there}.level.json"}}}}"#
        );
        let text = format!(
            r#"{{"format": "tickora-level 0", "objects": [{}, {exit}]}}"#,
            objects.join(",")
        );
        std::fs::write(root.join(format!("levels/{here}.level.json")), text).unwrap();
    }
    let about = r#"{"format": "tickora-project 0", "name": "Large"}"#;
    std::fs::write(root.join("tickora.json"), about).unwrap();
    root
}

#[test]
#[ignore = "a measurement, to be read by a person"]
fn what_a_change_of_level_costs() {
    let large = large_levels();
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut target = renderer.offscreen(1_920, 1_080).unwrap();
    for (name, project, start, turn) in [
        ("starter", None, "small_room", -9_000),
        ("large", Some(large.as_path()), "one", 0),
    ] {
        let place = Place {
            project,
            start: Some(start),
        };
        Cellar::at(SEED, place).unwrap();
        let ms = |since: Instant| since.elapsed().as_secs_f64() * 1_000.0;
        let since = Instant::now();
        let cellar = Cellar::at(SEED, place).unwrap();
        println!("{name}: both levels opened in {:.1} ms", ms(since));
        let mut bot = Bot {
            runner: Runner::new(cellar, SEED),
            log: InputLog::new(),
            hashes: Vec::new(),
        };
        if project.is_none() {
            bot.turn_to(-9_800, 0);
            bot.walk(80);
        }
        bot.turn_to(turn, 0);
        for change in ["there", "back", "there again"] {
            let mut draw = |bot: &Bot| {
                let since = Instant::now();
                let scene = bot.cellar().picture(bot.runner.tick());
                let display = Display::default();
                renderer
                    .draw3(
                        &mut target,
                        &scene,
                        &scene.camera,
                        ViewMode::Lit,
                        &display,
                        &[],
                    )
                    .unwrap();
                ms(since)
            };
            let usual = [draw(&bot), draw(&bot)][1];
            let from = bot.here().to_string();
            bot.says(Command::Use);
            let since = Instant::now();
            bot.wait(1);
            let crossing = ms(since);
            assert_ne!(bot.here(), from);
            let first = draw(&bot);
            println!(
                "{name}, {change}: the tick {crossing:.1} ms, the first picture {first:.1} ms, a usual one {usual:.1} ms"
            );
            if change == "there" && project.is_none() {
                bot.turn_to(9_000, 0);
            } else if project.is_none() {
                bot.turn_to(-9_000, 0);
            }
        }
        let bytes = bot.save().to_bytes().unwrap().len();
        println!("{name}: a save of both levels holds {} KB", bytes / 1_024);
    }
}

#[test]
fn a_change_of_the_first_level_waits_for_the_player_who_is_in_another_one() {
    let mut bot = Bot::new();
    bot.takes_the_key();
    bot.goes_to_the_store_room();
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("changed-from-the-store");
    std::fs::create_dir_all(root.join("levels")).unwrap();
    let text = std::fs::read_to_string(home().join(SMALL_ROOM)).unwrap();
    let kinds = Kinds::engine();
    let mut level = Level::read(&kinds, text.as_bytes()).unwrap();
    let is_lamp = |object: &&Object| object.kind() == "point_light";
    let lamp = level.objects().find(is_lamp).unwrap().id().clone();
    level.object_mut(&lamp).unwrap().name = "Torch".to_string();
    std::fs::write(root.join(SMALL_ROOM), level.write()).unwrap();
    let script = std::fs::read(home().join("levels/small_room.rhai")).unwrap();
    std::fs::write(root.join("levels/small_room.rhai"), script).unwrap();
    let before = bot.runner.state_hash();
    let place = Place {
        project: Some(&root),
        start: Some("small_room"),
    };
    bot.runner.sim_mut().change(place).unwrap();
    assert_eq!(bot.here(), STORE);
    assert_eq!(bot.runner.state_hash(), before);
    assert!(bot.cellar().plan().level().object(&lamp).is_none());
    bot.takes_the_oil();
    bot.goes_back();
    let there = bot.cellar().plan().level().object(&lamp).unwrap();
    assert_eq!(there.name, "Torch");
    assert_eq!(bot.cellar().things().unwrap().mistakes().count(), 0);
    std::fs::remove_dir_all(root).unwrap();
}
