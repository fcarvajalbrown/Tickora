#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "shared/roomy.rs"]
mod roomy;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use common::Folder;
use egui::{Event, Modifiers, PointerButton, Pos2};
use tickora_core::path::AssetPath;
use tickora_editor::blender::{Blender, arguments};
use tickora_editor::open::OpenProject;
use tickora_editor::picture::Screenless;
use tickora_project::Object;
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::{
    AdapterChoice, GraphicsDevice, Image, PerspectiveCamera, Reading, Rotator, Up,
};

const SIZE: (u32, u32) = (1920, 1080);
const CRATE: &str = "mtllib crate.mtl\nv 0 0 0\nv 1 0 0\nv 1 0 1\nv 0 0 1\nv 0 2 0\nv 1 2 0\nv 1 2 1\nv 0 2 1\nvt 0 0\nusemtl wood\nf 1 2 3 4\nf 5 8 7 6\nf 1 5 6 2\nf 2 6 7 3\nf 3 7 8 4\nf 4 8 5 1\n";
const WOOD: &str = "newmtl wood\nmap_Kd pictures/wood.png\n";
const PRICES: &str = "name,cost\nlamp,12.5\nrope,3\nrope,4\n";
const PATIENCE: usize = 4_000;

static GRAPHICS: LazyLock<GraphicsDevice> =
    LazyLock::new(|| GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap());

struct Desk {
    editor: Screenless,
    folder: Folder,
    outside: Folder,
}

fn picture(gray: u8) -> Vec<u8> {
    let image = Image {
        width: 2,
        height: 2,
        pixels: [gray, 60, 20, 255].repeat(4),
    };
    image.to_png().unwrap()
}

impl Desk {
    fn new(name: &str) -> Desk {
        let folder = Folder::new(name);
        cellar::write(folder.path()).unwrap();
        let outside = Folder::new(&format!("{name}-outside"));
        let project = OpenProject::open(folder.path()).unwrap();
        let mut editor = Screenless::new(&GRAPHICS, roomy::layout(), Some(project), SIZE).unwrap();
        let turn = Rotator::new(-16.0, -39.0, 0.0);
        let camera = PerspectiveCamera::new([-420.0, 330.0, 230.0], turn, DEFAULT_FOV).unwrap();
        editor.app_mut().view_mut().stand_at(camera);
        editor.app_mut().use_blender(Blender::with_program(None));
        let mut desk = Desk {
            editor,
            folder,
            outside,
        };
        desk.write("crate.obj", CRATE.as_bytes());
        desk.write("crate.mtl", WOOD.as_bytes());
        desk.write("pictures/wood.png", &picture(120));
        desk.idle(4);
        desk
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.outside.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }

    fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.editor.frame(Vec::new());
        }
    }

    fn drop_all(&mut self, names: &[&str], at: Option<Pos2>) {
        let files = names.iter().map(|name| self.outside.path().join(name));
        let files = files.collect();
        self.editor.app_mut().drop_files(files);
        if let Some(at) = at {
            self.editor.frame(vec![Event::PointerMoved(at)]);
        }
        self.settle();
    }

    fn settle(&mut self) {
        for _ in 0..PATIENCE {
            self.idle(1);
            if !self.editor.app().is_busy_with_files() {
                self.idle(4);
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the files never came: {:?}", self.words());
    }

    fn words(&self) -> Vec<String> {
        let texts = self.editor.texts().into_iter();
        texts.map(|shown| shown.text).collect()
    }

    fn says(&self, part: &str) -> bool {
        self.words().iter().any(|words| words.contains(part))
    }

    fn click(&mut self, text: &str) {
        let texts = self.editor.texts();
        let found = texts.iter().rev().find(|shown| shown.text == text);
        let pos = found
            .unwrap_or_else(|| panic!("no {text:?}"))
            .place
            .center();
        self.editor.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.editor.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.idle(2);
    }

    fn floor(&self) -> Pos2 {
        let sight = self.editor.app().view().sight().unwrap();
        sight.point([0.0, 0.0, 0.0]).unwrap()
    }

    fn project(&self) -> &OpenProject {
        self.editor.app().project().unwrap()
    }

    fn objects(&self) -> Vec<Object> {
        self.project().level().unwrap().objects().cloned().collect()
    }

    fn go_to(&mut self, folder: &str) {
        self.editor.app_mut().browser_mut().go_to(folder);
        self.idle(4);
    }

    fn has(&self, file: &str) -> bool {
        self.folder.path().join(file).exists()
    }

    fn height(&self, file: &str) -> f32 {
        let file = AssetPath::new(file).unwrap();
        let mesh = self.project().assets().set().mesh_in(&file).unwrap();
        let (low, high) = mesh.bounds().unwrap();
        high[2] - low[2]
    }
}

#[test]
fn a_model_dropped_on_the_editor_comes_with_what_it_needs_and_is_listed() {
    let mut desk = Desk::new("drop-folder");
    desk.go_to("assets/meshes");
    let before = desk.objects();
    desk.drop_all(&["crate.obj"], None);
    for file in ["crate.obj", "crate.mtl", "pictures/wood.png"] {
        assert!(desk.has(&format!("assets/meshes/{file}")), "{file}");
    }
    assert!(desk.words().iter().any(|it| it == "crate"));
    assert!((desk.height("meshes/crate.obj") - 200.0).abs() < 1e-3);
    assert_eq!(desk.objects(), before);
    assert!(
        desk.editor
            .app_mut()
            .project_mut()
            .unwrap()
            .undo()
            .is_none()
    );
}

#[test]
fn models_dropped_on_the_view_are_placed_and_can_be_taken_back() {
    let mut desk = Desk::new("drop-view");
    desk.write("second.obj", CRATE.as_bytes());
    let before = desk.objects();
    let floor = desk.floor();
    desk.drop_all(
        &["crate.obj", "second.obj", "pictures/wood.png"],
        Some(floor),
    );
    let after = desk.objects();
    let new: Vec<&Object> = after.iter().filter(|it| !before.contains(it)).collect();
    assert_eq!(new.len(), 2, "{:?}", desk.words());
    assert_ne!(new[0].at, new[1].at);
    let source = desk.project().source().unwrap();
    for object in new {
        assert_eq!(object.kind(), "mesh");
        let (low, _) = source.extent(object.id()).unwrap();
        assert!(low[2].abs() < 1.0, "{low:?}");
    }
    let project = desk.editor.app_mut().project_mut().unwrap();
    assert!(project.undo().is_some() && project.undo().is_some());
    assert_eq!(desk.objects(), before);
    desk.click("File");
    desk.click("Take Back Dropped Files");
    desk.idle(4);
    assert!(!desk.has("assets/meshes/crate.obj") && !desk.has("assets/meshes/second.obj"));
}

#[test]
fn nothing_is_written_over_without_a_yes() {
    let mut desk = Desk::new("drop-clash");
    desk.go_to("assets/meshes");
    desk.drop_all(&["crate.obj"], None);
    let there = desk.folder.path().join("assets/meshes/crate.obj");
    let taller = CRATE.replace(" 2 ", " 3 ");
    desk.write("crate.obj", taller.as_bytes());
    for (answer, height) in [("Cancel", 200.0), ("Keep Both", 200.0), ("Replace", 300.0)] {
        let files = vec![desk.outside.path().join("crate.obj")];
        desk.editor.app_mut().drop_files(files);
        desk.settle();
        assert!(desk.says("is there already"), "{:?}", desk.words());
        assert_ne!(fs::read_to_string(&there).unwrap(), taller);
        desk.click(answer);
        desk.settle();
        assert!((desk.height("meshes/crate.obj") - height).abs() < 1e-3);
    }
    assert!((desk.height("meshes/crate 2/crate.obj") - 300.0).abs() < 1e-3);
    assert!(desk.has("assets/meshes/crate 2/pictures/wood.png"));
    desk.click("File");
    desk.click("Take Back Dropped Files");
    assert_eq!(fs::read_to_string(&there).unwrap(), CRATE);
}

#[test]
fn a_kind_that_is_not_read_says_so_and_what_is() {
    let mut desk = Desk::new("drop-refused");
    desk.write("chair.fbx", b"Kaydara");
    desk.write("notes.docx", b"PK");
    desk.drop_all(&["chair.fbx"], None);
    assert!(desk.says("export it as GLB"), "{:?}", desk.words());
    desk.drop_all(&["notes.docx"], None);
    assert!(desk.says("CSV tables"), "{:?}", desk.words());
    desk.write("broken.obj", b"v 0 0 0\nf 1 2 3\n");
    let before = desk.objects();
    let floor = desk.floor();
    desk.drop_all(&["broken.obj"], Some(floor));
    assert!(desk.says("line 2"), "{:?}", desk.words());
    assert_eq!(desk.objects(), before);
}

#[test]
fn a_table_dropped_in_is_listed_and_shown_with_its_mistakes() {
    let mut desk = Desk::new("drop-table");
    desk.write("prices.csv", PRICES.as_bytes());
    desk.drop_all(&["prices.csv"], None);
    assert!(desk.has("tables/prices.csv"));
    for _ in 0..200 {
        desk.idle(1);
    }
    desk.go_to("tables");
    let file = AssetPath::new("tables/prices.csv").unwrap();
    assert_eq!(desk.project().project().text(&file), Some(PRICES));
    desk.click("prices");
    desk.editor.frame(vec![Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    desk.idle(4);
    for words in ["12.5", "line 4", "2 rows"] {
        assert!(desk.says(words), "{words}: {:?}", desk.words());
    }
}

#[test]
fn the_way_up_that_was_chosen_is_kept_in_the_project() {
    let mut desk = Desk::new("drop-up");
    desk.go_to("assets/meshes");
    desk.drop_all(&["crate.obj"], None);
    let model = AssetPath::new("meshes/crate.obj").unwrap();
    let told = Reading {
        up: Some(Up::Z),
        unit_cm: Some(10.0),
    };
    desk.editor.app_mut().read_model_as(&model, told).unwrap();
    desk.idle(4);
    assert!((desk.height("meshes/crate.obj") - 10.0).abs() < 1e-3);
    desk.click("crate");
    assert!(
        desk.says("Z is up") && desk.says("Another"),
        "{:?}",
        desk.words()
    );
}

fn cube() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/gen/render_fixtures/meshes/cube.glb")
        .canonicalize()
        .unwrap()
}

#[cfg(windows)]
fn program(folder: &Path, does: &str) -> PathBuf {
    let cube = cube().display().to_string().replace(r"\\?\", "");
    let does = match does {
        "copy" => format!("copy /y \"{cube}\" \"%~1\" >nul"),
        "hang" => "ping -n 60 127.0.0.1 >nul".to_string(),
        _ => "echo it is torn\r\nexit /b 1".to_string(),
    };
    let text = format!(
        "@echo off\r\n:next\r\nif \"%~2\"==\"\" goto last\r\nshift\r\ngoto next\r\n:last\r\n{does}\r\n"
    );
    let file = folder.join("blender.cmd");
    fs::write(&file, text).unwrap();
    file
}

#[cfg(not(windows))]
fn program(folder: &Path, does: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let does = match does {
        "copy" => format!("cp '{}' \"$last\"", cube().display()),
        "hang" => "exec sleep 60".to_string(),
        _ => "echo it is torn\nexit 1".to_string(),
    };
    let file = folder.join("blender");
    fs::write(&file, format!("#!/bin/sh\nfor last; do :; done\n{does}\n")).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    file
}

#[test]
fn a_blender_file_becomes_a_model_and_again_when_it_changes() {
    let mut desk = Desk::new("drop-blend");
    let program = program(desk.outside.path(), "copy");
    let blender = Blender::with_program(Some(program));
    desk.editor.app_mut().use_blender(blender);
    desk.write("barrel.blend", b"BLENDER-v300");
    let before = desk.objects();
    let floor = desk.floor();
    desk.drop_all(&["barrel.blend"], Some(floor));
    let after = desk.objects();
    let new: Vec<&Object> = after.iter().filter(|it| !before.contains(it)).collect();
    let [new] = new[..] else {
        panic!("{:?}", desk.words());
    };
    assert_eq!((new.kind(), new.name.as_str()), ("mesh", "barrel"));
    let made = desk.folder.path().join("assets/meshes/barrel.blend.glb");
    let first = fs::metadata(&made).unwrap().modified().unwrap();
    desk.idle(60);
    assert_eq!(fs::metadata(&made).unwrap().modified().unwrap(), first);
    std::thread::sleep(Duration::from_millis(50));
    fs::write(
        desk.folder.path().join("assets/meshes/barrel.blend"),
        b"BLENDER-v301",
    )
    .unwrap();
    for _ in 0..PATIENCE {
        desk.idle(1);
        if fs::metadata(&made).unwrap().modified().unwrap() > first {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("it was not made again: {:?}", desk.words());
}

#[test]
fn a_blender_that_is_missing_fails_or_hangs_is_told_and_stopped() {
    let mut desk = Desk::new("drop-no-blend");
    desk.write("barrel.blend", b"BLENDER-v300");
    desk.go_to("assets/meshes");
    desk.drop_all(&["barrel.blend"], None);
    assert!(desk.says("blender.org"), "{:?}", desk.words());
    assert!(desk.words().iter().any(|it| it == "barrel"));
    for (does, wanted) in [("fail", "it is torn"), ("hang", "stopped after 1 s")] {
        let program = program(desk.outside.path(), does);
        let blender = Blender::with_program(Some(program)).ending_after(Duration::from_secs(1));
        desk.editor.app_mut().use_blender(blender);
        desk.idle(2);
        desk.settle();
        assert!(desk.says(wanted), "{does}: {:?}", desk.words());
        assert!(!desk.has("assets/meshes/barrel.blend.glb"));
    }
}

#[test]
fn blender_is_told_to_run_nothing_that_is_stored_in_the_file() {
    let all = arguments(Path::new("a.blend"), Path::new("s.py"), Path::new("m.glb"));
    let at = |word: &str| all.iter().position(|it| it == word).unwrap();
    assert!(at("--background") < at("a.blend"));
    assert!(at("--disable-autoexec") < at("a.blend"));
    assert!(at("--factory-startup") < at("a.blend"));
    assert_eq!(at("m.glb"), all.len() - 1);
}
