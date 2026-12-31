#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "shared/roomy.rs"]
mod roomy;

use std::path::Path;
use std::sync::LazyLock;

use common::Folder;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect};
use tickora_core::path::AssetPath;
use tickora_editor::fields::Target;
use tickora_editor::open::OpenProject;
use tickora_editor::picture::Screenless;
use tickora_editor::small::KEPT_IN;
use tickora_project::{Author, Command, Edit, Hundredths, Kinds, Object, ObjectId, Value};
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::{AdapterChoice, GraphicsDevice, Image, PerspectiveCamera, Rotator};

const MADE_OF_GLASS: usize = 3;
const SIZE: (u32, u32) = (1920, 1080);
const SECOND: &str = "levels/attic.level.json";

static GRAPHICS: LazyLock<GraphicsDevice> =
    LazyLock::new(|| GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap());

struct Desk {
    editor: Screenless,
    folder: Folder,
}

fn cellar(name: &str) -> Folder {
    let folder = Folder::new(name);
    cellar::write(folder.path()).unwrap();
    let first = std::fs::read_to_string(folder.file(cellar::LEVEL)).unwrap();
    std::fs::write(
        folder.file(SECOND),
        first.replace("\"Flask\"", "\"Bottle\""),
    )
    .unwrap();
    folder
}

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let there = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_folder(&entry.path(), &there);
        } else {
            std::fs::copy(entry.path(), there).unwrap();
        }
    }
}

fn open(folder: &Path) -> Screenless {
    let project = OpenProject::open(folder).unwrap();
    let mut editor = Screenless::new(&GRAPHICS, roomy::layout(), Some(project), SIZE).unwrap();
    let turn = Rotator::new(-16.0, -39.0, 0.0);
    let camera = PerspectiveCamera::new([-420.0, 330.0, 230.0], turn, DEFAULT_FOV).unwrap();
    editor.app_mut().view_mut().stand_at(camera);
    editor
}

impl Desk {
    fn new(name: &str) -> Desk {
        let folder = cellar(name);
        let mut desk = Desk {
            editor: open(folder.path()),
            folder,
        };
        desk.idle(4);
        desk
    }

    fn at(name: &str, inside: &str) -> Desk {
        let mut desk = Desk::new(name);
        desk.go_to(inside);
        desk
    }

    fn go_to(&mut self, folder: &str) {
        self.editor.app_mut().browser_mut().go_to(folder);
        self.idle(4);
    }

    fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.editor.frame(Vec::new());
        }
    }

    fn point(&mut self, at: Pos2) {
        self.editor.frame(vec![Event::PointerMoved(at)]);
    }

    fn button(&mut self, pos: Pos2, pressed: bool) {
        self.editor.frame(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }

    fn click(&mut self, at: Pos2) {
        self.point(at);
        self.button(at, true);
        self.button(at, false);
        self.idle(2);
    }

    fn double_click(&mut self, at: Pos2) {
        self.point(at);
        for pressed in [true, false, true, false] {
            self.button(at, pressed);
        }
        self.idle(4);
    }

    fn press(&mut self, key: Key) {
        for pressed in [true, false] {
            self.editor.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.idle(3);
    }

    fn carry(&mut self, name: &str, to: Pos2) {
        let from = self.find(name).center();
        self.point(from);
        self.button(from, true);
        self.point(from + (to - from) * 0.5);
        self.point(to);
        self.idle(2);
    }

    fn drop_at(&mut self, name: &str, to: Pos2) {
        self.carry(name, to);
        self.button(to, false);
        self.idle(3);
    }

    fn has(&self, text: &str) -> bool {
        self.editor.texts().iter().any(|shown| shown.text == text)
    }

    fn find(&self, text: &str) -> Rect {
        let texts = self.editor.texts();
        let found = texts.iter().rev().find(|shown| shown.text == text);
        found
            .unwrap_or_else(|| {
                let all: Vec<_> = texts.iter().map(|shown| &shown.text).collect();
                panic!("no {text:?} in {all:?}")
            })
            .place
    }

    fn first(&self, text: &str) -> Rect {
        let mut texts = self.editor.texts().into_iter();
        texts.find(|shown| shown.text == text).unwrap().place
    }

    fn view(&self) -> Rect {
        self.editor.app().view().place().unwrap()
    }

    fn sees(&self, place: [f64; 3]) -> Pos2 {
        let sight = self.editor.app().view().sight().unwrap();
        sight.point(place).unwrap()
    }

    fn project(&self) -> &OpenProject {
        self.editor.app().project().unwrap()
    }

    fn objects(&self) -> Vec<Object> {
        self.project().level().unwrap().objects().cloned().collect()
    }

    fn steps(&self) -> usize {
        self.project().project().done().len()
    }

    fn new_objects(&self, before: &[Object]) -> Vec<Object> {
        let mut after = self.objects();
        after.retain(|object| !before.contains(object));
        after
    }
}

fn place(object: &Object) -> [f64; 3] {
    object.at.map(Hundredths::to_f64)
}

fn kept(folder: &Path) -> Vec<String> {
    let files = std::fs::read_dir(folder.join(KEPT_IN)).unwrap();
    let mut names: Vec<String> = files
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".png"))
        .collect();
    names.sort();
    names
}

