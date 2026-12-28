use std::path::{Path, PathBuf};
use std::time::Instant;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::look;
use tickora_app::Place;
use tickora_app::meters::MeterVoice;
use tickora_audio::SoundEmitter;
use tickora_core::input::InputLog;
use tickora_core::sim::{Origin, Runner};
use tickora_mcp::Playable;
use tickora_objects::MeterStates;
use tickora_project::project_meters;
use tickora_render::{
    AdapterChoice, ColourBlind, Display, Effect, PixelRect, Post, Renderer, ViewMode,
};

const SEED: u64 = 1;
const SAMPLE: &str = "samples/fear";
const PICTURES: &str = "STARTER_SCREENS";
const SIZE: (u32, u32) = (960, 540);
const A_WHILE: u64 = 900;
const SMOOTH: f32 = 0.02;
const UNTOUCHED: [f32; 3] = [0.0, 0.0, 1.0];

struct Play {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
}

fn effects(post: &Post) -> [f32; 3] {
    [post.vignette, post.grain, post.saturation]
}

fn sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(SAMPLE)
}

fn open(root: &Path) -> Cellar {
    let place = Place {
        project: Some(root),
        start: None,
    };
    Cellar::at(SEED, place).unwrap_or_else(|error| panic!("{error}"))
}

impl Play {
    fn new(root: &Path) -> Play {
        Play {
            runner: Runner::new(open(root), SEED),
            log: InputLog::new(),
        }
    }

    fn cellar(&self) -> &Cellar {
        self.runner.sim()
    }

    fn step(&mut self) {
        self.runner.step(&self.log);
    }

    fn switches_the_lamp(&mut self) {
        self.log.push(self.runner.tick(), Command::Lamp);
    }

    fn fear(&self) -> f64 {
        let meters = self.cellar().player::<MeterStates>();
        meters.get("fear").unwrap().value().to_f64()
    }

    fn post(&self) -> Post {
        self.cellar().picture(self.runner.tick()).post
    }

    fn loudness(&self) -> Option<f64> {
        let world = self.cellar().what_there_is();
        let voices = world.query2::<SoundEmitter, MeterVoice>();
        assert!(voices.len() <= 1);
        voices.first().map(|(_, voice, _)| voice.gain.to_f64())
    }

    fn overlay(&self) -> Vec<PixelRect> {
        self.cellar().overlay(self.runner.tick(), &self.log, SIZE)
    }

    fn picture(&self, name: &str) {
        let Some(folder) = std::env::var_os(PICTURES).map(PathBuf::from) else {
            return;
        };
        std::fs::create_dir_all(&folder).unwrap();
        let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
        let scene = self.cellar().picture(self.runner.tick());
        let (image, _) = renderer
            .render3(
                &scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                SIZE.0,
                SIZE.1,
            )
            .unwrap();
        std::fs::write(folder.join(name), image.to_png().unwrap()).unwrap();
    }
}

#[test]
fn fear_grows_in_the_dark_changes_the_picture_smoothly_is_heard_and_goes_away_in_the_light() {
    let mut play = Play::new(&sample());
    for _ in 0..60 {
        play.step();
    }
    assert_eq!((play.fear(), effects(&play.post())), (0.0, UNTOUCHED));
    assert_eq!(play.loudness(), None);
    play.picture("meter_calm.png");

    play.switches_the_lamp();
    let mut before = play.post();
    for _ in 0..A_WHILE {
        play.step();
        let now = play.post();
        assert!(now.vignette >= before.vignette && now.vignette - before.vignette < SMOOTH);
        assert!(now.grain >= before.grain && now.grain - before.grain < SMOOTH);
        assert!(now.saturation <= before.saturation);
        assert!(before.saturation - now.saturation < SMOOTH);
        before = now;
    }
    assert_eq!(play.fear(), 100.0);
    assert!((before.vignette - 0.9).abs() < 0.01, "{before:?}");
    assert!((before.grain - 0.35).abs() < 0.01, "{before:?}");
    assert!((before.saturation - 0.3).abs() < 0.01, "{before:?}");
    let loud = play.loudness().unwrap();
    assert!((loud - 0.8).abs() < 0.01, "{loud}");
    play.switches_the_lamp();
    play.step();
    play.picture("meter_afraid.png");

    for _ in 0..A_WHILE {
        play.step();
    }
    assert_eq!((play.fear(), effects(&play.post())), (0.0, UNTOUCHED));
    assert_eq!(play.loudness(), None);
}

