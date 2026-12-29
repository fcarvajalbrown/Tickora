use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use tickora_core::path::AssetPath;
use tickora_project::{
    Author, Command, Edit, Kinds, Level, LightBytes, Project, ProjectFolder, light_of,
};

const LEVEL: &str = "levels/cellar.level.json";
const LIGHT: &str = "levels/cellar.light.tkp";

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let folder = std::env::temp_dir().join(format!("tickora-lights-{}", std::process::id()));
        let scratch = Scratch(folder.join(name));
        let _ = fs::remove_dir_all(&scratch.0);
        let (mut folder, mut project) =
            ProjectFolder::create(&scratch.0, "Mine", Kinds::engine()).unwrap();
        let level = Edit::CreateFile(Level::new("Cellar"));
        run(&mut project, LEVEL, level);
        folder.save(&project).unwrap();
        scratch
    }

    fn open(&self) -> (ProjectFolder, Project) {
        ProjectFolder::open(&self.0, Kinds::engine()).unwrap()
    }

    fn light(&self) -> Option<Vec<u8>> {
        fs::read(self.0.join(LIGHT)).ok()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).unwrap()
}

fn light(bytes: &[u8]) -> LightBytes {
    Arc::from(bytes)
}

fn run(project: &mut Project, file: &str, edit: Edit) {
    let command = Command::new(&path(file), edit);
    project.run(Author::Person, "Bake", vec![command]).unwrap();
}

#[test]
fn a_bake_is_one_step_saved_beside_its_level_and_taken_back_from_the_disk_too() {
    let scratch = Scratch::new("step");
    let (mut folder, mut project) = scratch.open();
    assert_eq!(light_of(&path(LEVEL)), Some(path(LIGHT)));
    run(&mut project, LIGHT, Edit::Light(Some(light(b"first"))));
    assert_eq!(folder.unsaved(&project), [path(LIGHT)]);
    folder.save_level(&project, &path(LEVEL)).unwrap();
    assert_eq!(folder.unsaved(&project), []);
    assert_eq!(scratch.light().unwrap(), b"first");
    let (_, again) = scratch.open();
    assert_eq!(again.light(&path(LIGHT)), Some(&light(b"first")));

    run(&mut project, LIGHT, Edit::Light(Some(light(b"second"))));
    project.undo().unwrap();
    assert_eq!(project.light(&path(LIGHT)), Some(&light(b"first")));
    project.undo().unwrap();
    assert_eq!(project.light(&path(LIGHT)), None);
    assert_eq!(folder.unsaved(&project), [path(LIGHT)]);
    folder.save(&project).unwrap();
    assert_eq!(scratch.light(), None);
    project.redo().unwrap();
    folder.save(&project).unwrap();
    assert_eq!(scratch.light().unwrap(), b"first");
}

#[test]
fn light_baked_by_another_program_is_read_again_as_one_step() {
    let scratch = Scratch::new("outside");
    let (mut folder, mut project) = scratch.open();
    assert_eq!(folder.read_lights_again(&mut project).unwrap(), []);
    fs::write(scratch.0.join(LIGHT), b"outside").unwrap();
    fs::write(scratch.0.join("levels/nobody.light.tkp"), b"alone").unwrap();
    let read = folder.read_lights_again(&mut project).unwrap();
    assert_eq!(read, [path(LIGHT)]);
    assert_eq!(project.light(&path(LIGHT)), Some(&light(b"outside")));
    assert_eq!(folder.unsaved(&project), []);
    assert_eq!(folder.read_lights_again(&mut project).unwrap(), []);
    assert_eq!(project.done().count(), 1);

    let copy = scratch.0.join("copy");
    folder.write_copy(&project, &copy).unwrap();
    assert_eq!(fs::read(copy.join(LIGHT)).unwrap(), b"outside");
}

#[test]
fn a_command_about_light_goes_through_json_and_back() {
    let scratch = Scratch::new("wire");
    let (folder, mut project) = scratch.open();
    let commands = [
        Command::new(&path(LIGHT), Edit::Light(Some(light(&[0, 9, 255])))),
        Command::new(&path(LIGHT), Edit::Light(None)),
    ];
    let json = Command::list_to_json(&commands);
    assert_eq!(Command::read_list(&project, &json).unwrap(), commands);
    run(&mut project, LIGHT, commands[0].edit.clone());
    assert_eq!(folder.changes(&project), commands[..1]);
    let wrong = Command::new(&path("levels/cellar.tkp"), Edit::Light(None));
    let refused = project.run(Author::Person, "Bake", vec![wrong]);
    assert!(refused.unwrap_err().to_string().contains(".light.tkp"));
}
