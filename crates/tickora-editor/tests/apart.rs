#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "common/walker.rs"]
mod walker;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::LazyLock;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::Folder;
use egui::{
    Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, TouchPhase, pos2,
};
use tickora_app::pad::Axis;
use tickora_app::session::{self, Summary};
use tickora_app::{Game, Options, PadEvent, Running};
use tickora_core::path::AssetPath;
use tickora_editor::apart::{AS_THE_GAME, LOOKED_AT_EVERY};
use tickora_editor::game::LinkedGame;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::picture::Screenless;
use tickora_editor::play::SESSION;
use tickora_editor::terminal::Terminals;
use tickora_editor::terminal::shells::{Shells, local};
use tickora_link::{Client, Failed, Found, PlayOrder, Question, Reply};
use tickora_project::{Author, Edit, Field, Hundredths, ObjectId};
use tickora_render::{AdapterChoice, GraphicsDevice};
use walker::{
    ASKED_FOR_SOUND, CRUMBLES, CRUMBLES_AT_TICK, Does, NOTCH, RIGHT_DOWN, SLOW, STUCK, Walker,
};

const SIZE: (u32, u32) = (960, 540);
const TICKS: u64 = 90;
const NEVER_DONE: u64 = 1_000_000;
const SEED: u64 = 7;
const PATIENCE: Duration = Duration::from_secs(30);
const ALT_SHIFT: Modifiers = Modifiers::ALT.plus(Modifiers::SHIFT);

static GRAPHICS: LazyLock<GraphicsDevice> =
    LazyLock::new(|| GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap());

struct Desk {
    editor: Screenless,
    folder: Folder,
}

impl Desk {
    fn new(name: &str, ticks: u64) -> Desk {
        let folder = Folder::new(name);
        cellar::write(folder.path()).unwrap();
        let project = OpenProject::open(folder.path()).unwrap();
        let game = LinkedGame::new::<Walker>(folder.path());
        let editor = Screenless::new(&GRAPHICS, LayoutFile::none(), Some(project), SIZE)
            .unwrap()
            .with_game(Some(game))
            .with_play_apart(ticks);
        let mut desk = Desk { editor, folder };
        desk.idle(3);
        desk
    }

    fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.editor.frame(Vec::new());
        }
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.editor.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]);
    }

    fn click_the_button(&mut self, icon: &str) {
        let texts = self.editor.texts();
        let button = texts.iter().find(|text| text.text == icon).unwrap();
        self.click(button.place.center());
    }

    fn click(&mut self, pos: egui::Pos2) {
        self.editor.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.editor.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
    }

    fn project(&mut self) -> &mut OpenProject {
        self.editor.app_mut().project_mut().unwrap()
    }

    fn change(&mut self, edit: impl FnOnce(ObjectId) -> Edit) {
        let level = self.project().level().unwrap();
        let id = {
            let mut starts = level.objects().filter(|object| object.kind() == "start");
            starts.next().unwrap().id().clone()
        };
        let edit = edit(id);
        let file = AssetPath::new(cellar::LEVEL).unwrap();
        let commands = vec![tickora_project::Command::new(&file, edit)];
        self.project()
            .run(Author::Person, "Change the start", commands)
            .unwrap();
    }

    fn move_the_start(&mut self, x: i16, y: i16) {
        let at = [x, y, 0].map(Hundredths::whole);
        self.change(|id| Edit::Change(id, Field::At(at)));
    }

    fn is_apart(&self) -> bool {
        self.editor.app().apart().is_some()
    }

    fn played(&self) -> PathBuf {
        self.editor.app().apart().unwrap().folder().to_path_buf()
    }

    fn start(&mut self) -> PathBuf {
        self.editor.app_mut().play_apart_from(SEED).unwrap();
        self.played()
    }

    fn wait_for_the_end(&mut self) {
        let last = Instant::now() + PATIENCE;
        while self.is_apart() {
            assert!(Instant::now() < last, "the game does not end");
            std::thread::sleep(Duration::from_millis(10));
            self.idle(1);
        }
        self.idle(1);
    }

    fn wait_for_the_session(&self) {
        let last = Instant::now() + PATIENCE;
        while !session::sidecar(&self.played().join(SESSION)).exists() {
            assert!(Instant::now() < last, "the game does not begin");
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    fn said(&self) -> String {
        let texts = self.editor.texts().into_iter().map(|text| text.text);
        texts.collect::<Vec<_>>().join("\n")
    }

    fn says(&self, words: &str) {
        assert!(self.said().contains(words), "{words}: {}", self.said());
    }
}

fn summary(folder: &Path) -> Summary {
    let (_, summary) = session::load::<Does>(&folder.join(SESSION)).unwrap();
    summary
}

fn played_here(project: &Path) -> Summary {
    let options = Options {
        seed: Some(SEED),
        start: Some("main".to_string()),
        project: Some(project.to_path_buf()),
        ..Options::default()
    };
    let mut alone = Running::<Walker>::start(SEED, &options).unwrap();
    for _ in 0..TICKS {
        alone.game_mut().tick();
    }
    alone.game().stage().summary()
}

fn the_second_process_gets_the_unsaved_level_and_returns_the_same_hash() {
    let mut desk = Desk::new("apart-hash", TICKS);
    desk.move_the_start(123, 45);
    let saved = std::fs::read(desk.folder.file(cellar::LEVEL)).unwrap();
    let played = desk.start();
    desk.idle(1);
    desk.says("in its own window");
    desk.wait_for_the_end();
    let apart = summary(&played);
    assert_eq!(apart, played_here(&played));
    assert_eq!(apart.ticks, TICKS);
    assert_ne!(apart.state_hash, played_here(desk.folder.path()).state_hash);
    desk.says("Played for 1.5 s, kept in work/editor/play/");
    let printed = std::fs::read_to_string(played.join("output.txt")).unwrap();
    assert!(printed.contains(&apart.to_text()), "{printed}");
    let after = std::fs::read(desk.folder.file(cellar::LEVEL)).unwrap();
    assert_eq!(after, saved);
    assert!(desk.project().has_unsaved_changes());
}

fn replayed(played: &Path) -> (bool, String) {
    let replayed = Command::new(std::env::current_exe().unwrap())
        .args([AS_THE_GAME, "--project"])
        .arg(played)
        .arg("--replay")
        .arg(played.join(SESSION))
        .output()
        .unwrap();
    let text = String::from_utf8(replayed.stdout).unwrap();
    (replayed.status.success(), text)
}

fn click_the_view(desk: &mut Desk) {
    let at = desk.editor.app().play().unwrap().place().unwrap().center();
    desk.editor.frame(vec![Event::PointerMoved(at)]);
    desk.editor.frame(vec![Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    }]);
}

fn a_game_that_broke_in_the_view_breaks_again_when_replayed() {
    let mut desk = Desk::new("apart-broke-in-view", TICKS);
    desk.editor.app_mut().play_from(SEED).unwrap();
    desk.idle(2);
    let played = desk.editor.app().play().unwrap().folder().to_path_buf();
    click_the_view(&mut desk);
    desk.idle(1);
    desk.editor.frame(vec![
        Event::MouseMoved(egui::vec2(31.0, 0.0)),
        Event::Key {
            key: Key::B,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        },
    ]);
    assert!(desk.editor.app().play().is_none());
    let (log, saved) = session::load::<Does>(&played.join(SESSION)).unwrap();
    let events = log.events().iter().map(|event| (event.tick, event.input));
    assert_eq!(
        events.collect::<Vec<_>>(),
        [(saved.ticks, Does::Turn(31)), (saved.ticks, Does::Break)]
    );
    let (is_good, text) = replayed(&played);
    let broke = format!("broke in tick {}: the floor gave way", saved.ticks + 1);
    assert!(is_good && text.contains(&broke), "{text}");
}