fn surface(desk: &Desk, at: Pos2) -> tickora_level::Surface {
    let view = desk.editor.app().view();
    let sight = view.sight().unwrap();
    let source = desk.project().source().unwrap();
    let level = tickora_level::LevelView::new(source, sight.lens);
    level.surface_under(sight.pixel(at), None).unwrap()
}

#[test]
fn a_mesh_dragged_into_the_view_is_one_new_object_and_one_step() {
    let mut desk = Desk::at("content-drag", "assets/meshes");
    let before = desk.objects();
    let floor = desk.sees([0.0, 0.0, 0.0]);
    let met = surface(&desk, floor);
    assert!(met.normal[2] > 0.99, "{met:?}");
    desk.carry("crates", floor);
    assert_eq!(desk.steps(), 0);
    assert_eq!(desk.objects(), before);
    let shown = desk.project().source().unwrap().level;
    assert_eq!(shown.objects().len(), before.len() + 1);
    desk.button(floor, false);
    desk.idle(3);
    let new = desk.new_objects(&before);
    let [new] = &new[..] else {
        panic!("{new:?}");
    };
    assert_eq!(
        (desk.steps(), new.kind(), new.name.as_str()),
        (1, "mesh", "crates")
    );
    let kinds = desk.project().project().kinds();
    let mesh = Value::Text("meshes/crates.glb".to_string());
    assert_eq!(new.get(kinds, "mesh"), Some(&mesh));
    let [x, y, _] = place(new);
    assert!((x - met.point[0]).abs() <= 5.01 && (y - met.point[1]).abs() <= 5.01);
    assert!((x / 10.0).fract() == 0.0 && (y / 10.0).fract() == 0.0);
    let source = desk.project().source().unwrap();
    let (low, _) = source.extent(new.id()).unwrap();
    assert!((low[2] - met.point[2]).abs() < 0.02, "{low:?} {met:?}");
    let selection = desk.editor.app().selection();
    let chosen: Vec<_> = selection.objects(source.level).collect();
    assert_eq!(chosen, [new]);
    desk.editor.app_mut().project_mut().unwrap().undo().unwrap();
    assert_eq!(desk.objects(), before);
}

#[test]
fn a_carried_mesh_goes_in_steps_and_stays_where_it_is_held() {
    let mut desk = Desk::at("content-steady", "assets/meshes");
    let before = desk.objects();
    let floor = desk.sees([13.0, 27.0, 0.0]);
    let met = surface(&desk, floor);
    assert!(met.normal[2] > 0.99, "{met:?}");
    desk.carry("crates", floor);
    let held = |desk: &Desk| {
        let level = desk.project().source().unwrap().level;
        let mut objects = level.objects();
        let new = objects.find(|object| !before.iter().any(|old| old.id() == object.id()));
        place(new.unwrap())
    };
    let first = held(&desk);
    assert_eq!(first[..2], [10.0, 30.0]);
    for _ in 0..6 {
        desk.point(floor);
        assert_eq!(held(&desk), first);
    }
}

