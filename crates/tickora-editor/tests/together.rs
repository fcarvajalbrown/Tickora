#[path = "../examples/shared/cellar.rs"]
mod cellar;
#[allow(dead_code)]
mod common;
#[path = "shared/hands.rs"]
#[allow(dead_code)]
mod hands;
#[path = "common/walker.rs"]
#[allow(dead_code)]
mod walker;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::Folder;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use hands::{Hands, target};
use tickora_app::session;
use tickora_core::path::AssetPath;
use tickora_editor::game::LinkedGame;
use tickora_editor::moves::MouseStyle;
use tickora_editor::panel::Panel;
use tickora_editor::play::SESSION;
use tickora_editor::settings::SettingsFile;
use tickora_editor::terminal::Terminals;
use tickora_editor::terminal::shells::{Shell, Shells, local};
use tickora_project::{Author, Command, Edit, Field};
use walker::{Does, Walker};

const SIZE: (u32, u32) = (1600, 900);
const HEAD: &str = "mesh-head";
const PATIENCE: Duration = Duration::from_secs(60);
const LONG_ENOUGH_TO_ARRIVE: Duration = Duration::from_millis(700);
const LONG_PROGRAM: &str = if cfg!(windows) {
    "ping -n 500 127.0.0.1\r"
} else {
    "sleep 500\r"
};
const MENUS_END: f32 = 24.0;
const FEWEST_COLUMNS: usize = 48;

fn plain_shell() -> Shell {
    local()
        .into_iter()
        .find(|shell| ["Command Prompt", "bash", "sh"].contains(&shell.name.as_str()))
        .expect("every system has a plain shell")
}

fn room(name: &str) -> (Folder, Hands) {
    let folder = Folder::new(name);
    cellar::write(folder.path()).unwrap();
    let mut hands = Hands::with(Some(folder.path()), SettingsFile::default(), SIZE);
    let game = LinkedGame::new::<Walker>(folder.path());
    hands.editor = hands.editor.with_game(Some(game));
    hands.idle(2);
    (folder, hands)
}

fn until(hands: &mut Hands, what: &str, is_so: impl Fn(&Hands) -> bool) {
    let start = Instant::now();
    while !is_so(hands) {
        let shown = terminal_text(hands);
        assert!(start.elapsed() < PATIENCE, "it never came: {what}\n{shown}");
        std::thread::sleep(Duration::from_millis(15));
        hands.idle(1);
    }
}

fn with_a_terminal(hands: &mut Hands) {
    let shells = Shells::of(vec![plain_shell()]);
    let terminals = Terminals::with_shells(shells);
    hands.editor.app_mut().use_terminals(terminals);
    until(hands, "a prompt", |hands| {
        !terminal_text(hands).trim().is_empty()
    });
}

fn terminal_text(hands: &Hands) -> String {
    let current = hands.app().terminals().current();
    current.map_or_else(String::new, |tab| tab.screen().text())
}

fn terminal_holds(hands: &Hands, words: &str) -> bool {
    terminal_text(hands).replace('\n', "").contains(words)
}

fn send(hands: &Hands, line: &str) {
    let tab = hands.app().terminals().current().unwrap();
    tab.session().unwrap().write(line.as_bytes().to_vec());
}

fn wait_for_what_may_arrive(hands: &mut Hands) {
    std::thread::sleep(LONG_ENOUGH_TO_ARRIVE);
    hands.idle(4);
}

fn in_the_terminal() -> Pos2 {
    pos2(SIZE.0 as f32 * 0.68, SIZE.1 as f32 * 0.5)
}

fn start(hands: &mut Hands) -> PathBuf {
    hands.editor.app_mut().play_from(7).unwrap();
    hands.idle(2);
    hands.app().play().unwrap().folder().to_path_buf()
}

fn in_the_game(hands: &Hands) -> Pos2 {
    hands.app().play().unwrap().place().unwrap().center()
}

fn has_the_keyboard(hands: &Hands) -> bool {
    hands.app().play().unwrap().has_the_keyboard()
}

fn types_after_escape(hands: &mut Hands) {
    hands.does(vec![Event::Text("qqq".to_string())]);
    until(hands, "what is typed after Escape", |hands| {
        terminal_holds(hands, "qq")
    });
}

fn terminal_is_attached(hands: &mut Hands) -> bool {
    let before = terminal_text(hands);
    hands.does(vec![Event::Text("z".to_string())]);
    wait_for_what_may_arrive(hands);
    terminal_text(hands) != before
}