fn a_game_that_broke_in_the_second_process_breaks_again_when_replayed() {
    let mut desk = Desk::new("apart-broke-apart", TICKS);
    desk.move_the_start(CRUMBLES, 0);
    let played = desk.start();
    desk.wait_for_the_end();
    desk.says("The game broke after 0.5 s: the floor\ncrumbles (");
    assert_eq!(summary(&played).ticks, CRUMBLES_AT_TICK);
    let (is_good, text) = replayed(&played);
    assert!(
        is_good && text.contains("broke in tick 31: the floor crumbles"),
        "{text}"
    );
    let sidecar = session::sidecar(&played.join(SESSION));
    let kept = std::fs::read_to_string(&sidecar).unwrap();
    std::fs::write(&sidecar, kept.replace("crumbles", "is gone")).unwrap();
    let (is_good, text) = replayed(&played);
    assert!(!is_good && text.contains("MISMATCH"), "{text}");
    let whole = kept.replace("broke=the floor crumbles\n", "");
    std::fs::write(&sidecar, whole.replace("ticks=30", "ticks=31")).unwrap();
    let (is_good, text) = replayed(&played);
    let broke = text.contains("broke in tick 31: the floor crumbles");
    assert!(!is_good && broke, "{text}");
}

fn keys_buttons_the_wheel_and_a_controller_in_the_view_give_the_same_hash_in_the_second_process() {
    let mut desk = Desk::new("apart-keys", TICKS);
    desk.move_the_start(5, 5);
    desk.editor.app_mut().play_from(SEED).unwrap();
    desk.idle(2);
    let played = desk.editor.app().play().unwrap().folder().to_path_buf();
    click_the_view(&mut desk);
    desk.key(Key::W, Modifiers::NONE);
    desk.idle(5);
    let pos = desk.editor.app().play().unwrap().place().unwrap().center();
    desk.editor.frame(vec![Event::PointerButton {
        pos,
        button: PointerButton::Secondary,
        pressed: true,
        modifiers: Modifiers::NONE,
    }]);
    desk.editor.frame(vec![Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 1.0),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    }]);
    let push = PadEvent::Axis(Axis::MoveUp, 1.0);
    desk.editor.app_mut().hear_controller(0, push);
    desk.idle(2);
    desk.key(Key::Escape, Modifiers::NONE);
    let (log, _) = session::load::<Does>(&played.join(SESSION)).unwrap();
    let does: Vec<Does> = log.events().iter().map(|event| event.input).collect();
    let wanted = [Does::Walk(1), RIGHT_DOWN, Does::Turn(NOTCH), Does::Walk(2)];
    assert_eq!(does, wanted);
    let (is_good, text) = replayed(&played);
    assert!(is_good && text.contains("match"), "{text}");
}

fn the_button_and_the_keys_play_apart_and_only_the_stop_button_ends_it() {
    let mut desk = Desk::new("apart-stop", NEVER_DONE);
    desk.move_the_start(SLOW, 0);
    for by_key in [true, false] {
        if by_key {
            desk.key(Key::P, ALT_SHIFT);
        } else {
            desk.click_the_button(egui_phosphor::regular::APP_WINDOW);
        }
        assert!(desk.editor.app().play().is_none());
        let played = desk.played();
        desk.wait_for_the_session();
        desk.idle(1);
        assert!(desk.is_apart());
        desk.key(Key::Escape, Modifiers::NONE);
        desk.idle(2);
        assert!(!desk.editor.app().apart().unwrap().is_ending());
        desk.click_the_button(egui_phosphor::regular::STOP);
        desk.wait_for_the_end();
        desk.says("Played for");
        let ticks = summary(&played).ticks;
        assert!((1..NEVER_DONE).contains(&ticks), "{ticks}");
    }
}

fn the_level_can_be_changed_meanwhile_and_only_one_game_runs() {
    let mut desk = Desk::new("apart-one", NEVER_DONE);
    desk.move_the_start(SLOW, 0);
    let played = desk.start();
    let handed_over = std::fs::read(played.join(cellar::LEVEL)).unwrap();
    for error in [
        desk.editor.app_mut().play_from(1).unwrap_err(),
        desk.editor.app_mut().play_apart_from(1).unwrap_err(),
    ] {
        assert_eq!(error, "The game is running");
    }
    desk.move_the_start(1, 2);
    desk.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(desk.project().project().done().count(), 1);
    assert!(desk.is_apart());
    assert_eq!(
        std::fs::read(played.join(cellar::LEVEL)).unwrap(),
        handed_over
    );
    desk.click_the_button(egui_phosphor::regular::STOP);
    desk.wait_for_the_end();
    desk.editor.app_mut().play_from(1).unwrap();
    let error = desk.editor.app_mut().play_apart_from(1).unwrap_err();
    assert_eq!(error, "The game is running");
}