#[test]
fn a_model_with_animations_is_dropped_in_as_one_that_moves() {
    let mut desk = Desk::at("content-moving", "assets/meshes/moving");
    let before = desk.objects();
    let floor = desk.sees([0.0, 0.0, 0.0]);
    let met = surface(&desk, floor);
    desk.carry("bundle", floor);
    let held = |desk: &Desk| {
        let level = desk.project().source().unwrap().level;
        let mut objects = level.objects();
        let new = objects.find(|object| !before.iter().any(|old| old.id() == object.id()));
        place(new.unwrap())
    };
    let first = held(&desk);
    for _ in 0..4 {
        desk.point(floor);
        assert_eq!(held(&desk), first);
    }
    desk.button(floor, false);
    desk.idle(3);
    let new = desk.new_objects(&before);
    let [new] = &new[..] else {
        panic!("{new:?}");
    };
    assert_eq!(
        (desk.steps(), new.kind(), new.name.as_str()),
        (1, "animated_mesh", "bundle")
    );
    assert!(new.id().as_str().starts_with("animated_mesh-"));
    assert_eq!(place(new), first);
    let kinds = desk.project().project().kinds();
    let mesh = Value::Text("meshes/moving/bundle.glb".to_string());
    assert_eq!(new.get(kinds, "mesh"), Some(&mesh));
    assert!((first[0] - met.point[0]).abs() <= 5.01 && (first[1] - met.point[1]).abs() <= 5.01);
    let source = desk.project().source().unwrap();
    let (low, high) = source.extent(new.id()).unwrap();
    assert!(low[2] < high[2], "it is drawn: {low:?} {high:?}");
    desk.editor.app_mut().project_mut().unwrap().undo().unwrap();
    assert_eq!(desk.objects(), before);
}

#[test]
fn a_mesh_dropped_on_a_wall_touches_it_from_the_front() {
    let mut desk = Desk::at("content-wall", "assets/meshes");
    let before = desk.objects();
    let view = desk.view();
    let mut spots = (1..40).flat_map(|x| (1..20).map(move |y| (x, y)));
    let wall = spots.find_map(|(x, y)| {
        let share = egui::vec2(x as f32 / 40.0, y as f32 / 20.0);
        let at = view.min + view.size() * share;
        let sight = desk.editor.app().view().sight().unwrap();
        let source = desk.project().source().unwrap();
        let level = tickora_level::LevelView::new(source, sight.lens);
        let met = level.surface_under(sight.pixel(at), None)?;
        let marks = level.under(sight.pixel(at));
        (met.normal[2].abs() < 0.01 && marks.len() < 4).then_some((at, met))
    });
    let (at, met) = wall.expect("a wall is in sight");
    desk.drop_at("crates", at);
    let new = desk.new_objects(&before);
    assert_eq!(new.len(), 1);
    let source = desk.project().source().unwrap();
    let corners = tickora_level::corners(&new[0], source).unwrap();
    let nearest = corners
        .map(|corner| {
            (0..3)
                .map(|axis| (corner[axis] - met.point[axis]) * met.normal[axis])
                .sum::<f64>()
        })
        .into_iter()
        .fold(f64::INFINITY, f64::min);
    assert!(nearest.abs() < 0.05, "{nearest} from {met:?}");
}

#[test]
fn a_drag_that_ends_elsewhere_or_is_given_up_changes_nothing() {
    let mut desk = Desk::at("content-given-up", "assets/meshes");
    let before = desk.objects();
    let middle = desk.view().center();
    desk.carry("crates", middle);
    assert!(desk.editor.app().view().is_placing());
    desk.press(Key::Escape);
    assert!(!desk.editor.app().view().is_placing());
    desk.button(middle, false);
    desk.idle(2);
    let outliner = desk.first("Flask").center();
    desk.drop_at("crates", outliner);
    desk.carry("crates", middle);
    desk.point(outliner);
    desk.idle(2);
    let project = desk.project();
    assert_eq!(project.source().unwrap().level, project.level().unwrap());
    desk.button(outliner, false);
    desk.idle(2);
    assert_eq!((desk.objects(), desk.steps()), (before, 0));
}