fn ticks(hands: &Hands) -> u64 {
    hands.app().play().unwrap().ticks()
}

fn says(hands: &Hands, words: &str) -> bool {
    hands.all_texts().iter().any(|text| text.contains(words))
}

fn types(hands: &mut Hands, key: Key, letter: &str) {
    for pressed in [true, false] {
        let mut events = vec![Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }];
        if pressed {
            events.push(Event::Text(letter.to_string()));
        }
        hands.does(events);
    }
}

fn played(folder: &Path) -> Vec<Does> {
    let (log, _) = session::load::<Does>(&folder.join(SESSION)).unwrap();
    log.events().iter().map(|event| event.input).collect()
}

fn icon(hands: &Hands, sign: &str) -> Rect {
    let texts = hands.editor.texts();
    let found = texts.iter().find(|text| text.text == sign);
    found.unwrap_or_else(|| panic!("no icon {sign:?}")).place
}

fn runs_a_long_program(hands: &mut Hands) -> Vec<u32> {
    send(hands, LONG_PROGRAM);
    until(hands, "the program", |hands| {
        hands.app().terminals().is_busy()
    });
    let tab = hands.app().terminals().current().unwrap();
    let processes = tab.session().unwrap().processes();
    assert!(!processes.is_empty());
    assert!(processes.iter().all(|process| is_alive(*process)));
    processes
}

#[cfg(windows)]
fn is_alive(process: u32) -> bool {
    use std::os::windows::process::CommandExt;

    const WITHOUT_A_WINDOW: u32 = 0x0800_0000;
    let told = std::process::Command::new("tasklist.exe")
        .args(["/NH", "/FO", "CSV", "/FI", &format!("PID eq {process}")])
        .creation_flags(WITHOUT_A_WINDOW)
        .output()
        .unwrap();
    String::from_utf8_lossy(&told.stdout).contains(&format!("\"{process}\""))
}

#[cfg(not(windows))]
fn is_alive(process: u32) -> bool {
    let state = std::fs::read_to_string(format!("/proc/{process}/stat"));
    state.is_ok_and(|state| !state.contains(") Z"))
}

