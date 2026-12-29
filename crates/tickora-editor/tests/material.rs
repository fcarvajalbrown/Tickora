#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "shared/hands.rs"]
#[allow(dead_code)]
mod hands;

use common::Folder;
use egui::{Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use hands::{Hands, target};
use tickora_core::path::AssetPath;
use tickora_editor::panel::Panel;
use tickora_editor::settings::SettingsFile;
use tickora_project::{Object, Value};
use tickora_render::Image;

const SIZE: (u32, u32) = (1600, 1200);
const FOLDER: &str = "assets/materials";
const ROCK: &str = "assets/materials/rock.material.json";
const WALL: &str = "mesh-wal1";
const ON_THE_WALL: [f64; 3] = [195.0, -60.0, 150.0];
const FRAMES_IN_A_SECOND: usize = 12;
const WRITTEN: &str = "{\n    \"format\": \"tickora-material\",\n    \"version\": 0,\n    \"mine\": { \"keep\": [1, 2] },\n    \"rough\": 0.5,\n    \"color\": [1.0, 1.0,\n        1.0]\n}\n";

fn room(name: &str, rock: Option<&str>) -> (Folder, Hands) {
    let folder = Folder::new(name);
    cellar::write(folder.path()).unwrap();
    std::fs::remove_dir_all(folder.file(FOLDER)).unwrap();
    std::fs::create_dir_all(folder.file(FOLDER)).unwrap();
    if let Some(rock) = rock {
        std::fs::write(folder.file(ROCK), rock).unwrap();
    }
    let hands = Hands::with(Some(folder.path()), SettingsFile::default(), SIZE);
    (folder, hands)
}

fn text(hands: &Hands, file: &str) -> Option<String> {
    let project = hands.app().project().unwrap().project();
    let file = AssetPath::new(file).unwrap();
    project.text(&file).map(str::to_string)
}

fn open_rock(hands: &mut Hands) {
    hands.editor.app_mut().browser_mut().go_to(FOLDER);
    hands.idle(4);
    let tile = hands.find("rock").center();
    hands.click(tile);
    assert!(hands.app().is_open(Panel::Material));
    assert_eq!(hands.app().material().file().unwrap().as_str(), ROCK);
}

fn part(picture: &Image, place: Rect) -> Vec<[u8; 4]> {
    let inside = place.shrink(2.0);
    let rows = inside.top() as u32..inside.bottom() as u32;
    let columns = inside.left() as u32..inside.right() as u32;
    rows.flat_map(|y| columns.clone().map(move |x| (x, y)))
        .map(|(x, y)| picture.pixel(x, y))
        .collect()
}

fn differs_by(one: &[[u8; 4]], other: &[[u8; 4]]) -> f64 {
    assert_eq!(one.len(), other.len());
    let parts = one.iter().flatten().zip(other.iter().flatten());
    let sum: u64 = parts
        .map(|(one, other)| u64::from(one.abs_diff(*other)))
        .sum();
    sum as f64 / (one.len() * 3) as f64
}

struct Looks {
    level: Vec<[u8; 4]>,
    small: Vec<[u8; 4]>,
}

fn looks(hands: &Hands) -> Looks {
    let picture = hands.editor.picture().unwrap();
    let level = hands.app().view().place().unwrap();
    let small = hands.app().material().preview_place().unwrap();
    Looks {
        level: part(&picture, level),
        small: part(&picture, small),
    }
}

fn slider(hands: &Hands, label: &str, value: &str) -> Pos2 {
    let label = hands.find(label);
    let texts = hands.editor.texts();
    let own = texts.iter().find(|shown| {
        let level = (shown.place.center().y - label.center().y).abs() < 6.0;
        level && shown.text == value && shown.place.left() > label.left()
    });
    own.unwrap_or_else(|| panic!("no {value:?} beside it in {:?}", hands.all_texts()))
        .place
        .center()
}

fn wears(object: &Object) -> Option<String> {
    let mut written = object.settings().written();
    let own = written.find(|(name, _)| *name == "material")?;
    match own.1 {
        Value::Text(text) => Some(text.clone()),
        _ => None,
    }
}

#[test]
fn a_dragged_number_shows_in_the_level_at_once_and_is_one_step_that_undo_takes_back() {
    let (folder, mut hands) = room("material-drag", Some(WRITTEN));
    open_rock(&mut hands);
    hands.keep_picture("editor-material");
    let before = looks(&hands);
    let at = slider(&hands, "Metal", "0");
    hands.moves(at);
    hands.button(at, PointerButton::Primary, true);
    hands.moves(at + vec2(60.0, 0.0));
    hands.moves(at + vec2(400.0, 0.0));
    hands.idle(2);
    let during = looks(&hands);
    assert!(hands.steps().is_empty());
    assert_eq!(text(&hands, ROCK).as_deref(), Some(WRITTEN));
    assert!(before.level != during.level, "the level did not change");
    assert!(
        before.small != during.small,
        "the small view did not change"
    );
    assert_eq!(hands.app().view().pictures_sent(), 0);
    hands.button(at + vec2(400.0, 0.0), PointerButton::Primary, false);
    hands.idle(4);
    assert_eq!(hands.steps(), ["Set Metal of rock"]);
    let metal = WRITTEN.replace("1.0]\n}", "1.0],\n    \"metal\": 1\n}");
    assert_eq!(text(&hands, ROCK).as_deref(), Some(metal.as_str()));
    assert!(looks(&hands).level == during.level);
    hands.key(Modifiers::COMMAND, Key::Z);
    assert_eq!(text(&hands, ROCK).as_deref(), Some(WRITTEN));
    assert!(looks(&hands).level == before.level);
    hands.key(Modifiers::COMMAND, Key::Y);
    hands.key(Modifiers::COMMAND, Key::S);
    let saved = std::fs::read_to_string(folder.file(ROCK)).unwrap();
    assert_eq!(saved, metal);
    hands.idle(FRAMES_IN_A_SECOND);
    assert!(!hands.app().project().unwrap().has_unsaved_changes());
    drop(hands);
    let mut again = Hands::with(Some(folder.path()), SettingsFile::default(), SIZE);
    open_rock(&mut again);
    slider(&again, "Metal", "1");
    assert!(looks(&again).small == during.small);
}

#[test]
fn a_second_click_on_a_wall_makes_its_material_and_the_wall_looks_nearly_the_same() {
    let (_folder, mut hands) = room("material-surface", None);
    let at = hands.at(ON_THE_WALL);
    hands.click(at);
    let chosen = hands.selected();
    assert_eq!(chosen, Some(target(WALL)));
    assert!(!hands.app().is_open(Panel::Material));
    hands.click(at);
    assert!(hands.app().is_open(Panel::Material));
    assert_eq!(hands.app().material().file(), None);
    let view = hands.app().view().place().unwrap();
    let before = part(&hands.editor.picture().unwrap(), view);
    hands.choose(&["Make Its Material"]);
    assert_eq!(hands.steps().len(), 1);
    let file = hands.app().material().file().unwrap().to_string();
    assert!(file.starts_with(FOLDER), "{file}");
    let after = part(&hands.editor.picture().unwrap(), view);
    let apart = differs_by(&before, &after);
    assert!(apart < 2.0, "{apart} of 255 on average");
    hands.key(Modifiers::COMMAND, Key::Z);
    assert_eq!(text(&hands, &file), None);
}

#[test]
fn a_copy_is_put_on_one_wall_and_only_that_wall_changes() {
    let (folder, mut hands) = room("material-copy", Some(WRITTEN));
    let at = hands.at(ON_THE_WALL);
    hands.click(at);
    open_rock(&mut hands);
    hands.choose(&["Copy"]);
    hands.key(Modifiers::COMMAND, Key::A);
    hands.writes("wet rock");
    hands.choose(&["Create"]);
    let copy = "assets/materials/wet_rock.material.json";
    assert_eq!(text(&hands, copy).as_deref(), Some(WRITTEN));
    assert_eq!(hands.app().material().file().unwrap().as_str(), copy);
    hands.choose(&["Put on Wall"]);
    let worn = "materials/wet_rock.material.json";
    assert_eq!(wears(&hands.object(WALL)).as_deref(), Some(worn));
    let others = hands.objects().iter().filter_map(wears).count();
    assert_eq!(others, 1);
    assert!(hands.shows("On 1 object here"));
    let before = looks(&hands);
    let at = slider(&hands, "Metal", "0");
    hands.drag(&[PointerButton::Primary], at, vec2(400.0, 0.0));
    assert!(looks(&hands).level != before.level);
    assert_eq!(text(&hands, ROCK).as_deref(), Some(WRITTEN));
    hands.key(Modifiers::COMMAND, Key::S);
    assert!(folder.file(copy).exists());
    let warnings: Vec<String> = hands.app().project().unwrap().warnings().collect();
    assert!(
        !warnings.iter().any(|warning| warning.contains("wet_rock")),
        "{warnings:?}"
    );
    hands.choose(&["Take Off"]);
    assert_eq!(wears(&hands.object(WALL)), None);
}

#[test]
fn a_picture_is_chosen_from_the_project_and_seen_small_first() {
    let (_folder, mut hands) = room("material-picture", Some(WRITTEN));
    open_rock(&mut hands);
    let before = looks(&hands);
    let row = hands.find("Color Picture");
    hands.moves(row.center());
    hands.wheel(-3.0);
    let row = hands.find("Color Picture");
    let next = hands.find("Surface Picture");
    assert!(next.top() - row.top() > 56.0, "{row} {next}");
    let texts = hands.editor.texts();
    let list = texts.iter().find(|shown| {
        let level = (shown.place.center().y - row.center().y).abs() < 12.0;
        level && shown.text == "None"
    });
    let list = list.unwrap().place.center();
    hands.click(list);
    hands.idle(4);
    hands.keep_picture("editor-material-pictures");
    hands.choose(&["textures/bone.png"]);
    assert_eq!(hands.steps(), ["Set Color Picture of rock"]);
    let now = text(&hands, ROCK).unwrap();
    assert!(
        now.contains("\"color_picture\": \"textures/bone.png\""),
        "{now}"
    );
    let after = looks(&hands);
    assert!(before.level != after.level && before.small != after.small);
}

#[test]
fn a_mistake_from_outside_is_shown_at_its_line_and_undo_takes_it_back() {
    let (folder, mut hands) = room("material-outside", Some(WRITTEN));
    open_rock(&mut hands);
    let wrong = WRITTEN.replace("\"rough\": 0.5", "\"rough\": 5");
    std::fs::write(folder.file(ROCK), &wrong).unwrap();
    hands.idle(FRAMES_IN_A_SECOND);
    assert_eq!(hands.steps(), [format!("Read {ROCK} again")]);
    let told = hands.all_texts();
    let told = told.iter().find(|text| text.starts_with("Line 5:"));
    assert!(
        told.is_some_and(|text| text.contains("\"rough\"")),
        "{told:?}"
    );
    hands.key(Modifiers::COMMAND, Key::Z);
    assert_eq!(text(&hands, ROCK).as_deref(), Some(WRITTEN));
    let wide = pos2(SIZE.0 as f32, SIZE.1 as f32);
    let all = Rect::from_min_max(Pos2::ZERO, wide);
    assert!(
        !hands.editor.texts().iter().any(
            |shown| all.contains_rect(shown.place) && shown.text.starts_with("Line 5: \"rough")
        )
    );
}