#[test]
fn a_texture_cannot_be_placed_but_a_model_copied_into_the_folder_can() {
    let mut desk = Desk::at("content-refused", "assets/textures");
    let before = desk.objects();
    let middle = desk.view().center();
    desk.drop_at("rock", middle);
    assert!(desk.has("A texture cannot be placed in a level, only a mesh"));
    assert_eq!((desk.objects(), desk.steps()), (before.clone(), 0));
    std::fs::copy(
        desk.folder.file("assets/meshes/crates.glb"),
        desk.folder.file("assets/meshes/a_loose.glb"),
    )
    .unwrap();
    desk.editor = open(desk.folder.path());
    desk.go_to("assets/meshes");
    desk.drop_at("a_loose", middle);
    assert_eq!((desk.objects().len(), desk.steps()), (before.len() + 1, 1));
}

#[test]
fn small_pictures_are_drawn_once_and_kept_between_openings() {
    let mut desk = Desk::at("content-kept", "assets/meshes");
    let pictures = desk.editor.app().browser().pictures();
    let (drawn, read) = (pictures.drawn(), pictures.read());
    assert!(drawn >= 10 && read == 0, "{drawn} {read}");
    let files = kept(desk.folder.path());
    assert_eq!(files.len() as u64, drawn);
    let mut before_stripes = 0;
    for file in &files {
        let bytes = std::fs::read(desk.folder.file(KEPT_IN).join(file)).unwrap();
        let image = Image::from_png(&bytes).unwrap();
        let behind = image.pixel(0, 0);
        let pixels = image.pixels.chunks(4);
        let covered = pixels.filter(|pixel| **pixel != behind).count();
        assert!(covered >= 60, "{file}: {covered}");
        before_stripes += usize::from(covered >= 16_000);
    }
    assert_eq!(before_stripes, MADE_OF_GLASS);
    let shown = desk.editor.picture().unwrap();
    desk.editor = open(desk.folder.path());
    desk.go_to("assets/meshes");
    let pictures = desk.editor.app().browser().pictures();
    assert_eq!((pictures.drawn(), pictures.read()), (0, drawn));
    assert_eq!(desk.editor.picture().unwrap(), shown);
    assert_eq!(kept(desk.folder.path()), files);

    let texture = desk.folder.file("assets/textures/timber.png");
    let other = std::fs::read(desk.folder.file("assets/textures/rock.png")).unwrap();
    std::fs::write(texture, other).unwrap();
    std::fs::remove_file(desk.folder.file("assets/meshes/flask.glb")).unwrap();
    let manifest = desk.folder.file("assets/manifest.json");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&text).unwrap();
    json["meshes"].as_object_mut().unwrap().remove("flask");
    let pieces = json["pieces"].as_object_mut().unwrap();
    pieces.retain(|_, parts| !parts.to_string().contains("\"flask\""));
    std::fs::write(manifest, json.to_string()).unwrap();
    desk.editor = open(desk.folder.path());
    desk.go_to("assets/meshes");
    let pictures = desk.editor.app().browser().pictures();
    let (again, read) = (pictures.drawn(), pictures.read());
    assert!(again > 0 && read > 0, "{again} {read}");
    let after = kept(desk.folder.path());
    assert_eq!(after.len(), files.len());
    let same = after.iter().filter(|name| files.contains(name)).count();
    assert_eq!(same as u64, read);
}

#[test]
fn a_changed_texture_gives_the_meshes_that_wear_it_a_new_picture() {
    let mut desk = Desk::at("content-texture", "assets/meshes");
    let drawn = desk.editor.app().browser().pictures().drawn();
    let files = kept(desk.folder.path());
    let ignore = desk.folder.file(KEPT_IN).join(".gitignore");
    assert_eq!(std::fs::read_to_string(ignore).unwrap(), "*\n");
    let texture = desk.folder.file("assets/textures/timber.png");
    let other = std::fs::read(desk.folder.file("assets/textures/rock.png")).unwrap();
    std::fs::write(texture, other).unwrap();
    desk.editor = open(desk.folder.path());
    desk.go_to("assets/meshes");
    let pictures = desk.editor.app().browser().pictures();
    let (again, read) = (pictures.drawn(), pictures.read());
    assert!(
        again > 0 && read > 0 && again + read == drawn,
        "{again} {read}"
    );
    let after = kept(desk.folder.path());
    let same = after.iter().filter(|name| files.contains(name)).count();
    assert_eq!((after.len() as u64, same as u64), (drawn, read));
}

