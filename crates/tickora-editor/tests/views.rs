#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "shared/hands.rs"]
#[allow(dead_code)]
mod hands;

use common::Folder;
use egui::{Key, Modifiers};
use hands::{GRAPHICS, Hands, target};
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::picture::Screenless;
use tickora_editor::remembered::{FILE, KEPT_IN};
use tickora_editor::settings::SettingsFile;
use tickora_editor::shades::Shade;
use tickora_project::{Hundredths, ObjectId, Value};
use tickora_render::Image;

const LAMPS: [&str; 2] = ["point_light-cld4", "point_light-new2"];
const HEAD: &str = "mesh-head";
const SIZE: (u32, u32) = (1280, 960);
const TALL: (u32, u32) = (1280, 1300);
const SHARE_ABOVE: f32 = 0.55;

fn room(name: &str) -> (Folder, Hands) {
    let folder = Folder::new(name);
    cellar::write(folder.path()).unwrap();
    let hands = Hands::with(Some(folder.path()), SettingsFile::default(), SIZE);
    (folder, hands)
}

fn drawn(hands: &mut Hands, shade: Shade) -> Image {
    hands.editor.app_mut().tools_mut().shade = shade;
    hands.idle(3);
    assert_eq!(hands.app().view().problem(), None, "{shade:?}");
    hands.editor.picture().unwrap()
}

fn lower_part(hands: &Hands, image: &Image) -> Vec<[u8; 4]> {
    let place = hands.app().view().place().unwrap();
    let top = place.top() + place.height() * SHARE_ABOVE;
    let rows = top.ceil() as u32..place.bottom() as u32;
    let columns = place.left().ceil() as u32..place.right() as u32;
    rows.flat_map(|y| columns.clone().map(move |x| (x, y)))
        .map(|(x, y)| image.pixel(x, y))
        .collect()
}

fn two_lamps(name: &str) -> (Folder, Hands) {
    let (folder, mut hands) = room(name);
    let lamp = hands.object(LAMPS[0]);
    let mut copy = lamp.copied(ObjectId::new(LAMPS[1]).unwrap());
    copy.at[0] = Hundredths::whole(77);
    let kinds = hands.app().project().unwrap().project().kinds().clone();
    copy.set(&kinds, "intensity", Value::Real(9.0)).unwrap();
    let project = hands.editor.app_mut().project_mut().unwrap();
    let file = project.file().clone();
    let edit = tickora_project::Edit::Create(copy);
    let command = tickora_project::Command::new(&file, edit);
    project
        .run(tickora_project::Author::Person, "Add", vec![command])
        .unwrap();
    let ids = LAMPS.map(|id| ObjectId::new(id).unwrap());
    hands.editor.resize(TALL);
    hands.editor.app_mut().select_all(&ids);
    hands.idle(4);
    (folder, hands)
}

fn intensity(hands: &Hands, id: &str) -> Value {
    let kinds = hands.app().project().unwrap().project().kinds().clone();
    hands.object(id).get(&kinds, "intensity").unwrap().clone()
}

#[test]
fn every_view_that_is_offered_draws_its_own_picture() {
    let (_folder, mut hands) = room("views-each");
    let first = drawn(&mut hands, Shade::Lit);
    let mut pictures: Vec<(Shade, Vec<[u8; 4]>)> = Vec::new();
    for shade in Shade::ALL.into_iter().filter(|shade| shade.is_offered()) {
        let picture = drawn(&mut hands, shade);
        let picture = lower_part(&hands, &picture);
        for (other, known) in &pictures {
            assert!(picture != *known, "{shade:?} looks like {other:?}");
        }
        pictures.push((shade, picture));
    }
    assert!(drawn(&mut hands, Shade::Lit) == first);
}

#[test]
fn marks_are_drawn_over_the_level_and_go_again() {
    let (_folder, mut hands) = room("views-marks");
    let plain = drawn(&mut hands, Shade::Unlit);
    hands.editor.app_mut().tools_mut().marks.triggers = true;
    let with_triggers = drawn(&mut hands, Shade::Unlit);
    assert!(lower_part(&hands, &with_triggers) != lower_part(&hands, &plain));
    assert!(hands.shows("Areas and triggers"));
    hands.editor.app_mut().tools_mut().marks.collision = true;
    let with_both = drawn(&mut hands, Shade::Unlit);
    assert!(lower_part(&hands, &with_both) != lower_part(&hands, &with_triggers));
    hands.editor.app_mut().tools_mut().marks = Default::default();
    assert!(drawn(&mut hands, Shade::Unlit) == plain);
}

