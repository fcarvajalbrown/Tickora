use std::path::{Path, PathBuf};
use std::process::Command as Program;
use std::time::{Duration, Instant};

use starter_game::added;
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::game::Window;
use starter_game::level::home;
use starter_game::look::{flat, place};
use tickora_app::session::{self, Summary};
use tickora_app::{Game, KeyCode, KeyInput, Options, Place, Running};
use tickora_core::input::InputLog;
use tickora_core::path::AssetPath;
use tickora_core::sim::Runner;
use tickora_editor::apart::{AS_THE_GAME, OUTPUT};
use tickora_editor::egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, vec2};
use tickora_editor::fields::Target;
use tickora_editor::game::LinkedGame;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::picture::Screenless;
use tickora_editor::play::SESSION;
use tickora_editor::shades::Shade;
use tickora_project::{Author, Edit, Kinds, Level, ObjectId};
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::{AdapterChoice, GraphicsDevice, PerspectiveCamera, Rotator};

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
    editor_of(&home(), level)
}

fn copy_all(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let (path, copy) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy_all(&path, &copy);
        } else {
            std::fs::copy(&path, &copy).unwrap();
        }
    }
}

fn with_the_old_cellar() -> PathBuf {
    let project = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("letters");
    let _ = std::fs::remove_dir_all(&project);
    copy_all(&home().join("assets"), &project.join("assets"));
    copy_all(&home().join("levels"), &project.join("levels"));
    copy_all(&home().join("tests/letters"), &project);
    project
}

fn editor_of(folder: &Path, level: &str) -> Screenless {
    let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut project = OpenProject::open(folder).unwrap();
    let file = format!("levels/{level}.level.json");
    project.show_level(&AssetPath::new(&file).unwrap()).unwrap();
    let game = LinkedGame::new::<Window>(folder)
        .with_program(Path::new(PROGRAM))
        .adding(added::to_the_level);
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
    editor.frame(vec![key(Key::Escape, true, Modifiers::NONE)]);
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

fn text(editor: &Screenless, wanted: &str) -> Option<Rect> {
    let texts = editor.texts().into_iter();
    let found = texts.rev().find(|text| text.text.contains(wanted));
    found.map(|text| text.place)
}

fn lit_part(editor: &Screenless) -> f64 {
    let place = editor.app().view().place().unwrap();
    let image = editor.picture().unwrap();
    let inside = |from: f32, to: f32| from as u32 + 8..to as u32 - 8;
    let (mut lit, mut all) = (0, 0);
    for y in inside(place.min.y, place.max.y) {
        for x in inside(place.min.x, place.max.x) {
            let [red, green, blue, _] = image.pixel(x, y);
            lit += u32::from(red.max(green).max(blue) > 60);
            all += 1;
        }
    }
    f64::from(lit) / f64::from(all)
}

#[test]
fn the_old_cellar_opens_with_its_rooms_and_can_be_seen() {
    let mut editor = editor_of(&with_the_old_cellar(), "cellar");
    for _ in 0..4 {
        editor.frame(Vec::new());
    }
    assert_eq!(editor.app().view().warnings(), []);
    assert_eq!(editor.app().tools().shade, Shade::Lit);
    assert!(text(&editor, "This level is dark").is_some());
    let with_lights = lit_part(&editor);
    editor.app_mut().tools_mut().shade = Shade::Unlit;
    editor.frame(Vec::new());
    let part = lit_part(&editor);
    let sight = editor.app().view().sight().unwrap();
    let floor = sight.point([1300.0, 1300.0, 0.0]).unwrap();
    editor.frame(vec![Event::PointerMoved(floor)]);
    editor.frame(vec![button(floor, true)]);
    editor.frame(vec![button(floor, false)]);
    let selected = editor.app().selected().cloned();
    let Some(Target::Object(id)) = selected else {
        panic!("{selected:?}");
    };
    assert_eq!(id.as_str(), "tiles-abqy");
    editor.app_mut().select(None);
    assert!(
        part > 0.03 && part > 3.0 * with_lights,
        "{part} {with_lights}"
    );
    let show = |editor: &mut Screenless, level: &str| {
        let file = AssetPath::new(&format!("levels/{level}.level.json")).unwrap();
        editor.app_mut().show_level(&file);
        editor.frame(Vec::new());
        editor.app().tools().shade
    };
    assert_eq!(show(&mut editor, "empty_room"), Shade::Lit);
    assert!(lit_part(&editor) > 0.1);
    editor.app_mut().tools_mut().shade = Shade::Wireframe;
    assert_eq!(show(&mut editor, "cellar"), Shade::Unlit);
    assert_eq!(show(&mut editor, "empty_room"), Shade::Wireframe);
}

#[test]
fn a_level_the_game_cannot_play_says_so_before_it_is_played() {
    let mut editor = editor("empty_room");
    editor.frame(Vec::new());
    assert_eq!(editor.app().view().warnings(), []);
    let project = editor.app_mut().project_mut().unwrap();
    let start = {
        let mut objects = project.level().unwrap().objects();
        let start = objects.find(|object| object.kind() == "start");
        start.unwrap().id().clone()
    };
    let edit = Edit::Delete(start);
    let command = tickora_project::Command::new(&project.file().clone(), edit);
    project
        .run(Author::Person, "Delete the start", vec![command])
        .unwrap();
    editor.frame(Vec::new());
    let warnings = editor.app().view().warnings();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].reason.contains("the level has no start"));
}