fn a_game_apart_goes_on_while_the_terminal_and_the_editor_are_used() {
    let mut desk = Desk::new("apart-terminal", NEVER_DONE);
    desk.move_the_start(SLOW, 0);
    let mut shells = local();
    shells.retain(|shell| ["Command Prompt", "bash", "sh"].contains(&shell.name.as_str()));
    shells.truncate(1);
    let terminals = Terminals::with_shells(Shells::of(shells));
    desk.editor.app_mut().use_terminals(terminals);
    let text = |desk: &Desk| {
        let tab = desk.editor.app().terminals().current();
        tab.map_or_else(String::new, |tab| tab.screen().text())
    };
    let wait = |desk: &mut Desk, what: &str| {
        let last = Instant::now() + PATIENCE;
        while !text(desk).contains(what) {
            assert!(Instant::now() < last, "no {what:?} in {}", text(desk));
            std::thread::sleep(Duration::from_millis(10));
            desk.idle(1);
        }
    };
    while text(&desk).trim().is_empty() {
        std::thread::sleep(Duration::from_millis(10));
        desk.idle(1);
    }
    let played = desk.start();
    desk.wait_for_the_session();
    let place = pos2(SIZE.0 as f32 * 0.7, SIZE.1 as f32 * 0.5);
    desk.click(place);
    desk.editor
        .frame(vec![Event::Text("echo coal_and_shale".to_string())]);
    desk.key(Key::Enter, Modifiers::NONE);
    wait(&mut desk, "\ncoal_and_shale");
    desk.key(Key::Escape, Modifiers::NONE);
    desk.idle(2);
    let apart = desk.editor.app().apart().unwrap();
    assert!(!apart.is_ending(), "a key of the terminal ended the game");
    let view = desk.editor.app().view().place().unwrap();
    desk.click(view.left_top() + egui::vec2(8.0, 8.0));
    desk.move_the_start(9, 9);
    desk.key(Key::Z, Modifiers::COMMAND);
    desk.says("Undone: Change the start. Playing");
    assert!(desk.is_apart());
    desk.click_the_button(egui_phosphor::regular::STOP);
    desk.wait_for_the_end();
    assert!(summary(&played).ticks > 0);
}

fn a_game_that_breaks_says_why_and_the_editor_lives() {
    let mut desk = Desk::new("apart-breaks", TICKS);
    desk.move_the_start(0, 9_500);
    desk.start();
    desk.wait_for_the_end();
    desk.says("The game broke after 0.0 s: too far away (");
    desk.says("walker.rs:");
    desk.change(Edit::Delete);
    desk.start();
    desk.wait_for_the_end();
    desk.says("The game broke after 0.0 s: the level has no start");
    desk.key(Key::Z, Modifiers::COMMAND);
    desk.key(Key::Z, Modifiers::COMMAND);
    let played = desk.start();
    desk.wait_for_the_end();
    assert_eq!(summary(&played).ticks, TICKS);
}

fn a_game_that_never_returns_from_a_tick_is_ended_by_force() {
    let mut desk = Desk::new("apart-stuck", TICKS);
    desk.move_the_start(STUCK, 0);
    desk.start();
    desk.wait_for_the_session();
    desk.idle(3);
    assert!(desk.is_apart());
    desk.click_the_button(egui_phosphor::regular::STOP);
    desk.idle(1);
    desk.says("Ending levels/");
    desk.wait_for_the_end();
    desk.says("it did not stop when asked");
}

fn closing_the_editor_ends_the_game_and_keeps_what_was_played() {
    let mut desk = Desk::new("apart-closed", NEVER_DONE);
    desk.move_the_start(SLOW, 0);
    let played = desk.start();
    desk.wait_for_the_session();
    let Desk { editor, folder } = desk;
    drop(editor);
    let ticks = summary(&played).ticks;
    assert!(ticks > 0);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(summary(&played).ticks, ticks);
    drop(folder);
}

