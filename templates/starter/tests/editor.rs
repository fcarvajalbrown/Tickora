use std::path::{Path, PathBuf};
use std::process::Command as Program;
use std::time::{Duration, Instant};

use starter_game::command::Command;
use starter_game::game::Window;
use starter_game::level::home;
use tickora_app::session::{self, Summary};
use tickora_app::{Game, KeyCode, KeyInput, Options, Running};
use tickora_core::path::AssetPath;
use tickora_editor::apart::{AS_THE_GAME, OUTPUT};
use tickora_editor::egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use tickora_editor::game::LinkedGame;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::picture::Screenless;
use tickora_editor::play::SESSION;
use tickora_project::{Author, Edit, Kinds, Level};
use tickora_render::{AdapterChoice, GraphicsDevice};

const SIZE: (u32, u32) = (960, 540);
const SEED: u64 = 5;
const PROGRAM: &str = env!("CARGO_BIN_EXE_starter-game-editor");
const TICKS: u64 = 120;
const PATIENCE: Duration = Duration::from_secs(60);
const FRAME: Duration = Duration::from_millis(25);

fn key(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn editor(level: &str) -> Screenless {
    let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut project = OpenProject::open(&home()).unwrap();
    let file = format!("levels/{level}.level.json");
    project.show_level(&AssetPath::new(&file).unwrap()).unwrap();
    let game = LinkedGame::new::<Window>(&home()).with_program(Path::new(PROGRAM));
    let mut editor = Screenless::new(&graphics, LayoutFile::none(), Some(project), SIZE)
        .unwrap()
        .with_game(Some(game))
        .with_play_apart(TICKS);
    editor.set_frame_seconds(FRAME.as_secs_f64());
    editor
}

fn change_the_name(editor: &mut Screenless) {
    let project = editor.app_mut().project_mut().unwrap();
    let edit = Edit::NameLevel("Changed and not saved".to_string());
    let command = tickora_project::Command::new(&project.file().clone(), edit);
    project
        .run(Author::Person, "Name the level", vec![command])
        .unwrap();
}

fn levels() -> Vec<Vec<u8>> {
    let read = |name| std::fs::read(home().join("levels").join(name)).unwrap();
    ["cellar.level.json", "empty_room.level.json"]
        .map(read)
        .to_vec()
}

fn walk(editor: &mut Screenless) -> (PathBuf, Summary) {
    editor.frame(Vec::new());
    editor.app_mut().play_from(SEED).unwrap();
    editor.frame(Vec::new());
    editor.frame(Vec::new());
    let play = editor.app().play().unwrap();
    let (at, folder) = (play.place().unwrap().center(), play.folder().to_path_buf());
    editor.frame(vec![Event::PointerMoved(at)]);
    editor.frame(vec![button(at, true)]);
    editor.frame(vec![button(at, false)]);
    editor.frame(vec![key(Key::W, true, Modifiers::NONE)]);
    editor.frame(vec![Event::MouseMoved(vec2(40.0, -9.0))]);
    editor.frame(vec![key(Key::F, true, Modifiers::NONE)]);
    for _ in 0..4 {
        editor.frame(Vec::new());
    }
    editor.frame(vec![key(Key::Escape, true, Modifiers::SHIFT)]);
    assert!(editor.app().play().is_none());
    let (log, summary) = session::load::<Command>(&folder.join(SESSION)).unwrap();
    assert!(
        log.events()
            .iter()
            .any(|event| event.input == Command::Lamp)
    );
    (folder, summary)
}

fn begin(project: PathBuf, level: &str) -> Running<Window> {
    let options = Options {
        seed: Some(SEED),
        start: Some(level.to_string()),
        project: Some(project),
        ..Options::default()
    };
    Running::start(SEED, &options).unwrap()
}

fn wait_alone(project: PathBuf, level: &str) -> Summary {
    let mut game = begin(project, level);
    for _ in 0..TICKS {
        game.game_mut().tick();
    }
    game.game().stage().summary()
}

fn play_apart(editor: &mut Screenless) -> (PathBuf, Summary) {
    editor.app_mut().play_apart_from(SEED).unwrap();
    let folder = editor.app().apart().unwrap().folder().to_path_buf();
    let last = Instant::now() + PATIENCE;
    while editor.app().apart().is_some() {
        assert!(Instant::now() < last, "the game does not end");
        std::thread::sleep(Duration::from_millis(10));
        editor.frame(Vec::new());
    }
    let output = std::fs::read_to_string(folder.join(OUTPUT)).unwrap();
    let (_, summary) = session::load::<Command>(&folder.join(SESSION)).expect(&output);
    assert!(output.contains(&summary.to_text()), "{output}");
    (folder, summary)
}

fn walk_alone(project: PathBuf, level: &str) -> Summary {
    let mut game = begin(project, level);
    let press = |game: &mut Running<Window>, code| {
        game.key(KeyInput {
            code,
            pressed: true,
            repeat: false,
            synthetic: false,
        });
    };
    let wait = |game: &mut Running<Window>, frames: u32| {
        for _ in 0..frames {
            game.frame(FRAME);
        }
    };
    game.focus(true);
    game.frame(Duration::ZERO);
    wait(&mut game, 3);
    game.click();
    game.hold_mouse(true);
    wait(&mut game, 1);
    press(&mut game, KeyCode::KeyW);
    wait(&mut game, 1);
    game.mouse(40.0, -9.0);
    wait(&mut game, 1);
    press(&mut game, KeyCode::KeyF);
    wait(&mut game, 6);
    game.game().stage().summary()
}

#[test]
fn both_levels_play_in_the_editor_as_they_do_alone_saved_or_not() {
    for level in ["cellar", "empty_room"] {
        let mut editor = editor(level);
        change_the_name(&mut editor);
        let before = levels();
        let (folder, played) = walk(&mut editor);
        assert_eq!(played, walk_alone(folder.clone(), level), "{level}");
        assert_eq!(levels(), before);
        let file = folder.join(format!("levels/{level}.level.json"));
        let kept = Level::read(&Kinds::engine(), &std::fs::read(file).unwrap()).unwrap();
        assert_eq!(kept.name, "Changed and not saved");
        std::fs::remove_dir_all(folder).unwrap();
    }
}

#[test]
fn both_levels_play_in_a_process_of_their_own_with_the_same_hash() {
    for level in ["cellar", "empty_room"] {
        let mut editor = editor(level);
        let saved = wait_alone(home(), level);
        change_the_name(&mut editor);
        let before = levels();
        let (folder, played) = play_apart(&mut editor);
        assert_eq!(played, wait_alone(folder.clone(), level), "{level}");
        assert_eq!(played.ticks, TICKS);
        assert_ne!(played.level, saved.level);
        assert_eq!(levels(), before);
        std::fs::remove_dir_all(folder).unwrap();

        let (folder, _) = walk(&mut editor);
        let replayed = Program::new(PROGRAM)
            .args([AS_THE_GAME, "--project"])
            .arg(&folder)
            .arg("--replay")
            .arg(folder.join(SESSION))
            .output()
            .unwrap();
        let text = String::from_utf8(replayed.stdout).unwrap();
        assert!(replayed.status.success(), "{text}");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