#[test]
fn a_material_of_layers_opens_and_the_editor_says_which_layer_is_missing() {
    let mut desk = Desk::at("content-layers", "assets/meshes");
    assert!(desk.editor.app().browser().pictures().drawn() > 0);
    let materials = desk.folder.file("assets/materials");
    std::fs::create_dir_all(&materials).unwrap();
    let text = r#"{"format": "tickora-material", "version": 0, "drawn": "layers",
        "layers": ["rock", "gone", "rock"]}"#;
    std::fs::write(materials.join("timber.material.json"), text).unwrap();
    let project = OpenProject::open(desk.folder.path()).unwrap();
    let words = "its layer 2 is the material \"gone\", which does not exist; \"rock\" is shown in its place";
    assert!(project.warnings().any(|warning| warning.contains(words)));
    desk.editor = open(desk.folder.path());
    desk.go_to("assets/meshes");
    assert!(desk.editor.app().browser().pictures().drawn() > 0);
    let shown = desk.editor.texts();
    assert!(shown.iter().any(|text| text.text.ends_with("warnings")));
}

#[test]
fn folders_open_and_a_search_finds_files_below() {
    let mut desk = Desk::new("content-folders");
    assert_eq!(desk.editor.app().browser().folder(), "assets");
    for name in ["audio", "meshes", "textures"] {
        assert!(desk.has(name), "{name}");
    }
    let meshes = desk.find("meshes").center();
    desk.double_click(meshes);
    assert_eq!(desk.editor.app().browser().folder(), "assets/meshes");
    let field = desk.find("40 files").left_top();
    assert!(field.x > 0.0);
    let mut hints = desk.editor.texts().into_iter();
    let search = hints.rfind(|shown| shown.text == "Search").unwrap();
    desk.click(search.place.center());
    desk.editor.frame(vec![Event::Text("wall".to_string())]);
    desk.idle(3);
    assert!(desk.has("7 files found") && desk.has("wall_b") && !desk.has("crates"));
    let all = desk.find("All").center();
    desk.click(all);
    assert_eq!(desk.editor.app().browser().folder(), "");
    let levels = desk.find("levels").center();
    desk.click(levels);
    desk.press(Key::Enter);
    assert_eq!(desk.editor.app().browser().folder(), "levels");
    assert!(desk.has("Level") && desk.has("attic") && desk.has("2 files"));
    let flask = desk.first("Flask").center();
    desk.click(flask);
    let objects = desk.objects();
    let main = desk.find("main").center();
    desk.click(main);
    desk.press(Key::Delete);
    assert_eq!(desk.objects(), objects);
    let flask = desk.first("Flask").center();
    desk.click(flask);
    desk.press(Key::Delete);
    assert_eq!(desk.objects().len() + 1, objects.len());
    desk.go_to("assets/audio");
    assert!(desk.has("Sound") && desk.has("lamp"));
}

