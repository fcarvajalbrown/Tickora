use std::sync::Arc;

use starter_game::assets::ASSETS;
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::look;
use starter_game::parts::Outcome;
use tickora_app::Place;
use tickora_audio::SoundEmitter;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_mcp::Playable;
use tickora_render::PixelRect;

const SEED: u64 = 1;
const SIZE: (u32, u32) = (640, 360);

struct Play {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
}

impl Play {
    fn new() -> Play {
        let cellar = Cellar::at(SEED, Place::named("small_room"));
        let cellar = cellar.unwrap_or_else(|error| panic!("{error}"));
        Play {
            runner: Runner::new(cellar, SEED),
            log: InputLog::new(),
        }
    }

    fn cellar(&self) -> &Cellar {
        self.runner.sim()
    }

    fn says(&mut self, commands: &[Command]) {
        for command in commands {
            self.log.push(self.runner.tick(), *command);
        }
        self.wait(1);
    }

    fn wait(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.runner.step(&self.log);
        }
    }

    fn walk(&mut self, yaw: i32, ticks: u32) {
        let ahead = |forward| Command::Move { forward, right: 0 };
        self.says(&[Command::Look { yaw, pitch: 0 }, ahead(1)]);
        self.wait(ticks - 1);
        self.says(&[ahead(0)]);
    }

    fn takes_the_key(&mut self) {
        self.walk(2_660, 122);
        let pitch = -6_500;
        self.says(&[Command::Look { yaw: 0, pitch }]);
        self.says(&[Command::Use]);
        let pitch = 6_500;
        self.says(&[Command::Look { yaw: 0, pitch }]);
    }

    fn words(&self) -> Vec<PixelRect> {
        let tick = self.runner.tick();
        self.cellar().overlay(tick, &self.log, SIZE)
    }

    fn yaws_of(&self, mesh: &str) -> Vec<f64> {
        let mesh = &ASSETS.meshes[mesh];
        let scene = look::scene(self.cellar(), self.runner.tick(), look::eye(self.cellar()));
        let instances = scene.instances.iter();
        let same = instances.filter(|instance| Arc::ptr_eq(&instance.mesh, mesh));
        same.map(|instance| instance.rotation.yaw).collect()
    }
}

#[test]
fn a_locked_door_a_key_and_a_sleeper_are_drawn_and_the_message_fades() {
    let mut play = Play::new();
    play.wait(1);
    let shut = play.yaws_of("door_leaf");
    assert_eq!(shut.len(), 4);
    assert_eq!(play.yaws_of("creature_head").len(), 1);
    let flasks = play.yaws_of("flask").len();
    play.takes_the_key();
    assert_eq!(play.yaws_of("flask").len() + 1, flasks);
    assert!(play.cellar().message().is_some());
    let with_the_message = play.words();
    play.wait(250);
    assert_eq!(play.cellar().message(), None);
    assert_ne!(play.words(), with_the_message);

    let mut play = Play::new();
    play.takes_the_key();
    play.walk(-8_960, 88);
    play.says(&[Command::Look {
        yaw: 6_300,
        pitch: 0,
    }]);
    play.says(&[Command::Use]);
    play.wait(60);
    assert_ne!(play.yaws_of("door_leaf"), shut);
}

#[test]
fn a_bulb_that_is_put_out_stops_glowing_and_lighting() {
    let mut play = Play::new();
    play.wait(1);
    let shown = |play: &Play| {
        let scene = look::scene(play.cellar(), 0, look::eye(play.cellar()));
        let shines = |material: &String| scene.materials[material].glow != [0.0; 3];
        let parts = scene.instances.iter().flat_map(|it| &it.mesh.primitives);
        let own = parts.map(|part| &part.material);
        let glowing = own.filter(|own| scene.materials.contains_key(*own) && shines(own));
        (scene.lights.len(), scene.spots.len(), glowing.count())
    };
    let (points, spots, glowing) = shown(&play);
    assert_eq!(glowing, 1);
    play.takes_the_key();
    play.wait(60);
    assert_eq!(shown(&play), (points - 1, spots - 1, 0));
}

#[test]
fn an_open_note_covers_the_picture_and_both_endings_have_their_words() {
    let mut play = Play::new();
    play.walk(14_800, 20);
    let before = play.words();
    play.says(&[Command::Use]);
    assert!(play.cellar().page().is_some());
    assert_ne!(play.words(), before);

    let mut play = Play::new();
    play.takes_the_key();
    play.wait(1_000);
    assert_eq!(play.cellar().outcome(), Outcome::Caught);
    assert_eq!(play.cellar().ending_text(), Some("It found you."));
    assert!(!play.words().is_empty());
}

#[test]
fn the_sleeper_is_heard_breathing_from_where_it_lies() {
    let mut play = Play::new();
    play.wait(1);
    let world = play.cellar().what_there_is();
    let sounding = world.query2::<SoundEmitter, tickora_core::noise::Location>();
    let creature = play.cellar().things().unwrap().objects();
    let creature = creature.creatures(world).next().unwrap();
    assert!(sounding.iter().any(|(_, _, at)| **at == creature.at));
}
