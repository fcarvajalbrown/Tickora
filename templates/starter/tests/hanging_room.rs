use starter_game::cellar::Cellar;
use starter_game::command::Command;
use tickora_app::Place;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::save::Save;
use tickora_core::sim::{Origin, Runner};
use tickora_mcp::Playable;
use tickora_objects::Drawn;
use tickora_render::MeshInstance;

const SEED: u64 = 1;
const TICKS: u32 = 300;
const HASH_ON_EVERY_SYSTEM: u64 = 4_488_471_914_370_215_369;
const BUNDLE: &str = "animated_mesh-hr1a";
const LAMP: &str = "point_light-hr3c";

fn hanging_room() -> Cellar {
    Cellar::at(SEED, Place::named("hanging_room")).unwrap_or_else(|error| panic!("{error}"))
}

struct Bot {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
}

impl Bot {
    fn new() -> Bot {
        let mut log = InputLog::new();
        for (tick, forward) in [(30, 1), (68, 0)] {
            log.push(tick, Command::Move { forward, right: 0 });
        }
        Bot {
            runner: Runner::new(hanging_room(), SEED),
            log,
        }
    }

    fn step(&mut self) {
        self.runner.step(&self.log);
    }

    fn bundle(&self) -> Drawn {
        let cellar = self.runner.sim();
        let objects = cellar.things().unwrap().objects();
        let mut drawn = objects.drawn(cellar.what_there_is());
        drawn.find(|it| it.id == BUNDLE).unwrap()
    }

    fn plays(&self) -> String {
        self.bundle().poses.pop().unwrap().animation
    }

    fn lamp(&self) -> Option<Fx> {
        let cellar = self.runner.sim();
        let objects = cellar.things().unwrap().objects();
        objects.brightness(cellar.what_there_is(), LAMP)
    }

    fn bundles_in_the_picture(&self) -> Vec<MeshInstance> {
        let scene = self.runner.sim().picture(self.runner.tick());
        let instances = scene.instances.into_iter();
        instances.filter(|it| it.mesh.name == "bundle").collect()
    }
}

#[test]
fn the_bundle_shrinks_from_who_comes_near_and_calms_down_with_the_same_hash_everywhere() {
    let mut bot = Bot::new();
    let mut played = vec![bot.plays()];
    let mut darkest = Fx::ONE;
    let mut most_at_once = 0;
    for _ in 0..TICKS {
        bot.step();
        if played.last() != Some(&bot.plays()) {
            played.push(bot.plays());
        }
        darkest = darkest.min(bot.lamp().unwrap());
        most_at_once = most_at_once.max(bot.bundle().poses.len());
    }
    assert_eq!(played, ["hang", "shrink", "hang"]);
    assert_eq!(darkest, Fx::ZERO);
    assert_eq!(bot.lamp(), Some(Fx::ONE));
    assert_eq!(most_at_once, 2);
    assert_eq!(bot.bundle().poses.len(), 1);
    assert_eq!(bot.runner.sim().things().unwrap().mistakes().count(), 0);
    let hash = bot.runner.state_hash();
    assert_eq!(hash, HASH_ON_EVERY_SYSTEM, "{hash}");
}

#[test]
fn both_bundles_move_in_the_picture_and_not_in_step() {
    let mut bot = Bot::new();
    let before = bot.bundles_in_the_picture();
    let [one, other] = before.as_slice() else {
        panic!("{} bundles", before.len());
    };
    assert_ne!(one.mesh, other.mesh);
    assert!((one.scale - 0.4).abs() < 1e-6 && (other.scale - 0.3).abs() < 1e-6);
    for _ in 0..30 {
        bot.step();
    }
    let after = bot.bundles_in_the_picture();
    for (before, after) in before.iter().zip(&after) {
        assert_ne!(before.mesh, after.mesh);
        assert_eq!(before.location, after.location);
    }
}

#[test]
fn a_game_saved_while_it_moves_goes_on_the_same() {
    let mut bot = Bot::new();
    let mut saves = Vec::new();
    let mut hashes = Vec::new();
    for tick in 0..TICKS {
        if tick % 25 == 0 {
            let save = bot.runner.save(Origin::default(), &bot.log).unwrap();
            saves.push((tick as usize, save.to_bytes().unwrap()));
        }
        bot.step();
        hashes.push(bot.runner.state_hash());
    }
    for (after, save) in saves {
        let save = Save::from_bytes(&save).unwrap();
        let (mut loaded, _) = Runner::load(hanging_room(), &save).unwrap();
        for (tick, hash) in hashes.iter().enumerate().skip(after) {
            loaded.step(&bot.log);
            assert_eq!(loaded.state_hash(), *hash, "saved after {after}, at {tick}");
        }
    }
}
