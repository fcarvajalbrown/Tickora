#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "shared/hands.rs"]
#[allow(dead_code)]
mod hands;

use common::Folder;
use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use hands::{Hands, target};
use tickora_editor::fields::Target;
use tickora_editor::handles::{Grip, Handle};
use tickora_editor::look::Look;
use tickora_editor::settings::SettingsFile;
use tickora_editor::tools::Tool;
use tickora_project::{Hundredths, Kinds, Level, Object, Value};

const SIZE: (u32, u32) = (1920, 1200);
const EMPTY: &str = r#"{
  "format": "tickora-level 0",
  "name": "Rough",
  "world": { "ambient": [0.5, 0.5, 0.5] },
  "objects": [
    {
      "id": "point_light-lamp",
      "kind": "point_light",
      "at": [-250, 150, 230],
      "set": { "intensity": 3, "attenuation_radius": 900 }
    }
  ]
}
"#;
const BRICK: &str = r#"{"format": "tickora-material", "version": 0, "color": [0.8, 0.3, 0.2]}"#;
const PULLED: f64 = 43.0;

fn hands(name: &str) -> (Folder, Hands) {
    let folder = Folder::new(name);
    cellar::write(folder.path()).unwrap();
    std::fs::write(folder.file(cellar::LEVEL), EMPTY).unwrap();
    std::fs::create_dir_all(folder.file("assets/materials")).unwrap();
    let brick = folder.file("assets/materials/brick.material.json");
    std::fs::write(brick, BRICK).unwrap();
    let hands = Hands::with(Some(folder.path()), SettingsFile::default(), SIZE);
    (folder, hands)
}

fn text(hands: &Hands) -> String {
    let project = hands.app().project().unwrap();
    project.level().unwrap().write()
}

fn whole(values: [i16; 3]) -> [Hundredths; 3] {
    values.map(Hundredths::whole)
}

fn size(object: &Object) -> [Hundredths; 3] {
    match object.get(&Kinds::engine(), "size") {
        Some(Value::Vector(size)) => *size,
        other => panic!("{other:?}"),
    }
}

fn add(hands: &mut Hands, words: &str, at: [f64; 3]) -> String {
    let at = hands.at(at);
    hands.right_click(at);
    hands.choose(&["Add", words]);
    match hands.selected() {
        Some(Target::Object(id)) => id.to_string(),
        other => panic!("the new shape is not chosen: {other:?}"),
    }
}

fn numbers_of(hands: &Hands, label: &str) -> Vec<Pos2> {
    let label = hands.row(label);
    let texts = hands.editor.texts().into_iter();
    let beside = texts.filter(|shown| {
        let is_number = shown.text.trim_end_matches(" cm").parse::<f64>().is_ok();
        let same_row = (shown.place.center().y - label.center().y).abs() < 6.0;
        is_number && same_row && shown.place.left() > label.left()
    });
    let mut places: Vec<Pos2> = beside.map(|shown| shown.place.center()).collect();
    places.sort_by(|one, other| one.x.total_cmp(&other.x));
    places
}

fn types(hands: &mut Hands, label: &str, part: usize, number: &str) {
    let places = numbers_of(hands, label);
    let at = places.get(part).unwrap_or_else(|| {
        panic!("{label} shows {places:?} among {:?}", hands.all_texts());
    });
    hands.click(*at);
    hands.key(Modifiers::COMMAND, Key::A);
    hands.writes(number);
    hands.key(Modifiers::NONE, Key::Enter);
}

fn ticks_hole(hands: &mut Hands, id: &str) {
    let row = hands.row("Hole");
    let is_hole = |hands: &Hands| {
        let kinds = Kinds::engine();
        hands.object(id).get(&kinds, "hole") == Some(&Value::Flag(true))
    };
    for step in 1..60 {
        hands.click(row.right_center() + egui::vec2(6.0 * step as f32, 0.0));
        if is_hole(hands) {
            return;
        }
    }
    panic!("no box to tick beside Hole");
}

fn pulls(hands: &mut Hands, id: &str, grip: Grip, by: f64) {
    let object = hands.object(id);
    let handle = Handle::of(
        &[&object],
        hands.app().tools(),
        &Kinds::engine(),
        Look::default().handles,
    )
    .unwrap();
    let (axis, way) = match grip {
        Grip::Axis(axis) => (axis, 1.0),
        Grip::Back(axis) => (axis, -1.0),
        other => panic!("{other:?}"),
    };
    let sight = hands.sight();
    let out = sight.centimetres(handle.origin, 65.0).unwrap();
    let along = |distance: f64| {
        let at = [0, 1, 2].map(|k| handle.origin[k] + handle.axes[axis][k] * distance * way);
        sight.point(at).unwrap()
    };
    let from = along(out);
    assert_eq!(handle.grip_at(&sight, from), Some(grip));
    hands.drag(&[PointerButton::Primary], from, along(out + by) - from);
}

fn undo(hands: &mut Hands) {
    hands.key(Modifiers::COMMAND, Key::Z);
}