#[test]
fn a_double_click_opens_a_level_and_asks_about_unsaved_changes() {
    let mut desk = Desk::at("content-level", "levels");
    let second = AssetPath::new(SECOND).unwrap();
    let first = desk.project().file().clone();
    let tile = desk.find("attic").center();
    desk.double_click(tile);
    assert_eq!(desk.project().file(), &second);
    assert!(desk.has("Bottle") && !desk.has("Flask"));
    let tile = desk.find("main").center();
    desk.double_click(tile);
    assert_eq!(desk.project().file(), &first);

    desk.go_to("assets/meshes");
    let middle = desk.view().center();
    desk.drop_at("crates", middle);
    desk.go_to("levels");
    let ask = format!("Save the changes before opening {SECOND}?");
    for (answer, there, unsaved) in [
        ("Stay", &first, true),
        ("Open Without Saving", &second, true),
    ] {
        let tile = desk.find("attic").center();
        desk.double_click(tile);
        assert!(desk.has(&ask));
        assert_eq!(desk.project().file(), &first);
        let button = desk.find(answer).center();
        desk.click(button);
        assert!(!desk.has(&ask));
        assert_eq!(desk.project().file(), there);
        assert_eq!(desk.project().has_unsaved_changes(), unsaved);
    }
    assert!(desk.has("main *"));
    let undo = Event::Key {
        key: Key::Z,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    };
    desk.editor.frame(vec![undo]);
    desk.idle(3);
    assert_eq!(desk.project().file(), &first);
    assert!(!desk.project().has_unsaved_changes() && desk.has("Flask"));
    desk.editor.app_mut().project_mut().unwrap().redo().unwrap();
    desk.idle(3);
    let tile = desk.find("attic").center();
    desk.double_click(tile);
    let button = desk.find("Save and Open").center();
    desk.click(button);
    assert_eq!(desk.project().file(), &second);
    assert!(!desk.project().has_unsaved_changes());
    let saved = std::fs::read_to_string(desk.folder.file(cellar::LEVEL)).unwrap();
    assert!(saved.contains("\"crates\""));
}

#[test]
fn every_level_keeps_its_own_camera() {
    let mut desk = Desk::new("content-camera");
    let files = [cellar::LEVEL, SECOND].map(|file| AssetPath::new(file).unwrap());
    let camera = |desk: &Desk| desk.editor.app().view().camera().unwrap();
    let show = |desk: &mut Desk, file: &AssetPath| {
        desk.editor.app_mut().show_level(file);
        desk.idle(2);
        assert_eq!(desk.project().file(), file);
    };
    let first = camera(&desk);
    show(&mut desk, &files[1]);
    let start = tickora_level::start_camera(
        desk.project().level().unwrap(),
        desk.project().project().kinds(),
    )
    .unwrap();
    assert_eq!(camera(&desk), start);
    assert_ne!(first, start);
    let turn = Rotator::new(-30.0, 12.0, 0.0);
    let second = PerspectiveCamera::new([50.0, 60.0, 270.0], turn, DEFAULT_FOV).unwrap();
    desk.editor.app_mut().view_mut().stand_at(second);
    desk.idle(1);
    show(&mut desk, &files[0]);
    assert_eq!(camera(&desk), first);
    desk.go_to("assets/meshes");
    let middle = desk.view().center();
    desk.drop_at("crates", middle);
    assert_eq!(desk.steps(), 1);
    for key in [Key::Z, Key::Y] {
        show(&mut desk, &files[1]);
        assert_eq!(camera(&desk), second);
        desk.editor.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        }]);
        desk.idle(2);
        assert_eq!(desk.project().file(), &files[0]);
        assert_eq!(camera(&desk), first);
    }
}

#[test]
fn both_levels_of_the_starter_game_open_from_the_browser() {
    let folder = Folder::new("content-starter");
    let starter = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/starter");
    copy_folder(&starter, folder.path());
    let project = OpenProject::open(folder.path()).unwrap();
    let editor = Screenless::new(&GRAPHICS, roomy::layout(), Some(project), SIZE).unwrap();
    let mut desk = Desk { editor, folder };
    desk.go_to("levels");
    let opened = |desk: &mut Desk, name: &str| {
        let tile = desk.find(name).center();
        desk.double_click(tile);
        assert_eq!(
            desk.project().file().as_str(),
            format!("levels/{name}.level.json")
        );
        let view = desk.editor.app().view();
        (view.warnings().len(), view.camera().unwrap())
    };
    let (warnings, room) = opened(&mut desk, "empty_room");
    assert_eq!(warnings, 0);
    let level = desk.project().level().unwrap();
    assert_eq!(
        room,
        tickora_level::start_camera(level, desk.project().project().kinds()).unwrap()
    );
    let shown = desk.editor.picture().unwrap();
    let (warnings, cellar) = opened(&mut desk, "cellar");
    assert_eq!(warnings, 0);
    assert_ne!(cellar, room);
    let again = opened(&mut desk, "empty_room");
    assert_eq!(again, (0, room));
    assert_eq!(desk.editor.picture().unwrap(), shown);
    assert!(!desk.project().has_unsaved_changes());
}

