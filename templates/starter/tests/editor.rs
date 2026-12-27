use std::path::{Path, PathBuf};
use std::process::Command as Program;
use std::time::{Duration, Instant};

use starter_game::added;
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::game::Window;
use starter_game::level::home;
use starter_game::look::{flat, place};
use starter_game::tuning::WALKER;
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
    let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut project = OpenProject::open(&home()).unwrap();
    let file = format!("levels/{level}.level.json");
    project.show_level(&AssetPath::new(&file).unwrap()).unwrap();
    let game = LinkedGame::new::<Window>(&home())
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
fn the_cellar_opens_with_its_rooms_and_can_be_seen() {
    let mut editor = editor("cellar");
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

fn click_with(editor: &mut Screenless, at: Pos2, which: PointerButton) {
    let press = |pressed| Event::PointerButton {
        pos: at,
        button: which,
        pressed,
        modifiers: Modifiers::NONE,
    };
    editor.frame(vec![Event::PointerMoved(at)]);
    editor.frame(vec![press(true)]);
    editor.frame(vec![press(false)]);
    for _ in 0..4 {
        editor.frame(Vec::new());
    }
}

fn place_of(editor: &Screenless, wanted: &str) -> Rect {
    let texts = editor.texts();
    let found = texts.iter().rev().find(|shown| shown.text == wanted);
    found
        .unwrap_or_else(|| panic!("no {wanted:?} is shown"))
        .place
}

fn add_shape(editor: &mut Screenless, words: &str, at: [f64; 3]) -> ObjectId {
    let at = editor.app().view().sight().unwrap().point(at).unwrap();
    click_with(editor, at, PointerButton::Secondary);
    for word in ["Add", words] {
        let at = place_of(editor, word).center();
        click_with(editor, at, PointerButton::Primary);
    }
    match editor.app().selected() {
        Some(Target::Object(id)) => id.clone(),
        other => panic!("the new shape is not chosen: {other:?}"),
    }
}

fn row_of(editor: &Screenless, label: &str) -> Rect {
    let side = editor.app().view().place().unwrap().right();
    let texts = editor.texts().into_iter();
    let row = texts.filter(|shown| shown.text == label && shown.place.left() > side);
    row.map(|shown| shown.place).next().unwrap()
}

fn type_numbers(editor: &mut Screenless, label: &str, numbers: [i32; 3]) {
    for (part, number) in numbers.into_iter().enumerate() {
        let row = row_of(editor, label);
        let texts = editor.texts().into_iter();
        let fields = texts.filter(|shown| {
            let is_number = shown.text.parse::<f64>().is_ok();
            let is_beside = (shown.place.center().y - row.center().y).abs() < 6.0;
            is_number && is_beside && shown.place.left() > row.left()
        });
        let mut fields: Vec<Pos2> = fields.map(|shown| shown.place.center()).collect();
        fields.sort_by(|one, other| one.x.total_cmp(&other.x));
        click_with(editor, fields[part], PointerButton::Primary);
        for pressed in [true, false] {
            editor.frame(vec![key(Key::A, pressed, Modifiers::COMMAND)]);
        }
        editor.frame(vec![Event::Text(number.to_string())]);
        for pressed in [true, false] {
            editor.frame(vec![key(Key::Enter, pressed, Modifiers::NONE)]);
        }
        for _ in 0..4 {
            editor.frame(Vec::new());
        }
    }
}

fn tick_hole(editor: &mut Screenless, id: &ObjectId) {
    let row = row_of(editor, "Hole");
    for step in 1..60 {
        let at = row.right_center() + vec2(6.0 * step as f32, 0.0);
        click_with(editor, at, PointerButton::Primary);
        let project = editor.app().project().unwrap();
        let object = project.level().unwrap().object(id).unwrap();
        if object.settings().written().any(|(name, _)| name == "hole") {
            return;
        }
    }
    panic!("no box to tick beside Hole");
}

fn farthest_and_highest(editor: &mut Screenless) -> [f64; 2] {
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
    let mut most = [0.0f64; 2];
    for _ in 0..600 {
        runner.run(&log, 1);
        let [x, _, height] = place(runner.sim().player());
        most = [most[0].max(x), most[1].max(height)];
    }
    editor.frame(vec![key(Key::Escape, true, Modifiers::NONE)]);
    std::fs::remove_dir_all(folder).unwrap();
    most
}

#[test]
fn a_room_of_simple_shapes_is_walked_through_its_doorway_and_up_its_stairs() {
    let mut editor = editor("empty_room");
    editor.resize((1920, 1200));
    let project = editor.app_mut().project_mut().unwrap();
    let file = project.file().clone();
    let objects = project.level().unwrap().objects();
    let models = objects.filter(|object| object.kind() != "start");
    let models: Vec<_> = models
        .map(|object| tickora_project::Command::new(&file, Edit::Delete(object.id().clone())))
        .collect();
    project
        .run(Author::Person, "Clear the level", models)
        .unwrap();
    let above = Rotator::new(-90.0, 0.0, 0.0);
    let camera = PerspectiveCamera::new([450.0, 400.0, 1200.0], above, DEFAULT_FOV).unwrap();
    editor.app_mut().view_mut().stand_at(camera);
    for _ in 0..4 {
        editor.frame(Vec::new());
    }
    add_shape(&mut editor, "Box Shape", [450.0, 400.0, 0.0]);
    type_numbers(&mut editor, "Size", [1_400, 700, 20]);
    type_numbers(&mut editor, "Location", [450, 400, -20]);
    add_shape(&mut editor, "Stair Shape", [650.0, 400.0, 0.0]);
    type_numbers(&mut editor, "Location", [650, 400, 0]);
    add_shape(&mut editor, "Box Shape", [350.0, 400.0, 0.0]);
    type_numbers(&mut editor, "Size", [20, 700, 250]);
    type_numbers(&mut editor, "Location", [400, 400, 0]);

    let stops_at = 390.0 - f64::from(WALKER.half_width_cm);
    let [at_the_wall, height] = farthest_and_highest(&mut editor);
    assert!((at_the_wall - stops_at).abs() < 1.0, "{at_the_wall}");
    assert!(height < 10.0, "{height}");

    let door = add_shape(&mut editor, "Box Shape", [250.0, 400.0, 0.0]);
    type_numbers(&mut editor, "Size", [60, 100, 210]);
    type_numbers(&mut editor, "Location", [400, 400, 0]);
    tick_hole(&mut editor, &door);
    assert_eq!(editor.app().view().warnings(), []);
    let [past_the_door, height] = farthest_and_highest(&mut editor);
    assert!(past_the_door > 780.0, "{past_the_door}");
    assert!((195.0..210.0).contains(&height), "{height}");

    type_numbers(&mut editor, "Location", [400, 600, 0]);
    let [beside_the_door, _] = farthest_and_highest(&mut editor);
    assert!(
        (beside_the_door - stops_at).abs() < 1.0,
        "{beside_the_door}"
    );
}