#[test]
fn every_shape_is_placed_from_the_menu_on_the_grid_and_undo_takes_each_away() {
    let (_folder, mut hands) = hands("shapes-add");
    let before = text(&hands);
    for (words, kind) in [
        ("Box Shape", "box_shape"),
        ("Wedge Shape", "wedge_shape"),
        ("Stair Shape", "stair_shape"),
        ("Cylinder Shape", "cylinder_shape"),
    ] {
        let id = add(&mut hands, words, [13.0, 27.0, 0.0]);
        let object = hands.object(&id);
        assert_eq!(object.kind(), kind);
        assert_eq!(object.at, whole([10, 30, 0]), "{words}");
        assert_eq!(hands.steps(), [format!("Add {words}")]);
        assert_eq!(hands.app().view().warnings(), []);
        hands.keep_picture(kind);
        undo(&mut hands);
        assert_eq!(text(&hands), before);
    }
}

#[test]
fn a_handle_moves_one_side_in_steps_and_the_other_side_stays() {
    let (_folder, mut hands) = hands("shapes-handles");
    let id = add(&mut hands, "Box Shape", [0.0; 3]);
    hands.editor.app_mut().tools_mut().tool = Tool::Size;
    hands.idle(2);
    let start = text(&hands);
    for (grip, size_after, at_after) in [
        (Grip::Axis(0), [240, 200, 200], [20, 0, 0]),
        (Grip::Back(0), [240, 200, 200], [-20, 0, 0]),
        (Grip::Axis(1), [200, 240, 200], [0, 20, 0]),
        (Grip::Axis(2), [200, 200, 240], [0, 0, 0]),
        (Grip::Back(2), [200, 200, 240], [0, 0, -40]),
    ] {
        pulls(&mut hands, &id, grip, PULLED);
        let object = hands.object(&id);
        assert_eq!(size(&object), whole(size_after), "{grip:?}");
        assert_eq!(object.at, whole(at_after), "{grip:?}");
        assert_eq!(hands.steps().len(), 2, "{grip:?} is one step");
        undo(&mut hands);
        assert_eq!(text(&hands), start, "{grip:?}");
    }
}

#[test]
fn a_wall_gets_its_size_in_numbers_a_doorway_and_a_material_and_is_saved_as_text() {
    let (folder, mut hands) = hands("shapes-wall");
    let wall = add(&mut hands, "Box Shape", [0.0; 3]);
    for (part, number) in [(0, "20"), (1, "400"), (2, "250")] {
        types(&mut hands, "Size", part, number);
    }
    assert_eq!(size(&hands.object(&wall)), whole([20, 400, 250]));
    assert_eq!(hands.steps().len(), 4);

    let shown = |hands: &Hands| hands.editor.picture().unwrap().to_png().unwrap();
    hands.editor.app_mut().select(None);
    hands.idle(4);
    let closed = shown(&hands);
    let door = add(&mut hands, "Box Shape", [-60.0, 0.0, 0.0]);
    for (part, number) in [(0, "60"), (1, "100"), (2, "210")] {
        types(&mut hands, "Size", part, number);
    }
    types(&mut hands, "Location", 0, "0");
    types(&mut hands, "Location", 1, "0");
    let steps = hands.steps().len();
    let before = text(&hands);
    ticks_hole(&mut hands, &door);
    assert_eq!(hands.steps().len(), steps + 1);
    let cut = text(&hands);
    undo(&mut hands);
    assert_eq!(text(&hands), before);
    hands.key(Modifiers::COMMAND, Key::Y);
    assert_eq!(text(&hands), cut);
    hands.editor.app_mut().select(None);
    hands.idle(4);
    assert!(shown(&hands) != closed, "the doorway does not show");
    assert_eq!(hands.app().view().warnings(), []);

    hands.editor.app_mut().select(Some(target(&wall)));
    hands
        .editor
        .app_mut()
        .browser_mut()
        .go_to("assets/materials");
    hands.idle(4);
    let brick = hands.find("brick").center();
    hands.click(brick);
    let put = format!("Put on {wall}");
    hands.choose(&[put.as_str()]);
    let kinds = Kinds::engine();
    let file = Value::Text("materials/brick.material.json".to_string());
    assert_eq!(hands.object(&wall).get(&kinds, "material"), Some(&file));
    hands.keep_picture("wall-with-doorway");

    hands.key(Modifiers::COMMAND, Key::S);
    let saved = std::fs::read_to_string(folder.file(cellar::LEVEL)).unwrap();
    assert_eq!(saved, text(&hands));
    for words in [
        "\"size\": [60, 100, 210]",
        "\"hole\": true",
        "\"kind\": \"box_shape\"",
    ] {
        assert!(saved.contains(words), "{words} in {saved}");
    }
    let read = Level::read(&kinds, saved.as_bytes()).unwrap();
    assert_eq!(read.objects().len(), 3);
    hands.does(vec![Event::PointerGone]);
}