fn assert_gone(processes: &[u32]) {
    let start = Instant::now();
    loop {
        let left: Vec<u32> = processes
            .iter()
            .copied()
            .filter(|process| is_alive(*process))
            .collect();
        if left.is_empty() {
            return;
        }
        assert!(start.elapsed() < PATIENCE, "{left:?} still run");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn a_key_goes_to_the_terminal_or_to_the_game_and_never_to_both() {
    let (_folder, mut hands) = room("together-keys");
    with_a_terminal(&mut hands);
    let folder = start(&mut hands);

    hands.click(in_the_terminal());
    assert!(!has_the_keyboard(&hands));
    for _ in 0..4 {
        types(&mut hands, Key::W, "w");
    }
    until(&mut hands, "what was typed", |hands| {
        terminal_holds(hands, "wwww")
    });
    hands.key(Modifiers::NONE, Key::Escape);
    assert!(
        hands.app().play().is_some(),
        "the terminal's key stopped it"
    );
    types_after_escape(&mut hands);

    let at = in_the_game(&hands);
    hands.click(at);
    assert!(has_the_keyboard(&hands));
    let before = terminal_text(&hands);
    types(&mut hands, Key::W, "w");
    hands.key(Modifiers::CTRL, Key::Backtick);
    hands.key(Modifiers::CTRL.plus(Modifiers::SHIFT), Key::Backtick);
    wait_for_what_may_arrive(&mut hands);
    assert_eq!(terminal_text(&hands), before);
    assert!(hands.app().is_open(Panel::Terminal));
    assert_eq!(hands.app().terminals().tabs().len(), 1);
    assert!(has_the_keyboard(&hands));

    hands.key(Modifiers::SHIFT, Key::F1);
    hands.click(in_the_terminal());
    assert!(!has_the_keyboard(&hands));
    assert!(terminal_is_attached(&mut hands));
    drop(hands);
    assert_eq!(played(&folder), [Does::Walk(1), Does::Walk(0)]);
}

#[test]
fn a_question_holds_the_game_and_the_editor_works_while_it_plays() {
    let (folder, mut hands) = room("together-editor");
    start(&mut hands);
    let first = hands.app().project().unwrap().file().clone();
    let at = in_the_game(&hands);
    hands.click(at);
    hands.key(Modifiers::SHIFT, Key::F1);
    let before = ticks(&hands);
    hands.idle(4);
    assert!(ticks(&hands) > before);

    hands.key(Modifiers::COMMAND, Key::N);
    let before = ticks(&hands);
    hands.writes("Attic");
    hands.idle(20);
    assert!(hands.shows("New Level"));
    assert_eq!(ticks(&hands), before, "the game went on behind a question");
    hands.key(Modifiers::NONE, Key::Enter);
    let attic = AssetPath::new("levels/attic.level.json").unwrap();
    assert_eq!(*hands.app().project().unwrap().file(), attic);
    assert_eq!(*hands.app().play().unwrap().file(), first);
    assert!(says(&hands, "attic.level.json is new"));
    assert!(says(&hands, &format!("Playing {first}")));

    hands.key(Modifiers::COMMAND, Key::Z);
    assert_eq!(*hands.app().project().unwrap().file(), first);
    assert!(says(&hands, "Undone: New level Attic. Playing"));
    let before = ticks(&hands);
    let at = in_the_game(&hands);
    hands.click(at);
    hands.idle(4);
    assert!(ticks(&hands) > before, "a click did not let it go on");
    hands.key(Modifiers::SHIFT, Key::F1);

    let other = Folder::new("together-other");
    cellar::write(other.path()).unwrap();
    hands.key(Modifiers::COMMAND, Key::O);
    let chosen = Some(other.path().to_path_buf());
    hands.editor.app_mut().take_folder(chosen);
    hands.idle(4);
    let project = hands.app().project().unwrap();
    assert_eq!(project.folder().root(), other.path());
    assert!(hands.app().play().is_none());
    let error = hands.editor.app_mut().play_from(1).unwrap_err();
    assert!(error.contains("can only play Walker"), "{error}");
    drop(folder);
}

#[test]
fn a_right_click_while_a_game_plays_goes_where_it_was_made() {
    let (_folder, mut hands) = room("together-right");
    with_a_terminal(&mut hands);
    start(&mut hands);
    let ours = |hands: &Hands| hands.shows("Rename") || hands.shows("Paste Here");
    let game = in_the_game(&hands);
    hands.right_click(game);
    assert!(!ours(&hands) && !has_the_keyboard(&hands));
    hands.click(game);
    hands.right_click(game);
    assert!(!ours(&hands) && has_the_keyboard(&hands));

    hands.key(Modifiers::SHIFT, Key::F1);
    hands.right_click(in_the_terminal());
    assert!(!has_the_keyboard(&hands));
    assert!(hands.shows("Clear") && !ours(&hands));
    hands.key(Modifiers::NONE, Key::Escape);

    hands.click(game);
    hands.key(Modifiers::SHIFT, Key::F1);
    let head = hands.row("Head").center();
    hands.right_click(head);
    assert!(hands.shows("Rename"));
    assert!(!has_the_keyboard(&hands));
    assert_eq!(hands.selected(), Some(target(HEAD)));
    assert!(hands.app().play().is_some());
    hands.choose(&["Delete"]);
    assert_eq!(hands.steps(), ["Delete Head"]);
    assert!(says(&hands, "Delete Head. Playing"));
}

#[test]
fn the_choice_of_the_mouse_is_kept_over_levels_and_projects() {
    let (folder, mut hands) = room("together-mouse");
    let first = hands.app().project().unwrap().file().clone();
    hands.choose(&["Edit", "Mouse", MouseStyle::Blender.name()]);
    assert_eq!(hands.app().tools().mouse, MouseStyle::Blender);
    hands.key(Modifiers::COMMAND, Key::N);
    hands.writes("Attic");
    hands.key(Modifiers::NONE, Key::Enter);
    assert_eq!(hands.app().tools().mouse, MouseStyle::Blender);
    hands.editor.app_mut().show_level(&first);
    hands.idle(4);
    assert_eq!(hands.app().tools().mouse, MouseStyle::Blender);
    let before = hands.camera();
    let middle = hands.sight().place.center();
    hands.drag(&[PointerButton::Middle], middle, vec2(60.0, 0.0));
    let turned = hands.camera();
    assert_ne!(turned.rotation, before.rotation, "Blender's middle turns");
    drop(folder);
}

#[test]
fn hidden_objects_are_drawn_hidden_after_another_level_and_back() {
    let (_folder, mut hands) = room("together-hidden");
    let first = hands.app().project().unwrap().file().clone();
    let everything = hands.editor.picture().unwrap();
    let id = hands.object(HEAD).id().clone();
    hands.editor.app_mut().select(Some(target(HEAD)));
    hands.idle(2);
    hands.key(Modifiers::NONE, Key::H);
    let place = hands.app().view().place().unwrap();
    let hidden = hands.editor.picture().unwrap();
    hands.key(Modifiers::COMMAND, Key::N);
    hands.writes("Attic");
    hands.key(Modifiers::NONE, Key::Enter);
    let project = hands.app().project().unwrap();
    assert!(!project.is_hidden(&id) && !project.hides_something());
    hands.editor.app_mut().show_level(&first);
    hands.idle(4);
    assert!(hands.app().project().unwrap().is_hidden(&id));
    let back = hands.editor.picture().unwrap();
    let inside = |y: u32| (place.left() as u32..place.right() as u32).map(move |x| (x, y));
    let differs = |one: &tickora_render::image::Image, other: &tickora_render::image::Image| {
        let pixels = (place.top() as u32..place.bottom() as u32).flat_map(inside);
        pixels
            .filter(|(x, y)| one.pixel(*x, *y) != other.pixel(*x, *y))
            .count()
    };
    assert!(differs(&everything, &hidden) > 100);
    assert_eq!(differs(&hidden, &back), 0);
    hands.key(Modifiers::COMMAND, Key::H);
    assert!(!hands.app().project().unwrap().hides_something());
}

#[test]
fn undo_leaves_hidden_objects_hidden_and_the_words_say_so() {
    let (_folder, mut hands) = room("together-undo-hide");
    let id = hands.object(HEAD).id().clone();
    hands.editor.app_mut().select(Some(target(HEAD)));
    hands.idle(2);
    hands.key(Modifiers::NONE, Key::H);
    hands.key(Modifiers::COMMAND, Key::Z);
    assert!(hands.app().project().unwrap().is_hidden(&id));
    let about = tickora_editor::acts::Act::Hide.known().about;
    assert!(about.contains("Undo does not bring it back"), "{about}");
    let flask = hands.row("Flask");
    let texts = hands.editor.texts();
    let eye = texts.iter().find(|text| {
        text.text == egui_phosphor::regular::EYE
            && (text.place.center().y - flask.center().y).abs() < 4.0
    });
    let eye = eye.unwrap().place.center();
    hands.moves(eye);
    hands.idle(60);
    assert!(says(&hands, "Undo does not bring it back"));
}

#[test]
fn a_terminal_ends_with_its_project_and_asks_when_a_program_runs() {
    let (_folder, mut hands) = room("together-project");
    with_a_terminal(&mut hands);
    let processes = runs_a_long_program(&mut hands);
    let other = Folder::new("together-next");
    cellar::write(other.path()).unwrap();
    let wish = |hands: &mut Hands, answer: &str| {
        hands.key(Modifiers::COMMAND, Key::O);
        let chosen = Some(other.path().to_path_buf());
        hands.editor.app_mut().take_folder(chosen);
        hands.idle(4);
        assert!(says(hands, "A program still runs in the terminal"));
        hands.choose(&[answer]);
    };
    wish(&mut hands, "Stay");
    assert!(processes.iter().all(|process| is_alive(*process)));
    assert_ne!(hands.app().project().unwrap().folder().root(), other.path());
    wish(&mut hands, "Open");
    assert_eq!(hands.app().project().unwrap().folder().root(), other.path());
    assert_gone(&processes);
    let name = other.path().file_name().unwrap().to_string_lossy();
    let name = name.into_owned();
    send_where(&mut hands);
    until(&mut hands, "a shell in the new project", |hands| {
        terminal_holds(hands, &name)
    });
    let next = runs_a_long_program(&mut hands);
    drop(hands);
    assert_gone(&next);
}

fn send_where(hands: &mut Hands) {
    until(hands, "a new prompt", |hands| {
        !terminal_text(hands).trim().is_empty()
    });
    send(hands, if cfg!(windows) { "cd\r" } else { "pwd\r" });
}

#[test]
fn the_usual_layout_has_the_terminal_beside_the_view_in_both_sizes() {
    for (width, height) in [(1920, 1080), (1280, 720)] {
        let (_folder, mut hands) = room("together-layout");
        hands.editor.resize((width, height));
        with_a_terminal(&mut hands);
        hands.idle(4);
        let view = hands.app().view().place().unwrap();
        let tab = |panel: Panel| {
            let texts = hands.editor.texts().into_iter();
            let tabs =
                texts.filter(|text| text.text == panel.name() && text.place.top() > MENUS_END);
            let tops = tabs.map(|text| text.place);
            tops.min_by(|one, other| one.top().total_cmp(&other.top()))
                .unwrap_or_else(|| panic!("no {} at {width}", panel.name()))
        };
        let terminal = tab(Panel::Terminal);
        let outliner = tab(Panel::Outliner);
        assert!(terminal.left() > view.right(), "{width}: {terminal:?}");
        assert!(terminal.right() < outliner.left(), "{width}");
        let height_apart = terminal.center().y - tab(Panel::Viewport).center().y;
        assert!(height_apart.abs() < 3.0, "{width}: {height_apart}");
        assert!(tab(Panel::ContentBrowser).top() > view.bottom());
        assert!(tab(Panel::Details).top() > outliner.bottom());
        let screen = hands.app().terminals().current().unwrap().screen();
        assert!(screen.columns >= FEWEST_COLUMNS, "{}", screen.columns);
        let beside = outliner.left() - terminal.left();
        assert!(view.width() > beside * 1.25, "{width}: {view:?} {beside}");
        assert!(view.height() > height as f32 * 0.5, "{width}: {view:?}");
        start(&mut hands);
        let game = hands.app().play().unwrap().place().unwrap();
        assert_eq!(game, view, "the game takes the place of the view");
    }
}

#[test]
fn play_opens_the_viewport_when_it_is_closed_or_behind() {
    let (_folder, mut hands) = room("together-forward");
    hands.editor.app_mut().close(Panel::Viewport);
    hands.idle(4);
    let play = icon(&hands, egui_phosphor::regular::PLAY).center();
    hands.click(play);
    assert!(hands.app().is_open(Panel::Viewport));
    assert!(hands.app().play().unwrap().place().is_some());
    assert!(ticks(&hands) > 0);
}

#[test]
fn what_the_view_shows_cannot_be_switched_while_a_game_fills_it() {
    let (_folder, mut hands) = room("together-switches");
    let first = hands.app().project().unwrap().file().clone();
    hands.editor.app_mut().show_level(&first);
    hands.idle(1);
    assert!(says(&hands, "Opened levels/"));
    start(&mut hands);
    assert!(!says(&hands, "Opened levels/"), "old words beside the game");
    let before = *hands.app().tools();
    let try_all = |hands: &mut Hands| {
        for sign in [
            egui_phosphor::regular::SUN,
            egui_phosphor::regular::GRID_FOUR,
            egui_phosphor::regular::MAP_PIN,
        ] {
            let at = icon(hands, sign).center();
            hands.click(at);
        }
    };
    try_all(&mut hands);
    hands.key(Modifiers::NONE, Key::G);
    hands.key(Modifiers::ALT, Key::Num3);
    assert_eq!(*hands.app().tools(), before);
    let at = icon(&hands, egui_phosphor::regular::GRID_FOUR).center();
    hands.moves(at);
    hands.idle(60);
    assert!(says(&hands, "The game fills the view"));
    hands.key(Modifiers::NONE, Key::Escape);
    assert!(hands.app().play().is_none());
    try_all(&mut hands);
    let after = *hands.app().tools();
    assert_eq!(
        after.shade, before.shade,
        "a click only opens the list of views"
    );
    assert_ne!(after.grid, before.grid);
    assert_ne!(after.icons, before.icons);
}

#[test]
fn a_long_name_in_the_outliner_ends_before_its_type() {
    let (_folder, mut hands) = room("together-names");
    let gap = 4.0;
    for letters in 10..60 {
        let name = "Wi".repeat(letters);
        let file = hands.app().project().unwrap().file().clone();
        let id = hands.object(HEAD).id().clone();
        let edit = Edit::Change(id, Field::Name(name.clone()));
        let command = Command::new(&file, edit);
        let project = hands.editor.app_mut().project_mut().unwrap();
        project.run(Author::Person, "Name", vec![command]).unwrap();
        hands.idle(3);
        let texts = hands.editor.texts();
        let side = hands.app().view().place().unwrap().right();
        let row = texts
            .iter()
            .find(|text| text.text == name && text.place.left() > side);
        let row = row.expect("the name is in the list").place;
        let kind = texts.iter().find(|text| {
            text.place.left() > row.left()
                && text.text == "Mesh"
                && (text.place.center().y - row.center().y).abs() < 4.0
        });
        let kind = kind.expect("its type is beside it").place;
        assert!(
            row.right() + gap <= kind.left(),
            "{letters}: {row:?} {kind:?}"
        );
    }
}
