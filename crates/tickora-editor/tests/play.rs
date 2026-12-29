#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "common/walker.rs"]
mod walker;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::atomic::Ordering;
use std::time::Duration;

use common::Folder;
use egui::viewport::CursorGrab;
use egui::{
    Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, TouchPhase,
    ViewportCommand, ViewportOutput, pos2, vec2,
};
use tickora_app::pad::Axis;
use tickora_app::session::{self, Summary};
use tickora_app::{
    ButtonInput, Game, KeyCode, KeyInput, MouseButton, MouseScrollDelta, Names, Options, PadButton,
    PadEvent, Running,
};
use tickora_core::path::AssetPath;
use tickora_editor::game::LinkedGame;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::panel::Panel;
use tickora_editor::picture::Screenless;
use tickora_editor::play::{Play, SESSION};
use tickora_project::{Author, Backups, Command, Edit, Field, Hundredths, ObjectId, Why};
use tickora_render::{AdapterChoice, GraphicsDevice};
use walker::{ASKED_FOR_SOUND, Does, NOTCH, RIGHT_DOWN, RIGHT_UP, Walker, points_at};

const SIZE: (u32, u32) = (960, 540);
const FRAME: Duration = Duration::from_millis(25);

static GRAPHICS: LazyLock<GraphicsDevice> =
    LazyLock::new(|| GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap());

struct Desk {
    editor: Screenless,
    last: ViewportOutput,
    folder: Folder,
}

fn files(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() && entry.file_name() != "work" {
            found.extend(files(&path));
        } else if path.is_file() {
            found.insert(path.clone(), std::fs::read(&path).unwrap());
        }
    }
    found
}

impl Desk {
    fn new(name: &str) -> Desk {
        let folder = Folder::new(name);
        cellar::write(folder.path()).unwrap();
        let project = OpenProject::open(folder.path()).unwrap();
        let game = LinkedGame::new::<Walker>(folder.path());
        let mut editor = Screenless::new(&GRAPHICS, LayoutFile::none(), Some(project), SIZE)
            .unwrap()
            .with_game(Some(game));
        editor.set_frame_seconds(FRAME.as_secs_f64());
        let last = editor.frame(Vec::new());
        let mut desk = Desk {
            editor,
            last,
            folder,
        };
        desk.idle(3);
        desk
    }

    fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.last = self.editor.frame(Vec::new());
        }
    }

    fn does(&mut self, event: Event) -> Vec<ViewportCommand> {
        self.last = self.editor.frame(vec![event]);
        self.last.commands.clone()
    }

    fn click(&mut self, at: Pos2) -> Vec<ViewportCommand> {
        self.does(Event::PointerMoved(at));
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let commands = self.does(button(true));
        self.does(button(false));
        commands
    }

    fn click_the_view(&mut self) -> Vec<ViewportCommand> {
        let at = self.play().place().unwrap().center();
        self.click(at)
    }

    fn right_button(&mut self, pressed: bool) {
        self.does(Event::PointerButton {
            pos: self.play().place().unwrap().center(),
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }

    fn turn_the_wheel(&mut self, up: f32) {
        self.does(Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(0.0, up),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
    }

    fn controller(&mut self, event: PadEvent) {
        self.editor.app_mut().hear_controller(0, event);
        self.idle(1);
    }

    fn click_the_button(&mut self, icon: &str) {
        let texts = self.editor.texts();
        let button = texts.iter().find(|text| text.text == icon).unwrap();
        self.click(button.place.center());
    }

    fn key(&mut self, key: Key, pressed: bool, modifiers: Modifiers) -> Vec<ViewportCommand> {
        self.does(Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        })
    }

    fn play(&self) -> &Play {
        self.editor.app().play().unwrap()
    }

    fn start(&mut self) -> PathBuf {
        self.editor.app_mut().play_from(7).unwrap();
        self.idle(1);
        self.play().folder().to_path_buf()
    }

    fn is_playing(&self) -> bool {
        self.editor.app().play().is_some()
    }

    fn project(&mut self) -> &mut OpenProject {
        self.editor.app_mut().project_mut().unwrap()
    }

    fn start_object(&mut self) -> ObjectId {
        let level = self.project().level().unwrap();
        let mut starts = level.objects().filter(|object| object.kind() == "start");
        starts.next().unwrap().id().clone()
    }

    fn move_the_start(&mut self, x: i16, y: i16) {
        let id = self.start_object();
        let edit = Edit::Change(id, Field::At([x, y, 0].map(Hundredths::whole)));
        let file = AssetPath::new(cellar::LEVEL).unwrap();
        let commands = vec![Command::new(&file, edit)];
        self.project()
            .run(Author::Person, "Move the start", commands)
            .unwrap();
    }

    fn says(&self, words: &str) -> bool {
        self.editor
            .texts()
            .iter()
            .any(|text| text.text.contains(words))
    }

    fn said(&self) -> Vec<String> {
        let texts = self.editor.texts();
        texts.into_iter().map(|text| text.text).collect()
    }
}

fn summary(folder: &Path) -> Summary {
    let (_, summary) = session::load::<Does>(&folder.join(SESSION)).unwrap();
    summary
}

fn done(folder: &Path) -> Vec<Does> {
    let (log, _) = session::load::<Does>(&folder.join(SESSION)).unwrap();
    log.events().iter().map(|event| event.input).collect()
}

fn input(code: KeyCode, pressed: bool) -> KeyInput {
    KeyInput {
        code,
        pressed,
        repeat: false,
        synthetic: false,
    }
}

fn wait(game: &mut Running<Walker>, frames: u32) {
    for _ in 0..frames {
        game.frame(FRAME);
    }
}

#[test]
fn the_same_keys_give_the_same_hash_in_the_editor_and_with_no_window() {
    let mut desk = Desk::new("play-hash");
    desk.move_the_start(123, 45);
    let before = files(desk.folder.path());
    let level = desk.project().level().unwrap().write();
    let played = desk.start();
    desk.click_the_view();
    assert!(desk.play().has_the_mouse());
    desk.key(Key::W, true, Modifiers::NONE);
    desk.does(Event::MouseMoved(vec2(31.0, 0.0)));
    desk.idle(4);
    desk.key(Key::W, false, Modifiers::NONE);
    desk.idle(2);
    let ticks = desk.play().ticks();
    desk.key(Key::Escape, true, Modifiers::NONE);
    assert!(!desk.is_playing());
    let in_the_editor = summary(&played);

    let options = Options {
        seed: Some(7),
        start: Some("main".to_string()),
        project: Some(played.clone()),
        ..Options::default()
    };
    let mut alone = Running::<Walker>::start(7, &options).unwrap();
    alone.focus(true);
    alone.frame(Duration::ZERO);
    wait(&mut alone, 2);
    alone.click();
    alone.hold_mouse(true);
    alone.frame(FRAME);
    alone.key(input(KeyCode::KeyW, true));
    alone.frame(FRAME);
    alone.mouse(31.0, 0.0);
    wait(&mut alone, 5);
    alone.key(input(KeyCode::KeyW, false));
    wait(&mut alone, 4);
    assert_eq!(in_the_editor, alone.game().stage().summary());
    assert!(ticks == 18 && in_the_editor.level.is_some());
    assert_eq!(alone.game().stage().sim().at, 12_300 + 9);
    assert_eq!(alone.game().stage().sim().facing, 31);

    assert_eq!(files(desk.folder.path()), before);
    assert_eq!(desk.project().level().unwrap().write(), level);
    assert!(desk.project().has_unsaved_changes());
    assert_eq!(ASKED_FOR_SOUND.load(Ordering::Relaxed), 0);
}

#[test]
fn every_button_the_wheel_and_a_controller_reach_the_game_as_in_its_own_window() {
    let mut desk = Desk::new("play-devices");
    let played = desk.start();
    let pad = [
        PadEvent::PluggedIn(Names::PlayStation),
        PadEvent::Button(PadButton::South, true),
        PadEvent::Button(PadButton::South, false),
        PadEvent::Axis(Axis::MoveUp, 0.9),
        PadEvent::Axis(Axis::MoveUp, 0.0),
    ];
    desk.click_the_view();
    desk.right_button(true);
    desk.idle(1);
    desk.right_button(false);
    desk.turn_the_wheel(2.0);
    for event in pad {
        desk.controller(event);
    }
    desk.idle(1);
    desk.key(Key::Escape, true, Modifiers::NONE);

    let options = Options {
        seed: Some(7),
        start: Some("main".to_string()),
        project: Some(played.clone()),
        ..Options::default()
    };
    let mut alone = Running::<Walker>::start(7, &options).unwrap();
    let press = |alone: &mut Running<Walker>, button, pressed| {
        alone.button(ButtonInput { button, pressed });
    };
    alone.focus(true);
    alone.frame(Duration::ZERO);
    wait(&mut alone, 2);
    press(&mut alone, MouseButton::Left, true);
    alone.hold_mouse(true);
    press(&mut alone, MouseButton::Left, false);
    wait(&mut alone, 1);
    press(&mut alone, MouseButton::Right, true);
    wait(&mut alone, 2);
    press(&mut alone, MouseButton::Right, false);
    wait(&mut alone, 1);
    alone.wheel(MouseScrollDelta::LineDelta(0.0, 2.0));
    wait(&mut alone, 1);
    for event in pad {
        alone.pad(0, event);
        wait(&mut alone, 1);
    }
    wait(&mut alone, 2);
    assert_eq!(summary(&played), alone.game().stage().summary());
    let wanted = [
        RIGHT_DOWN,
        RIGHT_UP,
        Does::Turn(2 * NOTCH),
        Does::Walk(1),
        Does::Walk(0),
        Does::Walk(2),
        Does::Walk(0),
    ];
    assert_eq!(done(&played), wanted);
}

#[test]
fn a_held_button_is_let_go_and_the_wheel_stays_with_the_editor_once_the_mouse_is_back() {
    let mut desk = Desk::new("play-lets-go");
    let played = desk.start();
    desk.right_button(true);
    desk.right_button(false);
    desk.click_the_view();
    desk.right_button(true);
    desk.key(Key::F1, true, Modifiers::SHIFT);
    desk.right_button(false);
    desk.turn_the_wheel(1.0);
    desk.idle(1);
    drop(desk.editor);
    assert_eq!(done(&played), [RIGHT_DOWN, RIGHT_UP]);
}

#[test]
fn a_controller_plays_without_a_click_and_a_question_stops_it() {
    let mut desk = Desk::new("play-controller");
    desk.move_the_start(5, 5);
    let played = desk.start();
    desk.controller(PadEvent::Button(PadButton::South, true));
    desk.editor.ask_to_close();
    desk.idle(2);
    desk.controller(PadEvent::Button(PadButton::South, false));
    desk.controller(PadEvent::Button(PadButton::South, true));
    drop(desk.editor);
    assert_eq!(done(&played), [Does::Walk(1)]);
}

#[test]
fn a_game_that_breaks_is_stopped_and_the_editor_lives() {
    let mut desk = Desk::new("play-breaks");
    let before = files(desk.folder.path());
    for (key, words) in [(Key::B, "the floor gave way"), (Key::N, "no key for 7")] {
        let played = desk.start();
        desk.click_the_view();
        desk.idle(2);
        desk.key(key, true, Modifiers::NONE);
        desk.idle(1);
        assert!(!desk.is_playing());
        assert!(desk.says(words), "{:?}", desk.said());
        assert!(desk.says("walker.rs:"), "{:?}", desk.said());
        assert!(summary(&played).ticks > 0);
        let grabs = [
            ViewportCommand::CursorGrab(CursorGrab::Confined),
            ViewportCommand::CursorGrab(CursorGrab::Locked),
        ];
        assert!(!grabs.iter().any(|grab| desk.last.commands.contains(grab)));
    }
    assert_eq!(files(desk.folder.path()), before);
    desk.move_the_start(1, 2);
    assert!(desk.project().undo().is_some());
    desk.start();
    desk.idle(2);
    assert!(desk.play().ticks() > 0);
}

#[test]
fn a_level_that_cannot_be_played_says_why() {
    let mut desk = Desk::new("play-refused");
    desk.move_the_start(0, 9_500);
    let error = desk.editor.app_mut().play_from(1).unwrap_err();
    assert!(error.contains("too far away"), "{error}");
    let edit = Edit::Delete(desk.start_object());
    let file = AssetPath::new(cellar::LEVEL).unwrap();
    let commands = vec![Command::new(&file, edit)];
    desk.project()
        .run(Author::Person, "Delete the start", commands)
        .unwrap();
    desk.key(Key::P, true, Modifiers::ALT);
    desk.idle(1);
    assert!(!desk.is_playing());
    assert!(desk.says("the level has no start"), "{:?}", desk.said());
}

#[test]
fn a_click_gives_the_mouse_and_the_keys_and_shift_f1_takes_them_back() {
    let mut desk = Desk::new("play-mouse");
    desk.start();
    desk.key(Key::W, true, Modifiers::NONE);
    desk.key(Key::W, false, Modifiers::NONE);
    assert!(!desk.play().has_the_keyboard());
    let commands = desk.click_the_view();
    assert!(commands.contains(&ViewportCommand::CursorGrab(CursorGrab::Locked)));
    let steps = desk.project().project().done().count();
    desk.editor.app_mut().select_all(&[]);
    desk.key(Key::W, true, Modifiers::NONE);
    let commands = desk.key(Key::F1, true, Modifiers::SHIFT);
    assert!(commands.contains(&ViewportCommand::CursorGrab(CursorGrab::None)));
    assert!(!desk.play().has_the_mouse() && !desk.play().has_the_keyboard());
    let ticks = desk.play().ticks();
    desk.idle(3);
    assert!(desk.play().ticks() > ticks);
    let played = desk.play().folder().to_path_buf();
    desk.key(Key::Escape, true, Modifiers::NONE);
    assert_eq!(done(&played), [Does::Walk(1), Does::Walk(0)]);
    assert_eq!(desk.project().project().done().count(), steps);
}

#[test]
fn escape_stops_the_game_with_or_without_the_keyboard() {
    let mut desk = Desk::new("play-escape");
    let played = desk.start();
    desk.click_the_view();
    desk.key(Key::Escape, true, Modifiers::SHIFT);
    assert!(desk.is_playing(), "Shift+Esc has no job");
    assert!(desk.play().has_the_mouse());
    let commands = desk.key(Key::Escape, true, Modifiers::NONE);
    assert!(commands.contains(&ViewportCommand::CursorGrab(CursorGrab::None)));
    assert!(!desk.is_playing());
    assert_eq!(done(&played), []);

    desk.start();
    desk.click_the_view();
    desk.key(Key::F1, true, Modifiers::SHIFT);
    desk.key(Key::Escape, true, Modifiers::SHIFT);
    assert!(desk.is_playing());
    desk.key(Key::Escape, true, Modifiers::NONE);
    assert!(!desk.is_playing());
}

#[test]
fn another_window_takes_the_mouse_and_the_keys_from_the_game() {
    let mut desk = Desk::new("play-focus");
    desk.start();
    desk.click_the_view();
    assert!(desk.play().has_the_mouse());
    let commands = desk.does(Event::WindowFocused(false));
    assert!(commands.contains(&ViewportCommand::CursorGrab(CursorGrab::None)));
    assert!(!desk.play().has_the_keyboard());
}

#[test]
fn the_editor_keeps_its_keys_until_the_game_has_them() {
    let mut desk = Desk::new("play-keys");
    desk.move_the_start(5, 5);
    desk.start();
    desk.click_the_view();
    desk.key(Key::Z, true, Modifiers::COMMAND);
    assert_eq!(desk.project().project().done().count(), 1);
    desk.key(Key::F1, true, Modifiers::SHIFT);
    desk.key(Key::Z, true, Modifiers::COMMAND);
    assert_eq!(desk.project().project().done().count(), 0);
    assert!(desk.is_playing());
}

#[test]
fn a_click_beside_the_view_gives_the_keys_to_the_editor() {
    let mut desk = Desk::new("play-beside");
    desk.start();
    desk.click_the_view();
    desk.key(Key::M, true, Modifiers::NONE);
    assert!(desk.play().has_the_keyboard() && !desk.play().has_the_mouse());
    desk.click(pos2(SIZE.0 as f32 - 20.0, SIZE.1 as f32 / 2.0));
    assert!(!desk.play().has_the_keyboard());
}

#[test]
fn the_view_shows_the_game_while_it_plays_and_the_level_after() {
    let mut desk = Desk::new("play-picture");
    let green = |desk: &Desk, at: Pos2| {
        let image = desk.editor.picture().unwrap();
        let pixel = (at.y as usize * image.width as usize + at.x as usize) * 4;
        let [red, green, blue] = [0, 1, 2].map(|part| image.pixels[pixel + part]);
        green > 200 && red < 60 && blue < 60
    };
    let at = desk.editor.app().view().place().unwrap().center();
    let camera = desk.editor.app().view().camera();
    let level = desk.editor.picture().unwrap();
    assert!(!green(&desk, at));
    desk.key(Key::P, true, Modifiers::ALT);
    desk.idle(2);
    assert!(green(&desk, at));
    desk.click_the_button(egui_phosphor::regular::STOP);
    assert!(!desk.is_playing());
    desk.does(Event::PointerGone);
    desk.idle(3);
    assert_eq!(desk.editor.app().view().camera(), camera);
    let after = desk.editor.picture().unwrap();
    let row = |image: &tickora_render::Image| {
        let from = at.y as usize * image.width as usize * 4;
        image.pixels[from + at.x as usize * 4..][..200].to_vec()
    };
    assert_eq!(row(&after), row(&level));
}

#[test]
fn a_game_in_the_view_moves_without_any_input() {
    let mut desk = Desk::new("play-repaint");
    desk.idle(40);
    assert!(
        desk.last.repaint_delay > FRAME,
        "{:?}",
        desk.last.repaint_delay
    );
    desk.start();
    for _ in 0..5 {
        desk.idle(1);
        assert_eq!(desk.last.repaint_delay, Duration::ZERO);
    }
}

#[test]
fn the_game_gets_the_pointer_in_its_own_pixels() {
    let mut desk = Desk::new("play-pointer");
    desk.editor.set_scale(2.0);
    desk.editor.resize((2 * SIZE.0, 2 * SIZE.1));
    desk.idle(5);
    let played = desk.start();
    desk.idle(1);
    let place = desk.play().place().unwrap();
    let at = place.min + vec2(40.25, 30.25);
    desk.click(at);
    desk.key(Key::P, true, Modifiers::NONE);
    desk.does(Event::PointerMoved(place.min + vec2(7.25, 90.25)));
    desk.key(Key::P, true, Modifiers::NONE);
    desk.idle(1);
    desk.key(Key::Escape, true, Modifiers::NONE);
    let points = [(80.0, 60.0), (14.0, 180.0)].map(points_at);
    assert_eq!(done(&played), points);
}

#[test]
fn a_key_counts_by_its_place_and_not_by_its_letter() {
    let mut desk = Desk::new("play-physical");
    let played = desk.start();
    desk.click_the_view();
    desk.does(Event::Key {
        key: Key::Z,
        physical_key: Some(Key::W),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    desk.idle(1);
    desk.key(Key::Escape, true, Modifiers::NONE);
    assert_eq!(done(&played), [Does::Walk(1)]);
}

#[test]
fn a_question_takes_the_keys_from_the_game() {
    let mut desk = Desk::new("play-question");
    desk.move_the_start(5, 5);
    let played = desk.start();
    desk.click_the_view();
    assert!(desk.play().has_the_keyboard() && desk.play().has_the_mouse());
    desk.editor.ask_to_close();
    desk.idle(2);
    assert!(desk.says("Save the changes before leaving?"));
    assert!(!desk.play().has_the_keyboard() && !desk.play().has_the_mouse());
    desk.key(Key::W, true, Modifiers::NONE);
    desk.idle(1);
    desk.editor.app_mut().close(Panel::Viewport);
    drop(desk.editor);
    assert_eq!(done(&played), []);
}

#[test]
fn a_script_changed_just_before_play_is_the_one_that_is_played() {
    let mut desk = Desk::new("play-script");
    let file = cellar::LEVEL.replace(".level.json", ".rhai");
    let text = "fn f(me, who) {}";
    std::fs::write(desk.folder.file(&file), text).unwrap();
    let played = desk.start();
    assert_eq!(std::fs::read_to_string(played.join(&file)).unwrap(), text);
}

#[test]
fn a_backup_is_made_before_each_play_and_none_when_nothing_changed() {
    let mut desk = Desk::new("play-backup");
    desk.editor.app_mut().keep_backups();
    let file = cellar::LEVEL.replace(".level.json", ".rhai");
    let script = AssetPath::new(&file).unwrap();
    for text in ["fn one(me, who) {}", "fn two(me, who) {}"] {
        let words = Edit::Script(Some(text.to_string()));
        let commands = vec![Command::new(&script, words)];
        let project = desk.project();
        project.run(Author::Person, "Write", commands).unwrap();
        for _ in 0..2 {
            desk.start();
            desk.click_the_view();
            desk.key(Key::Escape, true, Modifiers::NONE);
            assert!(!desk.is_playing());
        }
    }
    let all = Backups::open(desk.folder.path()).unwrap().all().unwrap();
    let before_play = all.iter().filter(|it| it.why() == Why::Play);
    let kept = before_play.map(|it| it.read_files().unwrap());
    let kept: Vec<Vec<(AssetPath, Vec<u8>)>> = kept.collect();
    let copy = |text: &str| vec![(script.clone(), text.as_bytes().to_vec())];
    assert_eq!(
        kept,
        [copy("fn two(me, who) {}"), copy("fn one(me, who) {}")]
    );
}

#[test]
fn git_does_not_see_what_was_played() {
    let mut desk = Desk::new("play-ignored");
    let played = desk.start();
    let ignore = played.parent().unwrap().join(".gitignore");
    assert_eq!(std::fs::read_to_string(ignore).unwrap(), "*\n");
}

#[test]
fn a_game_that_quits_or_loses_its_panel_leaves_the_mouse_free() {
    let mut desk = Desk::new("play-quits");
    desk.start();
    desk.click_the_view();
    desk.editor.app_mut().close(Panel::Viewport);
    desk.idle(1);
    assert!(!desk.play().has_the_mouse());
    let ticks = desk.play().ticks();
    desk.idle(2);
    assert!(desk.play().ticks() > ticks);
    desk.editor.app_mut().open(Panel::Viewport);
    desk.idle(3);
    desk.click_the_view();
    let commands = desk.key(Key::Q, true, Modifiers::NONE);
    assert!(!desk.is_playing());
    assert!(commands.contains(&ViewportCommand::CursorGrab(CursorGrab::None)));
    assert!(desk.says("kept in work/editor/play/"), "{:?}", desk.said());
}

#[test]
fn only_the_games_own_project_can_be_played() {
    let desk = Desk::new("play-home");
    let other = Folder::new("play-elsewhere");
    cellar::write(other.path()).unwrap();
    let open = || Some(OpenProject::open(other.path()).unwrap());
    let screenless = || Screenless::new(&GRAPHICS, LayoutFile::none(), open(), SIZE).unwrap();
    let game = LinkedGame::new::<Walker>(desk.folder.path());
    let mut editor = screenless().with_game(Some(game));
    let error = editor.app_mut().play_from(1).unwrap_err();
    assert!(error.contains("can only play Walker"), "{error}");
    let error = screenless().app_mut().play_from(1).unwrap_err();
    assert!(error.contains("Only the editor of a game"), "{error}");
    assert!(!other.file("work/editor/play").exists());
}

#[test]
fn what_is_still_being_typed_is_played_too() {
    let mut desk = Desk::new("play-typed");
    let id = desk.start_object();
    let file = AssetPath::new(cellar::LEVEL).unwrap();
    let edit = Edit::Change(id.clone(), Field::Name("Way in".to_string()));
    desk.project()
        .run(
            Author::Person,
            "Name the start",
            vec![Command::new(&file, edit)],
        )
        .unwrap();
    desk.editor.app_mut().select_all(std::slice::from_ref(&id));
    desk.idle(3);
    let texts = desk.editor.texts();
    let fields = texts.iter().filter(|text| text.text == "Way in");
    let field = fields.max_by(|one, other| one.place.min.y.total_cmp(&other.place.min.y));
    let at = field.unwrap().place.center();
    desk.click(at);
    desk.does(Event::Text("Typed".to_string()));
    desk.key(Key::P, true, Modifiers::ALT);
    let level = desk.project().level().unwrap().write();
    assert!(level.contains("Typed"), "{level}");
    let played = desk.play().folder().join(cellar::LEVEL);
    assert_eq!(std::fs::read_to_string(played).unwrap(), level);
}
