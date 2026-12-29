#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "shared/hands.rs"]
#[allow(dead_code)]
mod hands;

use std::time::{Duration, Instant};

use common::Folder;
use egui::{Key, Modifiers, PointerButton};
use hands::{Hands, target};
use tickora_editor::fields::Target;
use tickora_editor::light::Light;
use tickora_editor::settings::SettingsFile;
use tickora_project::{Author, Command, Edit, Field, Hundredths, ObjectId, Value};
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::{Image, PerspectiveCamera, Rotator};

const SIZE: (u32, u32) = (1280, 800);
const LAMP: &str = "spot_light-lamp";
const LIGHT: &str = "levels/main.light.tkp";
const PATIENCE: Duration = Duration::from_secs(120);
const OUT_OF_THE_BEAM: [f64; 3] = [199.0, -60.0, 250.0];
const ROOM: &str = r#"{
  "format": "tickora-level 0",
  "name": "Room",
  "world": { "ambient": [0.02, 0.02, 0.02] },
  "objects": [
    { "id": "box_shape-floor", "kind": "box_shape", "at": [0, 0, -20],
      "set": { "size": [440, 440, 20], "material": "materials/brick.material.json" } },
    { "id": "box_shape-roof", "kind": "box_shape", "at": [0, 0, 300],
      "set": { "size": [440, 440, 20], "material": "materials/brick.material.json" } },
    { "id": "box_shape-north", "kind": "box_shape", "at": [210, 0, 0],
      "set": { "size": [20, 440, 300], "material": "materials/brick.material.json" } },
    { "id": "box_shape-south", "kind": "box_shape", "at": [-210, 0, 0],
      "set": { "size": [20, 440, 300], "material": "materials/brick.material.json" } },
    { "id": "box_shape-east", "kind": "box_shape", "at": [0, 210, 0],
      "set": { "size": [400, 20, 300], "material": "materials/brick.material.json" } },
    { "id": "box_shape-west", "kind": "box_shape", "at": [0, -210, 0],
      "set": { "size": [400, 20, 300], "material": "materials/brick.material.json" } },
    { "id": "spot_light-lamp", "kind": "spot_light", "at": [100, -60, 280], "turn": [-90, 0, 0],
      "set": { "intensity": 6, "attenuation_radius": 900, "fov": 80 } }
  ]
}
"#;
const BRICK: &str = r#"{"format": "tickora-material", "version": 0, "color": [0.8, 0.3, 0.2]}"#;

fn hands(name: &str, room: &str) -> (Folder, Hands) {
    let folder = Folder::new(name);
    cellar::write(folder.path()).unwrap();
    std::fs::write(folder.file(cellar::LEVEL), room).unwrap();
    std::fs::create_dir_all(folder.file("assets/materials")).unwrap();
    let brick = folder.file("assets/materials/brick.material.json");
    std::fs::write(brick, BRICK).unwrap();
    let hands = Hands::with(Some(folder.path()), SettingsFile::default(), SIZE);
    (folder, hands)
}

fn looks(hands: &mut Hands, pitch: f64) {
    let turn = Rotator::new(pitch, -39.0, 0.0);
    let camera = PerspectiveCamera::new([-150.0, 120.0, 200.0], turn, DEFAULT_FOV).unwrap();
    hands.editor.app_mut().view_mut().stand_at(camera);
    hands.idle(3);
}

fn runs(hands: &mut Hands, name: &str, edit: Edit) {
    let project = hands.editor.app_mut().project_mut().unwrap();
    let command = Command::new(&project.file().clone(), edit);
    project.run(Author::Person, name, vec![command]).unwrap();
}

fn waits_for_the_bake(hands: &mut Hands) {
    let began = Instant::now();
    while hands.app().project().unwrap().is_baking() {
        assert!(began.elapsed() < PATIENCE, "the bake does not end");
        std::thread::sleep(Duration::from_millis(5));
        hands.idle(1);
    }
    hands.idle(3);
}

fn says(hands: &mut Hands, target: Target, wanted: &str) {
    hands.editor.app_mut().select(Some(target));
    hands.idle(3);
    assert!(hands.shows(wanted), "{wanted:?} {:?}", hands.all_texts());
    hands.editor.app_mut().select(None);
    hands.idle(3);
}

fn around(picture: &Image, hands: &Hands) -> [f64; 3] {
    const REACH: i32 = 6;
    let at = hands.at(OUT_OF_THE_BEAM);
    let mut sum = [0.0; 3];
    for down in -REACH..=REACH {
        for across in -REACH..=REACH {
            let (x, y) = (at.x as i32 + across, at.y as i32 + down);
            let start = ((y * picture.width as i32 + x) * 4) as usize;
            for (sum, part) in sum.iter_mut().zip(&picture.pixels[start..start + 3]) {
                *sum += f64::from(*part);
            }
        }
    }
    sum.map(|part| part / f64::from((2 * REACH + 1).pow(2)))
}