#[test]
fn many_files_and_pictures_do_not_hold_up_a_frame() {
    let folder = cellar("content-many");
    let sound = folder.file("assets/audio/lamp.wav");
    let many = folder.file("assets/many");
    std::fs::create_dir_all(&many).unwrap();
    let small = [0_u8; 8];
    for at in 0..5000 {
        std::fs::write(many.join(format!("noise_{at}.wav")), small).unwrap();
    }
    assert!(sound.exists());
    let rock = folder.file("assets/textures/rock.png");
    for at in 0..200 {
        std::fs::copy(&rock, many.join(format!("rock_{at}.png"))).unwrap();
    }
    let mut desk = Desk {
        editor: open(folder.path()),
        folder,
    };
    desk.editor.do_not_wait_for_small_pictures();
    desk.idle(4);
    desk.editor.app_mut().browser_mut().go_to("assets/many");
    let mut times = Vec::new();
    for _ in 0..60 {
        let start = std::time::Instant::now();
        desk.idle(1);
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    assert!(desk.has("5200 files"));
    let texts = desk.editor.texts().len();
    assert!(texts < 400, "{texts} texts are drawn");
    let first = times.remove(0);
    times.sort_by(f64::total_cmp);
    println!(
        "first {first:.1} ms, middle {:.1}, longest {:.1}",
        times[30], times[58]
    );
    assert!(times[30] < 50.0 && first < 500.0, "{first} {times:?}");
}

fn a_short_sound() -> Vec<u8> {
    let samples: Vec<u8> = (0..4_800_i16)
        .flat_map(|at| (at % 50 * 100).to_le_bytes())
        .collect();
    let long = samples.len() as u32;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + long).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    for half in [1_u16, 1] {
        wav.extend(half.to_le_bytes());
    }
    wav.extend(48_000_u32.to_le_bytes());
    wav.extend(96_000_u32.to_le_bytes());
    for half in [2_u16, 16] {
        wav.extend(half.to_le_bytes());
    }
    wav.extend(b"data");
    wav.extend(long.to_le_bytes());
    wav.extend(samples);
    wav
}

#[test]
fn a_sound_is_chosen_from_a_list_in_which_each_can_be_heard() {
    let folder = cellar("content-lists");
    std::fs::create_dir_all(folder.file("assets/audio")).unwrap();
    std::fs::write(folder.file("assets/audio/bang.wav"), a_short_sound()).unwrap();
    let mut desk = Desk {
        editor: open(folder.path()),
        folder,
    };
    desk.idle(4);
    let id = ObjectId::new("sound-aaaa").unwrap();
    let kinds = Kinds::engine();
    let mut object = Object::new(id.clone(), "sound", [Hundredths::ZERO; 3]);
    let gone = Value::Text("audio/gone.wav".to_string());
    object.set(&kinds, "sound", gone).unwrap();
    let project = desk.editor.app_mut().project_mut().unwrap();
    let commands = vec![Command::new(&project.file().clone(), Edit::Create(object))];
    project.run(Author::Person, "Sound", commands).unwrap();
    let app = desk.editor.app_mut();
    app.select(Some(Target::Object(id.clone())));
    desk.idle(4);
    let shown = desk.find("audio/gone.wav is not there").center();
    desk.click(shown);
    let row = desk.find("audio/bang.wav");
    desk.click(Pos2::new(row.left() - 16.0, row.center().y));
    assert!(desk.has("Playing audio/bang.wav"));
    assert_eq!(desk.steps(), 1);
    desk.click(row.center());
    let object = desk.project().level().unwrap().object(&id).unwrap();
    let chosen = Value::Text("audio/bang.wav".to_string());
    assert_eq!(object.get(&kinds, "sound"), Some(&chosen));
}
