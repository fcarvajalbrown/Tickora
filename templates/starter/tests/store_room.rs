use starter_game::cellar::{Cellar, Wanted};
use starter_game::command::Command;
use starter_game::parts::Outcome;
use tickora_app::Place;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::save::Save;
use tickora_core::sim::{Origin, Runner};
use tickora_objects::{Drawn, Entry};
use tickora_play::{Charge, Mover};

const SEED: u64 = 1;
const STORE: &str = "levels/store_room.level.json";
const SMALL_ROOM: &str = "levels/small_room.level.json";
const HASH_ON_EVERY_SYSTEM: u64 = 8_223_870_158_703_043_464;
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
