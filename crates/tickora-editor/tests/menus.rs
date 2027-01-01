#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "shared/hands.rs"]
#[allow(dead_code)]
mod hands;

use std::sync::LazyLock;

use common::Folder;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, ViewportCommand, vec2};
use hands::{Hands, target};
use tickora_editor::acts::{ACTS, Act, Needs, Part};
use tickora_editor::facts::{COMMIT, REPOSITORY, RUST, VERSION, libraries};
use tickora_editor::layout::Layout;
use tickora_editor::moves::MouseStyle;
use tickora_editor::orders::FolderFor;
use tickora_editor::panel::Panel;
use tickora_editor::settings::SettingsFile;
use tickora_editor::shades::Shade;
use tickora_editor::tools::Tool;
use tickora_link::{ManyDeletes, Rule};
use tickora_project::graph::GraphFile;
use tickora_project::{Hundredths, Kinds, Level, PARTICLE_PRESETS, Value};

const RIGGING: [&str; 4] = ["rope", "rail", "cart", "trolley"];
const STICK_AND_ZOOM: [&str; 2] = ["stick_area", "zoom_area"];
const HEAD: &str = "mesh-head";
const FLASK: &str = "mesh-flsk";
const LIGHT: &str = "point_light-cld4";
const RIGHT: PointerButton = PointerButton::Secondary;

static CELLAR: LazyLock<Folder> = LazyLock::new(|| {
    let folder = Folder::new("menus-cellar");
    cellar::write(folder.path()).unwrap();
    assert!(folder.file(cellar::LEVEL).exists());
    folder
});

fn hands() -> Hands {
    Hands::with(Some(CELLAR.path()), SettingsFile::default(), (1280, 960))
}

fn on_flask(hands: &Hands) -> Pos2 {
    hands.at([-60.0, 60.0, 12.0])
}

fn nothing(hands: &Hands) -> Pos2 {
    hands.sight().place.left_top() + vec2(20.0, 20.0)
}

fn paste(hands: &mut Hands, text: &str) {
    hands.does(vec![Event::Paste(text.to_string())]);
    hands.idle(4);
}

fn zero() -> [Hundredths; 3] {
    [Hundredths::ZERO; 3]
}

