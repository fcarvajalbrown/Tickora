use std::path::{Path, PathBuf};

use starter_game::added;
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::game::Window;
use starter_game::level::home;
use tickora_app::Place;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_editor::egui::{Event, Key, Modifiers, PointerButton, Pos2};
use tickora_editor::game::LinkedGame;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::picture::Screenless;
use tickora_project::{Level, Object};
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::{AdapterChoice, GraphicsDevice, PerspectiveCamera, Rotator};

const SIZE: (u32, u32) = (1920, 1400);
const SEED: u64 = 5;
const LEVEL: &str = "empty_room";
const PROJECT: &str = r#"{"format": "tickora-project 0", "name": "First Steps", "first_level": "levels/empty_room.level.json"}"#;
const ENTERED: &str = "Entered: somebody came in while nobody was inside";
const DO: &str = "+ Do something";
const TICKS_TO_REACH_IT: u64 = 400;
const TICKS_OF_A_DOOR: u64 = 60;

fn copy_all(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_all(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}

fn new_project() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("first-steps");
    let _ = std::fs::remove_dir_all(&root);
    copy_all(&home().join("assets"), &root.join("assets"));
    std::fs::create_dir_all(root.join("levels")).unwrap();
    let file = format!("levels/{LEVEL}.level.json");
    std::fs::copy(home().join(&file), root.join(&file)).unwrap();
    std::fs::write(root.join("tickora.json"), PROJECT).unwrap();
    root
}

struct Hand {
    editor: Screenless,
}

impl Hand {
    fn at(root: &Path) -> Hand {
        let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
        let project = OpenProject::open(root).unwrap();
        let game = LinkedGame::new::<Window>(root).adding(added::to_the_level);
        let editor = Screenless::new(&graphics, LayoutFile::none(), Some(project), SIZE)
            .unwrap()
            .with_game(Some(game));
        let mut hand = Hand { editor };
        hand.wait();
        hand
    }

    fn wait(&mut self) {
        for _ in 0..4 {
            self.editor.frame(Vec::new());
        }
    }

    fn find(&self, words: &str) -> Pos2 {
        let texts = self.editor.texts();
        let found = texts.iter().rev().find(|text| text.text == words);
        let known = || {
            let words: Vec<&str> = texts.iter().map(|text| text.text.as_str()).collect();
            words.join(" | ")
        };
        found
            .unwrap_or_else(|| panic!("{words:?} is not shown: {}", known()))
            .place
            .center()
    }

    fn click_at(&mut self, pos: Pos2) {
        self.editor.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.editor.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.wait();
    }

    fn click(&mut self, words: &[&str]) {
        for words in words {
            let at = self.find(words);
            self.click_at(at);
        }
    }

    fn press(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.editor.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
        self.wait();
    }

    fn look_down_at(&mut self, x: f64, y: f64) {
        let down = Rotator::new(-90.0, 0.0, 0.0);
        let camera = PerspectiveCamera::new([x, y, 180.0], down, DEFAULT_FOV).unwrap();
        self.editor.app_mut().view_mut().stand_at(camera);
        self.wait();
    }

    fn level(&self) -> &Level {
        self.editor.app().project().unwrap().level().unwrap()
    }

    fn id_of(&self, kind: &str) -> String {
        let mut objects = self.level().objects();
        let found = objects.find(|object| object.kind() == kind);
        found.map(|object| object.id().to_string()).unwrap()
    }

    fn do_something(&mut self, id: &str, does: &str) {
        self.click(&[DO, id, does]);
    }
}

fn yaws(cellar: &Cellar, door: &str) -> Vec<Fx> {
    let things = cellar.things().unwrap();
    let drawn = things.objects().drawn(cellar.what_there_is());
    let leaves = drawn.filter(|thing| thing.id == door);
    leaves.map(|leaf| leaf.turn[1]).collect()
}

#[test]
fn a_trigger_made_with_clicks_alone_shuts_a_door_puts_out_a_lamp_and_plays_a_sound() {
    let root = new_project();
    let mut hand = Hand::at(&root);
    hand.look_down_at(600.0, 650.0);
    hand.click(&["Add", "Door", "meshes/door_leaf.glb"]);
    let above = ["General", "Transform", "When Something Happens"];
    hand.click(&above);
    let field = hand.find("Starts Open");
    let value = hand.find("Swing Time").x - field.x;
    assert!(value.abs() < 40.0);
    let box_at = hand.editor.texts();
    let of_the_value = box_at.iter().rev().find(|text| text.text == "0.67 s");
    let left = of_the_value.unwrap().place.left();
    hand.click_at(Pos2::new(left + 4.0, field.y));
    hand.click(&above);
    hand.look_down_at(650.0, 200.0);
    hand.click(&["Add", "Sound", "audio/lamp.wav"]);
    hand.look_down_at(500.0, 400.0);
    hand.click(&["Add", "Trigger"]);
    let [door, sound, trigger] = ["door", "sound", "trigger"].map(|kind| hand.id_of(kind));
    let lamp = "point_light-w8de";
    assert_eq!(
        hand.editor.app().selection().objects(hand.level()).count(),
        1
    );

    hand.click(&["+ Add an event", ENTERED]);
    hand.do_something(&door, "Shut");
    hand.do_something("Light", "Put Out");
    hand.do_something(&sound, "Play");
    hand.press(Key::S, Modifiers::COMMAND);
    assert!(!hand.editor.app().project().unwrap().has_unsaved_changes());
    let made = hand.level().write();
    drop(hand);

    let mut hand = Hand::at(&root);
    assert_eq!(hand.level().write(), made);
    let has_lines = |object: &Object| object.id().as_str() == trigger && object.on().len() == 1;
    assert!(hand.level().objects().any(has_lines));
    hand.editor.app_mut().play_from(SEED).unwrap();
    hand.wait();
    let folder = hand.editor.app().play().unwrap().folder().to_path_buf();
    hand.press(Key::Escape, Modifiers::NONE);

    let begins = Place {
        project: Some(&folder),
        start: Some(LEVEL),
    };
    let mut runner = Runner::new(Cellar::at(SEED, begins).unwrap(), SEED);
    let mut log = InputLog::new();
    log.push(
        0,
        Command::Move {
            forward: 1,
            right: 0,
        },
    );
    let is_lit = |cellar: &Cellar| {
        let objects = cellar.things().unwrap().objects();
        objects.brightness(cellar.what_there_is(), lamp) > Some(Fx::ZERO)
    };
    runner.run(&log, 1);
    let open = yaws(runner.sim(), &door);
    assert_eq!(open.len(), 1);
    assert!(is_lit(runner.sim()));
    let mut heard = false;
    let mut out_at = None;
    for tick in 1..TICKS_TO_REACH_IT {
        runner.run(&log, 1);
        let things = runner.sim().things().unwrap();
        assert_eq!(things.mistakes().count(), 0);
        let mut sounds = things.objects().playing(runner.sim().what_there_is());
        heard |= sounds.any(|playing| playing.id == sound);
        if out_at.is_none() && !is_lit(runner.sim()) {
            out_at = Some(tick);
        }
        if out_at.is_some_and(|out| tick > out + TICKS_OF_A_DOOR) {
            break;
        }
    }
    assert!(out_at.is_some_and(|tick| tick > 10), "{out_at:?}");
    assert!(heard, "the sound never played");
    let shut = yaws(runner.sim(), &door);
    let turned = (shut[0] - open[0]).abs();
    assert!(turned > Fx::from_int(80), "{open:?} {shut:?}");
    std::fs::remove_dir_all(root).unwrap();
}