#[test]
fn a_box_around_a_room_is_baked_with_clicks_while_work_goes_on_and_undone_as_one_step() {
    let (folder, mut hands) = hands("light", ROOM);
    says(
        &mut hands,
        Target::World,
        "Light: not baked, there is no light box",
    );
    looks(&mut hands, -40.0);
    let floor = hands.at([0.0, 0.0, 0.0]);
    hands.right_click(floor);
    hands.choose(&["Add", "Light Box"]);
    let Some(Target::Object(id)) = hands.selected() else {
        panic!("the new box is not chosen");
    };
    let middle = [0, 0, 150].map(Hundredths::whole);
    assert_eq!(hands.object(id.as_str()).at, middle);
    says(&mut hands, target(id.as_str()), "Light: not baked");

    looks(&mut hands, -8.0);
    let before = hands.editor.picture().unwrap();
    hands.keep_picture("light-before");
    hands.choose(&["Edit"]);
    let bake = hands.find("Bake Light").center();
    hands.moves(bake);
    hands.button(bake, PointerButton::Primary, true);
    hands.button(bake, PointerButton::Primary, false);
    let share = |text: &String| text.starts_with("Light: baking, ") && text.ends_with('%');
    assert!(
        hands.all_texts().iter().any(share),
        "{:?}",
        hands.all_texts()
    );
    let name = Edit::NameLevel("Named meanwhile".to_string());
    runs(&mut hands, "Name the level", name);
    waits_for_the_bake(&mut hands);
    assert_eq!(
        hands.steps(),
        ["Add Light Box", "Name the level", "Bake Light"]
    );
    says(&mut hands, Target::World, "Light: baked");
    let after = hands.editor.picture().unwrap();
    hands.keep_picture("light-after");
    let (dark, lit) = (around(&before, &hands), around(&after, &hands));
    let more = [0, 1, 2].map(|part| lit[part] - dark[part]);
    assert!(more[0] > 8.0, "{dark:?} {lit:?}");
    assert!(
        more[0] > more[1] * 1.3 && more[1] > more[2],
        "{dark:?} {lit:?}"
    );

    hands.key(Modifiers::COMMAND, Key::Z);
    assert_eq!(hands.steps(), ["Add Light Box", "Name the level"]);
    says(&mut hands, Target::World, "Light: not baked");
    let undone = around(&hands.editor.picture().unwrap(), &hands);
    assert_eq!(undone, dark);
    hands.key(Modifiers::COMMAND, Key::Y);
    says(&mut hands, Target::World, "Light: baked");
    let again = around(&hands.editor.picture().unwrap(), &hands);
    assert_eq!(again, lit);

    hands.key(Modifiers::COMMAND, Key::S);
    assert!(folder.file(LIGHT).is_file());
    let lamp = ObjectId::new(LAMP).unwrap();
    let brighter = Field::Setting("intensity".to_string(), Some(Value::Real(7.0)));
    runs(&mut hands, "Turn it up", Edit::Change(lamp, brighter));
    says(&mut hands, Target::World, "Light: older than the level");
    let project = hands.app().project().unwrap();
    let old = format!("{LIGHT} is older than the level. Bake the light again.");
    assert!(project.warnings().any(|warning| warning == old));
}

#[test]
fn a_bake_that_cannot_be_done_says_why_and_changes_nothing() {
    let text = r#"{ "id": "light_box-a", "kind": "light_box", "at": [0, 0, -10] }"#;
    let level = ROOM.replacen("\"objects\": [", &format!("\"objects\": [ {text},"), 1);
    let (_folder, mut hands) = hands("light-fails", &level);
    hands.choose(&["Edit", "Bake Light"]);
    waits_for_the_bake(&mut hands);
    assert!(hands.steps().is_empty());
    let said = "light_box-a: more than a quarter of what it sees is the inside of walls. Move it or set its offset.";
    assert!(hands.shows(said), "{:?}", hands.all_texts());
    let project = hands.app().project().unwrap();
    assert_eq!(*project.light_now(), Light::NotBaked);
}

#[test]
fn a_file_of_light_that_another_program_writes_is_read_within_a_second() {
    let (folder, mut hands) = hands("light-outside", ROOM);
    std::fs::write(folder.file(LIGHT), b"another").unwrap();
    hands.idle(90);
    assert_eq!(hands.steps(), [format!("Read {LIGHT} again")]);
    std::fs::remove_file(folder.file(LIGHT)).unwrap();
    hands.idle(90);
    assert_eq!(hands.steps().len(), 2);
}