fn a_stuck_game_ends_by_itself_when_its_editor_is_gone() {
    let mut desk = Desk::new("apart-orphan", TICKS);
    desk.move_the_start(STUCK, 0);
    let played = desk.start();
    let mut orphan = Command::new(std::env::current_exe().unwrap())
        .args([AS_THE_GAME, "--headless", "--ticks", "5", "--start", "main"])
        .args(["--until-input-ends", "--project"])
        .arg(&played)
        .stdin(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(500));
    assert!(orphan.try_wait().unwrap().is_none());
    drop(orphan.stdin.take());
    let last = Instant::now() + PATIENCE / 2;
    while orphan.try_wait().unwrap().is_none() {
        if Instant::now() > last {
            orphan.kill().unwrap();
            panic!("the game outlives its editor");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn a_game_in_the_view_opens_its_sound_only_when_the_editor_has_sound() {
    let mut desk = Desk::new("apart-sound", TICKS);
    let asked = || ASKED_FOR_SOUND.load(Ordering::Relaxed);
    let before = asked();
    desk.editor.app_mut().play_from(SEED).unwrap();
    assert_eq!(asked(), before);
    desk.key(Key::Escape, Modifiers::NONE);
    desk.editor.app_mut().play_with_sound();
    desk.editor.app_mut().play_from(SEED).unwrap();
    assert_eq!(asked(), before + 1);
}

fn the_editor_looks_at_the_second_process_without_being_asked() {
    let mut desk = Desk::new("apart-looks", NEVER_DONE);
    desk.move_the_start(SLOW, 0);
    desk.idle(12);
    let delay = |desk: &mut Desk| desk.editor.frame(Vec::new()).repaint_delay;
    assert!(delay(&mut desk) > LOOKED_AT_EVERY);
    desk.start();
    desk.idle(3);
    assert!(delay(&mut desk) <= LOOKED_AT_EVERY);
}

fn a_program_that_is_not_there_is_an_error_in_words() {
    let desk = Desk::new("apart-missing", TICKS);
    let game = LinkedGame::new::<Walker>(desk.folder.path());
    let game = game.with_program(&desk.folder.file("gone"));
    let mut editor = desk.editor.with_game(Some(game));
    let error = editor.app_mut().play_apart_from(1).unwrap_err();
    assert!(error.contains("gone cannot be started"), "{error}");
    assert!(editor.app().apart().is_none());
}

type Check = (&'static str, fn());

macro_rules! checks {
    ($($name:ident),+ $(,)?) => { [$((stringify!($name), $name as fn())),+] };
}

impl Desk {
    fn while_asked<T: Send>(&mut self, asks: impl FnOnce() -> T + Send) -> T {
        std::thread::scope(|scope| {
            let asking = scope.spawn(asks);
            let began = Instant::now();
            while !asking.is_finished() {
                assert!(began.elapsed() < PATIENCE, "the link hangs");
                self.idle(1);
                std::thread::sleep(Duration::from_millis(1));
            }
            asking.join().unwrap()
        })
    }

    fn press(&mut self, words: &str) {
        let texts = self.editor.texts();
        let button = texts.iter().rev().find(|text| text.text == words);
        self.click(button.unwrap().place.center());
        self.idle(2);
    }
}

fn an_agent_plays_a_level_that_is_not_shown_in_a_window_after_a_yes_and_stops_it() {
    let mut desk = Desk::new("apart-agent", NEVER_DONE);
    let attic = AssetPath::new("levels/attic.level.json").unwrap();
    std::fs::copy(
        desk.folder.file(cellar::LEVEL),
        desk.folder.file(attic.as_str()),
    )
    .unwrap();
    desk.project().read_again().unwrap();
    let app = desk.editor.app_mut();
    app.let_agents_ask_again_after(Duration::ZERO);
    app.link_agents();
    let Found::Linked(mut client) = Client::find(desk.folder.path()) else {
        panic!("the editor does not listen");
    };
    let nowhere = AssetPath::new("levels/no.level.json").unwrap();
    let nowhere = Question::PlayInWindow(Some(nowhere));
    let refused = desk.while_asked(|| client.ask_the_person(&nowhere, None));
    assert!(matches!(refused, Err(Failed::Refused(_))));
    let about = Question::PlayInWindow(Some(attic.clone()));
    for (number, button, answer) in [
        (1, "Not Now", Reply::No),
        (2, "Play", Reply::Yes("Play in its own window".to_string())),
    ] {
        let asked = desk.while_asked(|| client.ask_the_person(&about, None).unwrap());
        assert_eq!(asked, Reply::Waiting(number));
        desk.idle(12);
        desk.says("The agent wants to play the game in its own window:");
        desk.says(attic.as_str());
        assert!(!desk.is_apart());
        desk.press(button);
        let told = desk.while_asked(|| client.ask_the_person(&about, Some(number)).unwrap());
        assert_eq!(told, answer);
    }
    desk.idle(2);
    desk.says("The agent started levels/attic.level.json in its own window");
    assert_eq!(desk.project().file().as_str(), cellar::LEVEL);
    let apart = desk.editor.app().apart().unwrap();
    assert_eq!((apart.file(), apart.by()), (&attic, Author::Agent));
    let refused = desk.while_asked(|| client.ask_the_person(&about, None));
    assert!(matches!(refused, Err(Failed::Refused(_))), "{refused:?}");
    desk.wait_for_the_session();
    let looked = desk.while_asked(|| client.play(PlayOrder::Look).unwrap());
    assert!(looked.is_playing && looked.is_in_window);
    desk.while_asked(|| client.play(PlayOrder::Stop).unwrap());
    desk.wait_for_the_end();
    let ended = desk.while_asked(|| client.play(PlayOrder::Look).unwrap());
    assert!(!ended.is_playing && !ended.is_in_window && ended.broke.is_none());
    assert_eq!(ended.level.as_deref(), Some(attic.as_str()));
    assert!(
        desk.folder
            .file(&ended.kept.unwrap())
            .join(SESSION)
            .is_file()
    );
}

const CHECKS: [Check; 15] = checks![
    an_agent_plays_a_level_that_is_not_shown_in_a_window_after_a_yes_and_stops_it,
    the_second_process_gets_the_unsaved_level_and_returns_the_same_hash,
    keys_buttons_the_wheel_and_a_controller_in_the_view_give_the_same_hash_in_the_second_process,
    a_game_that_broke_in_the_view_breaks_again_when_replayed,
    a_game_that_broke_in_the_second_process_breaks_again_when_replayed,
    the_button_and_the_keys_play_apart_and_only_the_stop_button_ends_it,
    the_level_can_be_changed_meanwhile_and_only_one_game_runs,
    a_game_apart_goes_on_while_the_terminal_and_the_editor_are_used,
    a_game_that_breaks_says_why_and_the_editor_lives,
    a_game_that_never_returns_from_a_tick_is_ended_by_force,
    closing_the_editor_ends_the_game_and_keeps_what_was_played,
    a_stuck_game_ends_by_itself_when_its_editor_is_gone,
    a_game_in_the_view_opens_its_sound_only_when_the_editor_has_sound,
    the_editor_looks_at_the_second_process_without_being_asked,
    a_program_that_is_not_there_is_an_error_in_words,
];

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    if words.first().is_some_and(|word| word == AS_THE_GAME) {
        return tickora_editor::run::<Walker>(Path::new(""));
    }
    if words
        .iter()
        .any(|word| word == "--ignored" || word == "--list")
    {
        return ExitCode::SUCCESS;
    }
    let filter = words.iter().find(|word| !word.starts_with('-'));
    let mut passed = 0;
    let mut failed = 0;
    for (name, check) in CHECKS {
        if filter.is_some_and(|filter| !name.contains(filter.as_str())) {
            continue;
        }
        let is_good = std::panic::catch_unwind(check).is_ok();
        println!("test {name} ... {}", if is_good { "ok" } else { "FAILED" });
        *(if is_good { &mut passed } else { &mut failed }) += 1;
    }
    let result = if failed == 0 { "ok" } else { "FAILED" };
    println!("\ntest result: {result}. {passed} passed; {failed} failed; 0 ignored");
    ExitCode::from(u8::from(failed > 0))
}