#[test]
fn a_right_click_opens_the_menu_and_a_drag_does_not() {
    let mut hands = hands();
    let at = on_flask(&hands);
    hands.right_click(at);
    assert!(hands.shows("Go To") && hands.shows("Rename"));
    hands.keep_picture("object-menu");
    assert_eq!(hands.selected(), Some(target(FLASK)));
    hands.key(Modifiers::NONE, Key::Escape);
    assert!(!hands.shows("Go To"));
    assert_eq!(
        hands.selected(),
        Some(target(FLASK)),
        "Escape only closed the menu"
    );

    let before = hands.camera();
    hands.moves(at);
    hands.button(at, RIGHT, true);
    hands.moves(at + vec2(2.0, 1.0));
    hands.button(at + vec2(2.0, 1.0), RIGHT, false);
    hands.idle(4);
    assert!(
        hands.shows("Go To"),
        "a tremor of two pixels kept the menu shut"
    );
    assert_eq!(hands.camera(), before, "a tremor turned the camera");
    hands.key(Modifiers::NONE, Key::Escape);

    hands.drag(&[RIGHT], at, vec2(40.0, 0.0));
    assert!(!hands.shows("Go To"), "a drag opened the menu");
    assert_ne!(hands.camera(), before);
    hands.moves(at);
    hands.button(at, RIGHT, true);
    hands.does(vec![Event::Key {
        key: Key::W,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    hands.idle(3);
    hands.button(at, RIGHT, false);
    hands.idle(4);
    assert!(!hands.shows("Go To"), "flying opened the menu");
}

#[test]
fn a_right_click_on_one_of_several_keeps_them_all() {
    let mut hands = hands();
    let ids = [HEAD, FLASK].map(|id| tickora_project::ObjectId::new(id).unwrap());
    hands.editor.app_mut().select_all(&ids);
    hands.idle(2);
    let at = on_flask(&hands);
    hands.right_click(at);
    hands.choose(&["Delete"]);
    assert_eq!(hands.steps(), ["Delete 2 objects"]);
}

#[test]
fn everything_in_the_menu_of_an_object_does_what_it_says() {
    let mut hands = hands();
    let count = hands.objects().len();
    let pick = |hands: &mut Hands, words: &[&str]| {
        hands.editor.app_mut().select(Some(target(HEAD)));
        hands.idle(2);
        let row = hands.row("Head").center();
        hands.right_click(row);
        hands.choose(words);
    };
    let before = hands.camera();
    pick(&mut hands, &["Go To"]);
    assert_ne!(hands.camera(), before);

    pick(&mut hands, &["Duplicate"]);
    assert_eq!(hands.objects().len(), count + 1);
    assert_ne!(hands.selected(), Some(target(HEAD)));
    hands.key(Modifiers::COMMAND, Key::Z);

    pick(&mut hands, &["Hide"]);
    let hidden = |hands: &Hands| {
        let id = hands.object(HEAD).id().clone();
        hands.app().project().unwrap().is_hidden(&id)
    };
    assert!(hidden(&hands));
    assert_eq!(hands.selected(), None);
    hands.key(Modifiers::COMMAND, Key::H);
    assert!(!hidden(&hands));

    pick(&mut hands, &["Rename"]);
    hands.writes("Skull");
    hands.key(Modifiers::NONE, Key::Enter);
    assert_eq!(hands.object(HEAD).name, "Skull");
    hands.key(Modifiers::COMMAND, Key::Z);
    assert_eq!(hands.object(HEAD).name, "Head");

    pick(&mut hands, &["Reset Turn and Size"]);
    let head = hands.object(HEAD);
    assert_eq!(head.turn, zero());
    let kinds = Kinds::engine();
    let scale = kinds.get("mesh").unwrap().setting("scale").unwrap();
    assert_eq!(head.get(&kinds, "scale"), scale.default.as_ref());
    hands.key(Modifiers::COMMAND, Key::Z);

    hands.editor.app_mut().tools_mut().place.step = 100.0;
    pick(&mut hands, &["Snap to Grid"]);
    for part in hands.object(HEAD).at {
        assert_eq!(part.to_f64() % 100.0, 0.0);
    }
    hands.key(Modifiers::COMMAND, Key::Z);

    pick(&mut hands, &["Drop to Floor"]);
    assert!(hands.steps().last().unwrap().contains("to the floor"));

    pick(&mut hands, &["Select All of This Kind"]);
    let meshes = hands.objects();
    let meshes = meshes.iter().filter(|object| object.kind() == "mesh");
    let level = hands.app().project().unwrap().level().unwrap();
    let selected = hands.app().selection().objects(level).count();
    assert_eq!(selected, meshes.count());
    assert_eq!(hands.selected(), Some(target(HEAD)), "the main one stays");

    pick(&mut hands, &["Select All with This Mesh"]);
    let level = hands.app().project().unwrap().level().unwrap();
    assert_eq!(hands.app().selection().objects(level).count(), 1);

    pick(&mut hands, &["Show in Content Browser"]);
    assert_eq!(hands.app().browser().folder(), "assets/meshes");
    let chosen = hands.app().browser().chosen();
    assert_eq!(chosen, Some("assets/meshes/creature_head.glb"));

    pick(&mut hands, &["Cut"]);
    assert_eq!(hands.objects().len(), count - 1);
    assert_eq!(hands.steps().last().unwrap(), "Cut Head");
    assert!(hands.editor.copied().unwrap().contains(HEAD));
}

#[test]
fn copy_and_paste_go_through_the_clipboard_as_text() {
    let mut hands = hands();
    let count = hands.objects().len();
    let ids = [HEAD, LIGHT].map(|id| tickora_project::ObjectId::new(id).unwrap());
    hands.editor.app_mut().select_all(&ids);
    hands.idle(2);
    hands.does(vec![Event::Copy]);
    let text = hands.editor.copied().unwrap().to_string();
    let read = Level::read(&Kinds::engine(), text.as_bytes()).unwrap();
    assert_eq!(read.objects().len(), 2);
    assert_eq!(hands.objects().len(), count);
    for time in 1..=2 {
        paste(&mut hands, &text);
        assert_eq!(hands.objects().len(), count + 2 * time);
    }
    assert_eq!(hands.steps(), ["Paste 2 objects"; 2]);
    let level = hands.app().project().unwrap().level().unwrap();
    let pasted: Vec<_> = hands.app().selection().objects(level).cloned().collect();
    let head = hands.object(HEAD);
    let copy = pasted.iter().find(|it| it.kind() == "mesh").unwrap();
    assert_eq!((copy.name.as_str(), copy.turn), ("Head 3", head.turn));
    let aside = copy.at[0].to_f64() - head.at[0].to_f64();
    assert_eq!(aside, 20.0, "each paste stands beside the last");

    paste(&mut hands, "a shopping list");
    assert!(hands.shows("The clipboard holds no objects of a level"));
    assert_eq!(hands.objects().len(), count + 4);
}

#[test]
fn paste_here_asks_for_the_clipboard_and_puts_it_where_the_click_was() {
    let mut hands = hands();
    hands.editor.app_mut().tools_mut().place.on = false;
    hands.editor.app_mut().select(Some(target(FLASK)));
    hands.idle(2);
    hands.does(vec![Event::Copy]);
    let text = hands.editor.copied().unwrap().to_string();
    let at = hands.at([-100.0, 0.0, 0.0]);
    hands.right_click(at);
    let place = hands.find("Paste Here").center();
    hands.moves(place);
    hands.button(place, PointerButton::Primary, true);
    let mut asked = Vec::new();
    asked.extend(hands.does(vec![Event::PointerButton {
        pos: place,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    }]));
    assert!(asked.contains(&ViewportCommand::RequestPaste));
    paste(&mut hands, &text);
    assert_eq!(hands.steps(), ["Paste Flask 2"]);
    let Some(tickora_editor::fields::Target::Object(id)) = hands.selected() else {
        panic!("nothing is selected");
    };
    let there = hands.object(id.as_str()).at.map(Hundredths::to_f64);
    assert!(
        (there[0] + 100.0).abs() < 3.0 && there[1].abs() < 3.0,
        "{there:?}"
    );
}

#[test]
fn the_ground_menu_adds_every_kind_that_games_play_where_the_click_was() {
    let mut hands = hands();
    let corner = nothing(&hands);
    hands.right_click(corner);
    for words in ["Add", "Paste Here", "Select All", "Lit", "Grid"] {
        assert!(hands.shows(words), "{words}");
    }
    hands.choose(&["Add"]);
    hands.keep_picture("ground-menu");
    assert!(hands.shows("Ropes and Carts"));
    assert!(hands.shows("Stick and Zoom"));
    for kind in Kinds::engine().iter() {
        let has_a_menu = [&PARTICLE_PRESETS[..], &RIGGING, &STICK_AND_ZOOM];
        if has_a_menu.concat().contains(&kind.name()) {
            continue;
        }
        let name = tickora_editor::fields::title(kind.name());
        assert_eq!(hands.shows(&name), kind.name() != "prefab", "{name}");
    }
    hands.key(Modifiers::NONE, Key::Escape);
    hands.key(Modifiers::NONE, Key::Escape);
    let floor = [-100.0, 0.0, 0.0];
    for (kind, words) in [
        ("area", vec!["Add", "Area"]),
        ("decal", vec!["Add", "Decal"]),
        ("start", vec!["Add", "Start"]),
        ("point_light", vec!["Add", "Point Light"]),
        ("spot_light", vec!["Add", "Spot Light"]),
        ("mesh", vec!["Add", "Mesh", "meshes/board.glb"]),
        ("creature", vec!["Add", "Creature"]),
        ("door", vec!["Add", "Door", "meshes/door_leaf.glb"]),
        ("exit", vec!["Add", "Exit"]),
        ("key", vec!["Add", "Key", "meshes/board.glb"]),
        ("lamp_oil", vec!["Add", "Lamp Oil", "meshes/board.glb"]),
        ("note", vec!["Add", "Note", "meshes/board.glb"]),
        ("sound", vec!["Add", "Sound", "audio/caught.wav"]),
        ("trigger", vec!["Add", "Trigger"]),
        ("echo_zone", vec!["Add", "Echo Zone"]),
        ("water", vec!["Add", "Water"]),
        ("stick_area", vec!["Add", "Stick and Zoom", "Stick Area"]),
        ("zoom_area", vec!["Add", "Stick and Zoom", "Zoom Area"]),
        ("rope", vec!["Add", "Ropes and Carts", "Rope"]),
        ("rail", vec!["Add", "Ropes and Carts", "Rail"]),
        ("cart", vec!["Add", "Ropes and Carts", "Cart"]),
        ("trolley", vec!["Add", "Ropes and Carts", "Trolley"]),
        ("dust", vec!["Add", "Particles", "Dust"]),
        ("embers", vec!["Add", "Particles", "Embers"]),
        ("hiding_spot", vec!["Add", "Hiding Spot"]),
        ("no_go_area", vec!["Add", "No Go Area"]),
        ("path_node", vec!["Add", "Path Node"]),
        ("ladder", vec!["Add", "Ladder"]),
        ("ledge", vec!["Add", "Ledge"]),
        ("lift", vec!["Add", "Lift", "meshes/board.glb"]),
        ("lever", vec!["Add", "Lever", "meshes/board.glb"]),
        ("wheel", vec!["Add", "Wheel", "meshes/board.glb"]),
        ("light_box", vec!["Add", "Light Box"]),
        ("box_shape", vec!["Add", "Box Shape"]),
        ("wedge_shape", vec!["Add", "Wedge Shape"]),
        ("stair_shape", vec!["Add", "Stair Shape"]),
        ("cylinder_shape", vec!["Add", "Cylinder Shape"]),
    ] {
        let mut hands = self::hands();
        hands.editor.app_mut().tools_mut().place.on = false;
        let count = hands.objects().len();
        let at = hands.at(floor);
        hands.right_click(at);
        hands.choose(&words);
        assert_eq!(hands.objects().len(), count + 1, "{kind}");
        let Some(tickora_editor::fields::Target::Object(id)) = hands.selected() else {
            panic!("the new {kind} is not selected");
        };
        let object = hands.object(id.as_str());
        assert_eq!(object.kind(), kind);
        let there = object.at.map(Hundredths::to_f64);
        assert!(
            (there[0] + 100.0).abs() < 8.0 && there[1].abs() < 8.0,
            "{kind} {there:?}"
        );
        assert!(hands.steps()[0].starts_with("Add "));
    }
}

#[test]
fn the_outliner_goes_to_an_object_and_has_eyes_and_the_same_menu() {
    let mut hands = hands();
    let before = hands.camera();
    let head = hands.row("Head").center();
    hands.double_click(head);
    assert_eq!(hands.selected(), Some(target(HEAD)));
    assert_ne!(hands.camera(), before);
    hands.right_click(head);
    assert!(hands.shows("Rename") && hands.shows("Show in Content Browser"));
    hands.key(Modifiers::NONE, Key::Escape);
    let row = hands.row("Head");
    let outliner = hands.app().view().place().unwrap().right();
    assert!(row.left() > outliner);
    let eyes: Vec<_> = hands
        .editor
        .texts()
        .into_iter()
        .filter(|text| text.text == egui_phosphor::regular::EYE)
        .collect();
    assert!(eyes.len() > 3);
    let eye = eyes
        .iter()
        .find(|eye| (eye.place.center().y - row.center().y).abs() < 4.0)
        .unwrap();
    let id = hands.object(HEAD).id().clone();
    hands.click(eye.place.center());
    assert!(hands.app().project().unwrap().is_hidden(&id));
    let view = hands.app().view().pictures();
    hands.click(eye.place.center());
    assert!(!hands.app().project().unwrap().is_hidden(&id));
    assert_eq!(hands.app().view().pictures(), view + 1);
    assert!(hands.steps().is_empty(), "hiding is not a step");
}

#[test]
fn the_version_opens_the_about_window_and_escape_closes_it() {
    let mut hands = hands();
    let version = format!("Tickora {VERSION}");
    hands.choose(&[version.as_str()]);
    assert!(hands.shows(&format!("Tickora Editor {VERSION}")));
    for (name, value) in tickora_editor::facts::Facts::new(Some(&hands::GRAPHICS)).lines() {
        assert!(name == "Version" || hands.shows(&value), "{name}: {value}");
        assert_ne!(value, "unknown", "{name}");
    }
    hands.keep_picture("about");
    assert!(hands.shows("Made by Felipe Carvajal, Br\u{f8}wn Marc\u{f3} Studios"));
    assert!(libraries().count() > 100);
    hands.choose(&["Copy for a Bug Report"]);
    let copied = hands.editor.copied().unwrap();
    for part in [VERSION, COMMIT, RUST] {
        assert!(copied.contains(part), "{part} is not in {copied}");
    }
    hands.choose(&["Repository"]);
    assert_eq!(hands.editor.visited(), Some(REPOSITORY));
    hands.key(Modifiers::NONE, Key::Escape);
    assert!(!hands.shows("Copy for a Bug Report") && !hands.shows("Copied"));
    hands.choose(&["Help", "About Tickora"]);
    assert!(hands.shows("Licences"));
    hands.choose(&["Close"]);
    assert!(!hands.shows("Licences"));
}

#[test]
fn switches_and_choices_in_a_menu_show_what_is_on() {
    let mut hands = hands();
    let corner = nothing(&hands);
    let grid = |hands: &Hands| hands.app().tools().grid;
    let before = grid(&hands);
    hands.right_click(corner);
    hands.choose(&["Grid"]);
    assert_ne!(grid(&hands), before);
    assert!(!hands.shows("Paste Here"), "the menu stayed open");
    hands.choose(&["View", "Unlit"]);
    assert_eq!(hands.app().tools().shade, Shade::Unlit);
    hands.choose(&["View"]);
    assert!(hands.shows("Creature Senses"));
    hands.keep_picture("view-menu");
    hands.choose(&["Turn"]);
    assert_eq!(hands.app().tools().tool, Tool::Turn);
}

#[test]
fn the_keys_window_has_every_key_and_mouse_move_of_the_tables() {
    let mut hands = Hands::with(None, SettingsFile::default(), (1000, 1300));
    hands.key(Modifiers::NONE, Key::F1);
    hands.keep_picture("keys");
    let context = egui::Context::default();
    for known in ACTS.iter().filter(|known| known.keys.is_some()) {
        let does = known.plain_name();
        assert!(hands.shows(does), "{does}");
        assert!(hands.shows(&known.keys_text(&context)), "{does}");
    }
    for one in MouseStyle::Unreal.moves() {
        assert!(hands.shows(&one.mouse()) && hands.shows(one.does()));
    }
    hands.key(Modifiers::NONE, Key::Escape);
    hands.choose(&[
        "Edit",
        "Preferences...",
        "Blender",
        "Close",
        "Help",
        "Keys and Mouse",
    ]);
    for one in MouseStyle::Blender.moves() {
        assert!(hands.shows(&one.mouse()), "{}", one.mouse());
    }
}

#[test]
fn every_key_of_the_table_does_its_act() {
    let answers = |act: Act, hands: &Hands| match act {
        Act::OpenProject => hands.app().wants_folder() == Some(FolderFor::OpenProject),
        Act::NewLevel => hands.shows("New Level"),
        Act::SaveAs => hands.shows("Save Level As"),
        Act::Preferences => hands.shows("Preferences"),
        Act::Keys => hands.shows("Keys and Mouse") || hands.shows("Fly forward"),
        Act::Rename => hands.app().is_open(Panel::Details),
        Act::Browse => hands.app().browser().chosen().is_some(),
        Act::SelectAll => {
            let level = hands.app().project().unwrap().level().unwrap();
            hands.app().selection().objects(level).count() == level.objects().len()
        }
        Act::SelectNothing => hands.selected().is_none(),
        Act::Hide => hands.app().project().unwrap().hides_something(),
        Act::ShowAll => !hands.app().project().unwrap().hides_something(),
        Act::Lit | Act::Unlit | Act::Wireframe | Act::LightOnly | Act::Cost => {
            hands.app().tools().shade.act() == act
        }
        Act::Icons => !hands.app().tools().icons,
        Act::Duplicate => hands.steps().last().is_some_and(|step| step == "Copy Head"),
        Act::Delete => hands
            .steps()
            .last()
            .is_some_and(|step| step == "Delete Head"),
        Act::SnapToGrid | Act::Drop => !hands.steps().is_empty() || !hands.shows("Ready"),
        _ => true,
    };
    for known in &ACTS {
        let clipboard = matches!(known.act, Act::Copy | Act::Cut | Act::Paste);
        let Some(keys) = known.keys.filter(|_| !clipboard) else {
            continue;
        };
        if matches!(known.act, Act::Save | Act::Undo | Act::Redo | Act::RedoToo)
            || known.part == Part::Play
        {
            continue;
        }
        let mut hands = hands();
        hands.editor.app_mut().select(Some(target(HEAD)));
        hands.idle(2);
        if known.act == Act::ShowAll {
            hands.key(Modifiers::NONE, Key::H);
        }
        hands.key(keys.modifiers, keys.logical_key);
        assert!(answers(known.act, &hands), "{}", known.name);
    }
}

#[test]
fn an_editor_without_a_project_greets_with_the_last_ones() {
    let folder = Folder::new("menus-greeting");
    let project = folder.file("Old Mine");
    cellar::write(&project).unwrap();
    let mut settings = SettingsFile::default();
    settings.remember(&folder.file("gone"));
    settings.remember(&project);
    let mut hands = Hands::with(None, settings, (1280, 720));
    hands.keep_picture("greeting");
    for words in ["New Project...", "Open Project...", "Recent projects"] {
        assert!(hands.shows(words), "{words}");
    }
    hands.choose(&["gone"]);
    let texts = hands.all_texts();
    assert!(texts.iter().any(|text| text.contains("cannot be opened")));
    hands.choose(&["Old Mine"]);
    assert_eq!(hands.app().project().unwrap().folder().root(), project);
    let titles = hands.app().settings().recent().to_vec();
    assert_eq!(titles[0], project);
}

#[test]
fn a_new_project_starts_with_the_horror_game_or_an_empty_room() {
    let folder = Folder::new("menus-new");
    for (start, shown) in [
        ("A small horror game", "levels/cellar.level.json"),
        ("An empty room", "levels/empty_room.level.json"),
    ] {
        let place = folder.file(if shown.contains("cellar") {
            "one"
        } else {
            "two"
        });
        std::fs::create_dir_all(&place).unwrap();
        let mut hands = Hands::with(None, SettingsFile::default(), (1280, 720));
        hands.choose(&["New Project...", "Folder..."]);
        assert_eq!(hands.app().wants_folder(), Some(FolderFor::NewProject));
        hands.editor.app_mut().take_folder(Some(place.clone()));
        hands.idle(4);
        hands.choose(&[start]);
        hands.keep_picture("new-project");
        hands.choose(&["Create"]);
        hands.idle(4);
        assert!(place.join("my-game/tickora.json").exists());
        assert!(place.join("my-game/src/main.rs").exists());
        let project = hands.app().project().unwrap();
        assert_eq!(project.file().as_str(), shown);
        let first = project.folder().about().first_level.as_ref().unwrap();
        assert_eq!(first.as_str(), "levels/cellar.level.json");
        assert!(!hands.objects().is_empty());
    }
}

#[test]
fn opening_another_project_asks_about_changes_first() {
    let folder = Folder::new("menus-switch");
    let place = folder.file("first");
    cellar::write(&place).unwrap();
    let mut hands = Hands::with(Some(&place), SettingsFile::default(), (1280, 720));
    hands.editor.app_mut().select(Some(target(HEAD)));
    hands.idle(2);
    hands.key(Modifiers::NONE, Key::Delete);
    let count = hands.objects().len();
    hands.key(Modifiers::COMMAND, Key::O);
    hands
        .editor
        .app_mut()
        .take_folder(Some(CELLAR.path().to_path_buf()));
    hands.idle(4);
    hands.choose(&["Stay"]);
    assert_eq!(hands.objects().len(), count, "the changes were thrown away");
    hands.key(Modifiers::COMMAND, Key::O);
    hands
        .editor
        .app_mut()
        .take_folder(Some(CELLAR.path().to_path_buf()));
    hands.idle(4);
    hands.choose(&["Save and Open"]);
    assert_eq!(hands.objects().len(), count + 1);
    let saved = std::fs::read_to_string(place.join(cellar::LEVEL)).unwrap();
    assert!(!saved.contains(HEAD));
}

#[test]
fn new_level_and_save_as_write_what_they_say() {
    let folder = Folder::new("menus-levels");
    cellar::write(folder.path()).unwrap();
    let script = cellar::LEVEL.replace(".level.json", ".rhai");
    std::fs::write(folder.file(&script), "fn f(me, who) {}").unwrap();
    let graph = r#"{"format": "tickora-graph 0", "functions": {}}"#;
    let own = cellar::LEVEL.replace(".level.json", ".graph.json");
    std::fs::write(folder.file(&own), graph).unwrap();
    let mut hands = Hands::with(Some(folder.path()), SettingsFile::default(), (1280, 720));
    let first = std::fs::read(folder.file(cellar::LEVEL)).unwrap();
    hands.editor.app_mut().select(Some(target(HEAD)));
    hands.idle(2);
    hands.key(Modifiers::NONE, Key::Delete);
    let count = hands.objects().len();
    hands.choose(&["File", "Save Level As..."]);
    hands.key(Modifiers::COMMAND, Key::A);
    hands.writes("Second Try");
    hands.key(Modifiers::NONE, Key::Enter);
    assert!(folder.file("levels/second_try.level.json").exists());
    let copy = std::fs::read_to_string(folder.file("levels/second_try.rhai")).unwrap();
    assert_eq!(copy, "fn f(me, who) {}");
    let copy = std::fs::read_to_string(folder.file("levels/second_try.graph.json")).unwrap();
    assert_eq!(copy, graph);
    assert_eq!(hands.objects().len(), count);
    assert_eq!(std::fs::read(folder.file(cellar::LEVEL)).unwrap(), first);

    hands.key(Modifiers::COMMAND, Key::N);
    hands.writes("Attic");
    hands.key(Modifiers::NONE, Key::Enter);
    assert_eq!(hands.objects().len(), 0);
    assert!(!folder.file("levels/attic.level.json").exists());
    let written = |hands: &Hands| {
        let level = hands.app().project().unwrap().level().unwrap();
        level
            .world()
            .written()
            .map(|(name, _)| name.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(written(&hands), ["pushes_things"]);
    hands.key(Modifiers::COMMAND, Key::N);
    hands.writes("attic");
    hands.key(Modifiers::NONE, Key::Enter);
    assert!(hands.shows("New Level"), "the same file was made twice");
    hands.key(Modifiers::NONE, Key::Escape);
    hands.key(Modifiers::COMMAND, Key::Z);
    assert!(!hands.objects().is_empty(), "after undo no level is shown");
}

#[test]
fn save_as_copies_the_graph_of_the_level() {
    let drawn = r#"{"format": "tickora-graph 0", "functions": {"f": {"boxes": {"wait-h6xs": {"wait": 1.5}}, "wires": {"start": "wait-h6xs"}}}}"#;
    let written = |text: &str| GraphFile::read(text).unwrap().0.write();
    let folder = Folder::new("menus-graph");
    cellar::write(folder.path()).unwrap();
    let graph = folder.file(&cellar::LEVEL.replace(".level.json", ".graph.json"));
    std::fs::write(&graph, written(drawn)).unwrap();
    let mut hands = Hands::with(Some(folder.path()), SettingsFile::default(), (1280, 720));
    hands.choose(&["File", "Save Level As..."]);
    hands.key(Modifiers::COMMAND, Key::A);
    hands.writes("Second Try");
    hands.key(Modifiers::NONE, Key::Enter);
    assert!(folder.file("levels/second_try.level.json").exists());
    let copy = std::fs::read_to_string(folder.file("levels/second_try.graph.json")).unwrap();
    assert_eq!(written(&copy), written(drawn));
    assert_eq!(std::fs::read_to_string(&graph).unwrap(), written(drawn));
}

#[test]
fn save_as_never_writes_over_a_script_that_is_already_there() {
    let folder = Folder::new("menus-orphan");
    cellar::write(folder.path()).unwrap();
    let own = folder.file(&cellar::LEVEL.replace(".level.json", ".rhai"));
    let orphan = folder.file("levels/attic.rhai");
    std::fs::write(&orphan, "fn mine(me, who) {}").unwrap();
    for with_a_script in [false, true] {
        if with_a_script {
            std::fs::write(&own, "fn f(me, who) {}").unwrap();
        }
        let mut hands = Hands::with(Some(folder.path()), SettingsFile::default(), (1280, 720));
        hands.choose(&["File", "Save Level As..."]);
        hands.key(Modifiers::COMMAND, Key::A);
        hands.writes("Attic");
        hands.key(Modifiers::NONE, Key::Enter);
        assert!(hands.shows("Save Level As"), "the window closed");
        let texts = hands.all_texts();
        let told = texts
            .iter()
            .any(|it| it.contains("levels/attic.rhai is already there"));
        assert!(told, "{texts:?}");
        assert!(hands.steps().is_empty());
        assert!(!folder.file("levels/attic.level.json").exists());
        let kept = std::fs::read_to_string(&orphan).unwrap();
        assert_eq!(kept, "fn mine(me, who) {}");
    }
}

#[test]
fn an_added_object_keeps_the_text_its_kind_brings() {
    let folder = Folder::new("menus-text");
    cellar::write(folder.path()).unwrap();
    std::fs::create_dir_all(folder.file("kinds")).unwrap();
    for (name, set) in [
        ("letter", r#", "text": ["Hush.", "Go."]"#),
        ("blank_sheet", ""),
    ] {
        let text = format!(
            r#"{{"format": "tickora-kind 0", "name": "{name}", "from": "note", "set": {{"model": "meshes/flask.glb"{set}}}}}"#
        );
        std::fs::write(folder.file(&format!("kinds/{name}.kind.json")), text).unwrap();
    }
    let empty = Some(Value::Lines(Vec::new()));
    for (words, text) in [("Letter", None), ("Blank Sheet", empty)] {
        let mut hands = Hands::with(Some(folder.path()), SettingsFile::default(), (1280, 720));
        let at = hands.at([-100.0, 0.0, 0.0]);
        hands.right_click(at);
        hands.choose(&["Add", words]);
        let Some(tickora_editor::fields::Target::Object(id)) = hands.selected() else {
            panic!("the new {words} is not selected");
        };
        let object = hands.object(id.as_str());
        let written = object
            .settings()
            .written()
            .find(|(name, _)| *name == "text");
        assert_eq!(written.map(|(_, value)| value), text.as_ref(), "{words}");
    }
}

#[test]
fn nothing_that_can_be_clicked_is_without_a_word_about_it() {
    for known in &ACTS {
        assert!(!known.about.is_empty(), "{}", known.name);
    }
    let mut hands = hands();
    for menu in ["File", "Edit", "View", "Add", "Window", "Help"] {
        hands.choose(&[menu]);
        let texts = hands.all_texts();
        assert!(
            !texts.iter().any(|text| text.contains("Not built")),
            "{menu}"
        );
        hands.key(Modifiers::NONE, Key::Escape);
    }
    assert_eq!(hands.app().layout(), Layout::default());
    let without = Hands::with(None, SettingsFile::default(), (1280, 720));
    let free = ACTS.iter().filter(|known| known.needs == Needs::Nothing);
    assert_eq!(free.count(), 6);
    assert!(without.shows("No level is open"));
}

#[test]
fn preferences_say_what_an_agent_may_do_with_many_objects_and_keep_it() {
    let folder = Folder::new("menus-agent-deletes");
    let file = folder.file("editor-settings.json");
    let mut hands = Hands::with(None, SettingsFile::open(&file), (1280, 1000));
    hands.choose(&["Edit", "Preferences..."]);
    assert!(hands.shows("Many is more than") && hands.shows("50"));
    hands.keep_picture("preferences");
    hands.choose(&["Deny"]);
    let kept = SettingsFile::open(&file).get().agent_deletes;
    assert_eq!((kept.rule, kept.above), (Rule::Deny, 50));
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, format!("\u{feff}{text}")).unwrap();
    let marked = SettingsFile::open(&file);
    assert_eq!(marked.problem(), None);
    assert_eq!(marked.get().agent_deletes, kept);
    std::fs::write(&file, r#"{"format": "tickora-editor-settings 0"}"#).unwrap();
    let old = SettingsFile::open(&file);
    assert_eq!(old.problem(), None);
    assert_eq!(old.get().agent_deletes, ManyDeletes::default());
}