#[test]
fn a_save_in_the_middle_of_the_fear_goes_on_as_the_game_did() {
    let mut play = Play::new(&sample());
    play.switches_the_lamp();
    for _ in 0..400 {
        play.step();
    }
    assert!(play.loudness().is_some());
    let save = play.runner.save(Origin::default(), &play.log).unwrap();
    let (mut loaded, _) = Runner::load(open(&sample()), &save).unwrap();
    play.switches_the_lamp();
    for tick in 0..A_WHILE {
        play.step();
        loaded.step(&play.log);
        assert_eq!(play.runner.state_hash(), loaded.state_hash(), "{tick}");
    }
}

#[test]
fn a_meter_is_on_the_screen_only_when_its_file_says_so() {
    let bars = |word: Option<&str>| {
        let name = word.unwrap_or("unsaid");
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("meter_{name}"));
        let _ = std::fs::remove_dir_all(&root);
        for file in [
            "tickora.json",
            "levels/dark_room.level.json",
            "levels/dark_room.tkc",
            "meters/fear.meter.json",
        ] {
            let to = root.join(file);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(sample().join(file), to).unwrap();
        }
        if let Some(word) = word {
            let file = root.join("meters/fear.meter.json");
            let text = std::fs::read_to_string(&file).unwrap();
            let said = format!("\"on_screen\": \"{word}\",\n  \"moves\"");
            std::fs::write(&file, text.replace("\"moves\"", &said)).unwrap();
        }
        let mut play = Play::new(&root);
        for _ in 0..400 {
            play.step();
        }
        let still = play.overlay().len();
        play.switches_the_lamp();
        for _ in 0..60 {
            play.step();
        }
        [still, play.overlay().len()]
    };
    let without = bars(None);
    assert_eq!(bars(Some("never")), without);
    let [still, moving] = without;
    assert_eq!(bars(Some("when_it_moves")), [still, moving + 2]);
    assert_eq!(bars(Some("always")), [still + 1, moving + 2]);
}

#[test]
fn the_sample_is_read_without_a_warning_and_no_level_of_the_starter_has_a_meter() {
    let (meters, told) = project_meters(&sample());
    assert_eq!((meters.iter().count(), told.len()), (1, 0));
    let starter = Cellar::at(SEED, Place::named("empty_room")).unwrap();
    assert!(starter.shown_meters().is_none());
    let scene = look::scene(&starter, 0, look::eye(&starter));
    let of_the_level = starter.plan().empty_scene(scene.camera).post;
    assert_eq!(effects(&scene.post), effects(&of_the_level));
}

#[test]
fn a_colour_blind_player_sees_the_afraid_picture_helped_and_its_cost_is_written_down() {
    const FULL_HD: (u32, u32) = (1920, 1080);
    const FRAMES: usize = 9;
    let Some(folder) = std::env::var_os(PICTURES).map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&folder).unwrap();
    let mut play = Play::new(&sample());
    play.switches_the_lamp();
    for _ in 0..500 {
        play.step();
    }
    play.switches_the_lamp();
    play.step();
    let afraid = play.cellar().picture(play.runner.tick());
    let mut calm = afraid.clone();
    calm.post = Post::default();
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut target = renderer.offscreen(FULL_HD.0, FULL_HD.1).unwrap();
    renderer.time_effects(&mut target).unwrap();
    let card = &renderer.info().name;
    let mut told = format!("{card} at 1920x1080, median ms of a frame\n");
    for (name, scene) in [("calm", &calm), ("afraid", &afraid)] {
        for colour_blind in ColourBlind::ALL {
            let display = Display {
                colour_blind,
                ..Display::default()
            };
            let mut whole = Vec::new();
            let mut graded = Vec::new();
            for _ in 0..FRAMES {
                let began = Instant::now();
                renderer
                    .draw3(
                        &mut target,
                        scene,
                        &scene.camera,
                        ViewMode::Lit,
                        &display,
                        &[],
                    )
                    .unwrap();
                whole.push(began.elapsed().as_secs_f64() * 1000.0);
                let effects = target.cost().effects;
                graded.extend(effects.map(|cost| cost.milliseconds(Effect::Grade)));
            }
            let median = |mut times: Vec<f64>| {
                times.sort_by(f64::total_cmp);
                times.get(times.len() / 2).copied()
            };
            let (whole, graded) = (median(whole), median(graded));
            told += &format!("{name}, {colour_blind:?}: frame {whole:?}, end steps {graded:?}\n");
            let image = renderer.read_offscreen(&target).unwrap();
            let file = folder.join(format!("{name}_{colour_blind:?}.png").to_lowercase());
            std::fs::write(file, image.to_png().unwrap()).unwrap();
        }
    }
    std::fs::write(folder.join("what_it_costs.txt"), told).unwrap();
}