fn drop_a_floor(editor: &mut Screenless, at: [f64; 3]) {
    let sight = editor.app().view().sight().unwrap();
    let to = sight.point(at).unwrap();
    let from = text(editor, "floor").unwrap().center();
    editor.frame(vec![Event::PointerMoved(from)]);
    editor.frame(vec![button(from, true)]);
    editor.frame(vec![Event::PointerMoved(from + (to - from) * 0.5)]);
    for _ in 0..3 {
        editor.frame(vec![Event::PointerMoved(to)]);
    }
    editor.frame(vec![button(to, false)]);
    editor.frame(Vec::new());
    editor.frame(Vec::new());
}

fn farthest_east_on_a_floor(editor: &mut Screenless) -> f64 {
    editor.app_mut().play_from(SEED).unwrap();
    let folder = editor.app().play().unwrap().folder().to_path_buf();
    let begins = Place {
        project: Some(&folder),
        start: Some("empty_room"),
    };
    let mut runner = Runner::new(Cellar::at(1, begins).unwrap(), 1);
    let mut log = InputLog::new();
    let forward = Command::Move {
        forward: 1,
        right: 0,
    };
    log.push(0, forward);
    let mut farthest: f64 = 0.0;
    for _ in 0..600 {
        runner.run(&log, 1);
        let [x, _, height] = place(runner.sim().player());
        if height > -5.0 {
            farthest = farthest.max(x);
        }
    }
    editor.frame(vec![key(Key::Escape, true, Modifiers::NONE)]);
    std::fs::remove_dir_all(folder).unwrap();
    farthest
}

#[test]
fn a_floor_dragged_beside_the_room_is_walked_on_once_the_wall_is_gone() {
    let mut editor = editor("empty_room");
    editor.resize((2560, 1440));
    let above = Rotator::new(-90.0, 0.0, 0.0);
    let camera = PerspectiveCamera::new([900.0, 500.0, 1200.0], above, DEFAULT_FOV).unwrap();
    editor.app_mut().view_mut().stand_at(camera);
    editor.app_mut().browser_mut().go_to("assets/meshes");
    for _ in 0..4 {
        editor.frame(Vec::new());
    }
    let before = Cellar::at(1, Place::named("empty_room")).unwrap();
    let [_, y] = flat(before.player());
    assert_eq!(y % 200.0, 0.0);
    let beside = [y - 100.0, y + 100.0];
    for middle in beside {
        drop_a_floor(&mut editor, [902.0, middle + 3.0, 0.0]);
    }
    let project = editor.app().project().unwrap();
    assert_eq!(project.project().done().count(), 2);
    let level = project.level().unwrap();
    let new = level.objects().filter(|object| object.name == "floor");
    let mut new: Vec<[f64; 3]> = new
        .map(|floor| floor.at.map(|part| part.to_f64()))
        .collect();
    new.sort_by(|one, other| one[1].total_cmp(&other[1]));
    assert_eq!(new, beside.map(|middle| [900.0, middle, 0.0]));
    assert_eq!(editor.app().view().warnings(), []);

    let at_the_wall = farthest_east_on_a_floor(&mut editor);
    assert!((760.0..800.0).contains(&at_the_wall), "{at_the_wall}");

    let project = editor.app_mut().project_mut().unwrap();
    let file = project.file().clone();
    let walls = ["mesh-smc7", "mesh-pnku"].map(|id| {
        let edit = Edit::Delete(ObjectId::new(id).unwrap());
        tickora_project::Command::new(&file, edit)
    });
    project
        .run(Author::Person, "Delete two walls", walls.to_vec())
        .unwrap();
    editor.frame(Vec::new());
    let past_the_wall = farthest_east_on_a_floor(&mut editor);
    assert!(
        (1_000.0..1_100.0).contains(&past_the_wall),
        "{past_the_wall}"
    );

    drop_a_floor(&mut editor, [1130.0, y, 0.0]);
    assert_eq!(editor.app().view().warnings(), []);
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