#[test]
fn a_level_is_left_and_found_again_after_the_editor_closed() {
    let (folder, hands) = room("views-again");
    drop(hands);
    let opened = || {
        let editor = Screenless::new(&GRAPHICS, LayoutFile::none(), None, SIZE).unwrap();
        let project = OpenProject::open(folder.path()).unwrap();
        let mut editor = editor.remembering_the_levels_of(project);
        for _ in 0..4 {
            editor.frame(Vec::new());
        }
        editor
    };
    let mut editor = opened();
    assert_eq!(editor.app().tools().shade, Shade::Lit);
    let mut camera = editor.app().view().camera().unwrap();
    camera.location[2] += 12.5;
    let tools = editor.app_mut().tools_mut();
    tools.shade = Shade::LightOnly;
    tools.grid = false;
    tools.place.step = 50.0;
    editor.app_mut().view_mut().stand_at(camera);
    editor.set_frame_seconds(0.3);
    for _ in 0..6 {
        editor.frame(Vec::new());
    }
    assert!(folder.file(KEPT_IN).join(FILE).exists());
    drop(editor);

    let editor = opened();
    let tools = editor.app().tools();
    assert_eq!(tools.shade, Shade::LightOnly);
    assert!(!tools.grid);
    assert_eq!(tools.place.step, 50.0);
    assert_eq!(editor.app().view().camera(), Some(camera));
}

#[test]
fn a_setting_typed_for_two_lamps_goes_to_both_and_one_undo_takes_both_back() {
    let (_folder, mut hands) = two_lamps("views-both");
    let before = LAMPS.map(|id| intensity(&hands, id));
    assert_ne!(before[0], before[1]);
    assert!(hands.shows("2 selected; a change goes to all of them"));
    let row = hands.row("Intensity");
    let texts = hands.editor.texts().into_iter();
    let mut fields = texts.filter(|text| {
        text.text == "Multiple Values" && (text.place.center().y - row.center().y).abs() < 12.0
    });
    let field = fields.next().expect("it says that they differ").place;
    let steps = hands.steps().len();
    hands.click(field.center());
    hands.writes("3.5");
    hands.key(Modifiers::NONE, Key::Enter);
    for id in LAMPS {
        assert_eq!(intensity(&hands, id), Value::Real(3.5), "{id}");
    }
    assert_eq!(hands.steps().len(), steps + 1);
    assert_eq!(hands.steps()[steps], "Set Intensity of 2 objects");
    hands.key(Modifiers::COMMAND, Key::Z);
    assert_eq!(LAMPS.map(|id| intensity(&hands, id)), before);
}

#[test]
fn details_go_on_with_the_lamp_that_is_left_when_the_last_chosen_goes_away() {
    let (_folder, mut hands) = two_lamps("views-gone");
    let project = hands.editor.app_mut().project_mut().unwrap();
    let file = project.file().clone();
    let edit = tickora_project::Edit::Delete(ObjectId::new(LAMPS[1]).unwrap());
    let command = tickora_project::Command::new(&file, edit);
    project
        .run(tickora_project::Author::Agent, "Delete", vec![command])
        .unwrap();
    hands.idle(4);
    assert!(hands.shows(LAMPS[0]) && hands.shows("Intensity"));
    assert!(!hands.shows("Multiple Values"));
}

#[test]
fn a_field_that_differs_and_is_left_empty_changes_nothing() {
    let (_folder, mut hands) = two_lamps("views-empty");
    let steps = hands.steps();
    let row = hands.row("Intensity");
    let texts = hands.editor.texts();
    let field = texts.iter().find(|text| {
        text.text == "Multiple Values" && (text.place.center().y - row.center().y).abs() < 12.0
    });
    let field = field.unwrap().place.center();
    hands.click(field);
    hands.key(Modifiers::NONE, Key::Enter);
    assert_eq!(hands.steps(), steps);
}

#[test]
fn one_object_shows_all_of_its_own_settings() {
    let (_folder, mut hands) = room("views-one");
    hands.editor.app_mut().select(Some(target(HEAD)));
    hands.idle(3);
    assert!(hands.shows("Name") && !hands.shows("Multiple Values"));
}
