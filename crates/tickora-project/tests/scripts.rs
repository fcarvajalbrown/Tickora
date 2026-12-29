use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use tickora_core::path::AssetPath;
use tickora_project::{
    Author, Command, Edit, Field, Hundredths, Keep, Kinds, Level, Line, Object, ObjectId, Project,
    ProjectFolder, scripts_for,
};

const LEVEL: &str = "levels/cellar.level.json";
const SCRIPT: &str = "levels/cellar.rhai";
const SHARED: &str = "scripts/doors.rhai";
const LIGHTS_OUT: &str = "fn lights_out(me, who) {}\r\n";

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let folder = std::env::temp_dir().join(format!("tickora-scripts-{}", std::process::id()));
        let scratch = Scratch(folder.join(name));
        let _ = fs::remove_dir_all(&scratch.0);
        let (mut folder, mut project) =
            ProjectFolder::create(&scratch.0, "Mine", Kinds::engine()).unwrap();
        let mut level = Level::new("Cellar");
        let trigger = Object::new(trigger(), "trigger", [Hundredths::ZERO; 3]);
        level.insert(project.kinds(), trigger).unwrap();
        run(&mut project, vec![(LEVEL, Edit::CreateFile(level))]);
        folder.save(&project).unwrap();
        scratch
    }

    fn open(&self) -> (ProjectFolder, Project) {
        ProjectFolder::open(&self.0, Kinds::engine()).unwrap()
    }

    fn write(&self, file: &str, bytes: &[u8]) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn files(&self) -> BTreeMap<String, Vec<u8>> {
        let mut files = BTreeMap::new();
        gather(&self.0, &self.0, &mut files);
        files
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn gather(root: &Path, folder: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            gather(root, &path, files);
        } else {
            let name = path.strip_prefix(root).unwrap().to_string_lossy();
            files.insert(name.replace('\\', "/"), fs::read(&path).unwrap());
        }
    }
}

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).unwrap()
}

fn trigger() -> ObjectId {
    ObjectId::new("trigger-m4kd").unwrap()
}

fn run(project: &mut Project, edits: Vec<(&str, Edit)>) {
    let commands = edits
        .into_iter()
        .map(|(file, edit)| Command::new(&path(file), edit));
    project
        .run(Author::Person, "Test", commands.collect())
        .unwrap();
}

fn line_and_function(text: &str) -> Vec<(&'static str, Edit)> {
    let line = Line::new("entered", "lights_out", true).unwrap();
    vec![
        (LEVEL, Edit::Change(trigger(), Field::On(vec![line]))),
        (SCRIPT, Edit::Script(Some(text.to_string()))),
    ]
}

#[test]
fn a_new_line_and_its_new_function_are_one_step_and_undo_takes_back_both() {
    let old = "// kept as it is\r\nfn other(me, who) {}\n\n";
    for there in [None, Some(old)] {
        let scratch = Scratch::new(&format!("step-{}", there.is_some()));
        if let Some(text) = there {
            scratch.write(SCRIPT, text.as_bytes());
        }
        let before = scratch.files();
        let (mut folder, mut project) = scratch.open();
        assert_eq!(project.script(&path(SCRIPT)), there);
        assert!(folder.unsaved(&project).is_empty());

        let text = there.unwrap_or_default().to_string() + LIGHTS_OUT;
        run(&mut project, line_and_function(&text));
        assert_eq!(project.done().len(), 1);
        assert_eq!(folder.unsaved(&project), [path(LEVEL), path(SCRIPT)]);
        folder.save(&project).unwrap();
        let after = scratch.files();
        assert_eq!(after[SCRIPT], text.as_bytes());
        assert_ne!(after[LEVEL], before[LEVEL]);
        let (_, again) = scratch.open();
        assert_eq!(again.level(&path(LEVEL)), project.level(&path(LEVEL)));
        assert_eq!(again.script(&path(SCRIPT)), Some(text.as_str()));

        for _ in 0..2 {
            project.undo().unwrap();
            assert_eq!(project.script(&path(SCRIPT)), there);
            folder.save(&project).unwrap();
            assert_eq!(scratch.files(), before);
            assert!(folder.unsaved(&project).is_empty());
            project.redo().unwrap();
            folder.save(&project).unwrap();
            assert_eq!(scratch.files(), after);
        }
    }
}

#[test]
fn a_script_that_another_program_changed_is_neither_overwritten_nor_taken_away() {
    let scratch = Scratch::new("changed");
    scratch.write(SHARED, b"fn rattle(me, who) {}");
    let (mut folder, mut project) = scratch.open();
    run(
        &mut project,
        vec![(SHARED, Edit::Script(Some(String::new())))],
    );
    scratch.write(SHARED, b"fn mine(me, who) {}");
    let said = folder.save(&project).unwrap_err();
    assert!(
        said.contains("another program changed scripts/doors.rhai"),
        "{said}"
    );
    assert_eq!(scratch.files()[SHARED], b"fn mine(me, who) {}");
    project.undo().unwrap();
    folder.save(&project).unwrap();

    run(&mut project, line_and_function(LIGHTS_OUT));
    folder.save(&project).unwrap();
    project.undo().unwrap();
    scratch.write(SCRIPT, b"fn theirs(me, who) {}");
    let said = folder.save(&project).unwrap_err();
    assert!(
        said.contains("another program changed levels/cellar.rhai"),
        "{said}"
    );
    assert_eq!(scratch.files()[SCRIPT], b"fn theirs(me, who) {}");
}

#[test]
fn a_script_from_before_is_never_deleted() {
    let scratch = Scratch::new("kept");
    scratch.write(SHARED, b"fn rattle(me, who) {}");
    let (mut folder, mut project) = scratch.open();
    run(&mut project, vec![(SHARED, Edit::Script(None))]);
    assert_eq!(folder.unsaved(&project), [path(SHARED)]);
    let said = folder.save(&project).unwrap_err();
    assert!(said.contains("saving does not delete files"), "{said}");
    assert!(scratch.files().contains_key(SHARED));
}

#[test]
fn saving_one_level_saves_its_own_script_and_no_other() {
    let scratch = Scratch::new("one");
    let (mut folder, mut project) = scratch.open();
    let mut edits = line_and_function(LIGHTS_OUT);
    edits.push((
        SHARED,
        Edit::Script(Some("fn rattle(me, who) {}".to_string())),
    ));
    run(&mut project, edits);
    folder.save_level(&project, &path(LEVEL)).unwrap();
    assert_eq!(folder.unsaved(&project), [path(SHARED)]);
    assert_eq!(scratch.files()[SCRIPT], LIGHTS_OUT.as_bytes());

    let copy = scratch.0.join("copy");
    folder.write_copy(&project, &copy).unwrap();
    assert_eq!(fs::read(copy.join(SCRIPT)).unwrap(), LIGHTS_OUT.as_bytes());
    assert!(copy.join(SHARED).is_file());
}

#[test]
fn a_script_that_cannot_be_read_is_told_and_the_project_opens() {
    let scratch = Scratch::new("odd");
    scratch.write(SHARED, b"fn \xff");
    scratch.write("levels/attic.rhai", b"");
    scratch.write("scripts/notes.txt", b"not a script");
    let (mut folder, mut project) = scratch.open();
    let told: Vec<String> = folder.warnings().iter().map(ToString::to_string).collect();
    assert_eq!(
        told,
        [
            "levels/attic.rhai belongs to no level; functions for every level go in scripts/",
            "scripts/doors.rhai is not UTF-8 text, so it is not read",
        ]
    );
    let scripts: Vec<&str> = project.scripts().map(|(file, _)| file.as_str()).collect();
    assert_eq!(scripts, ["levels/attic.rhai"]);
    run(
        &mut project,
        vec![(SHARED, Edit::Script(Some(String::new())))],
    );
    assert!(folder.save(&project).is_err());
    assert_eq!(scratch.files()[SHARED], b"fn \xff");
}

#[test]
fn a_script_with_a_wrong_or_taken_name_is_refused() {
    let scratch = Scratch::new("names");
    let (_, mut project) = scratch.open();
    run(
        &mut project,
        vec![(SHARED, Edit::Script(Some(String::new())))],
    );
    let before = project.clone();
    for (file, reason) in [
        ("scripts/doors.txt", "a script is a file like"),
        ("assets/doors.rhai", "a script is a file like"),
        (LEVEL, "a script is a file like"),
        ("scripts/Doors.rhai", "is taken by"),
    ] {
        let command = Command::new(&path(file), Edit::Script(Some(String::new())));
        let said = project.run(Author::Agent, "Test", vec![command]);
        let said = said.unwrap_err().to_string();
        assert!(said.contains(reason), "{said}");
        assert_eq!(project, before);
    }
    let name = Command::new(&path(SHARED), Edit::NameLevel("Doors".to_string()));
    assert!(project.run(Author::Agent, "Test", vec![name]).is_err());
    let none = Command::new(&path("scripts/a.rhai"), Edit::Script(None));
    assert_eq!(project.run(Author::Agent, "Test", vec![none]), Ok(None));
}

#[test]
fn a_script_file_with_an_unsuitable_name_is_told_and_the_project_opens() {
    let scratch = Scratch::new("unsuitable");
    for file in ["scripts/.rhai", "levels/.rhai", SHARED] {
        scratch.write(file, b"fn rattle(me, who) {}");
    }
    let before = scratch.files();
    let (mut folder, project) = scratch.open();
    let told: Vec<String> = folder.warnings().iter().map(ToString::to_string).collect();
    let said = |file: &str| {
        format!(
            "{file} is not read: a script is a file like levels/cellar.rhai or scripts/doors.rhai, found {file:?}"
        )
    };
    assert_eq!(told, [said("levels/.rhai"), said("scripts/.rhai")]);
    let scripts: Vec<&str> = project.scripts().map(|(file, _)| file.as_str()).collect();
    assert_eq!(scripts, [SHARED]);
    folder.save(&project).unwrap();
    assert_eq!(scratch.files(), before);
}

#[test]
fn a_game_reads_the_scripts_of_its_level_and_the_shared_ones() {
    let scratch = Scratch::new("for-a-game");
    let level = AssetPath::new(LEVEL).unwrap();
    assert_eq!(scripts_for(&scratch.0, &level), (vec![], vec![]));
    scratch.write(SCRIPT, LIGHTS_OUT.as_bytes());
    scratch.write(SHARED, b"fn rattle(me, who) {}");
    scratch.write("levels/attic.rhai", b"fn elsewhere(me, who) {}");
    scratch.write("scripts/broken.rhai", &[0xff, 0xfe]);
    let (scripts, warnings) = scripts_for(&scratch.0, &level);
    let read: Vec<(&str, &str)> = scripts
        .iter()
        .map(|(file, text)| (file.as_str(), text.as_str()))
        .collect();
    assert_eq!(
        read,
        [(SCRIPT, LIGHTS_OUT), (SHARED, "fn rattle(me, who) {}")]
    );
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].reason.contains("scripts/broken.rhai"));
}

fn read_again(folder: &mut ProjectFolder, project: &mut Project) -> Result<Vec<AssetPath>, String> {
    let outside = folder.look_outside(project);
    folder.take_outside(project, outside, Keep::Mine)
}

#[test]
fn a_script_changed_outside_is_read_again_and_undo_brings_the_old_one_back() {
    let scratch = Scratch::new("read-again");
    scratch.write(SHARED, b"fn rattle(me, who) {}");
    let (mut folder, mut project) = scratch.open();
    assert_eq!(read_again(&mut folder, &mut project), Ok(Vec::new()));
    scratch.write(SHARED, b"fn mine(me, who) {}");
    let read = read_again(&mut folder, &mut project);
    assert_eq!(read, Ok(vec![path(SHARED)]));
    let shared = |project: &Project| project.script(&path(SHARED)).map(str::to_string);
    assert_eq!(shared(&project).as_deref(), Some("fn mine(me, who) {}"));
    let step = project.done().next_back().unwrap();
    assert_eq!(step.by(), Author::Outside);
    assert!(folder.unsaved(&project).is_empty());
    assert_eq!(read_again(&mut folder, &mut project), Ok(Vec::new()));
    project.undo().unwrap();
    assert_eq!(shared(&project).as_deref(), Some("fn rattle(me, who) {}"));
    assert_eq!(folder.unsaved(&project), [path(SHARED)]);
}

#[test]
fn a_new_script_is_no_step_and_one_that_went_away_comes_back_with_undo() {
    let scratch = Scratch::new("new-outside");
    let (mut folder, mut project) = scratch.open();
    scratch.write(SCRIPT, LIGHTS_OUT.as_bytes());
    let read = read_again(&mut folder, &mut project);
    assert_eq!(read, Ok(vec![path(SCRIPT)]));
    assert_eq!(project.script(&path(SCRIPT)), Some(LIGHTS_OUT));
    assert_eq!(project.done().len(), 0);
    assert!(folder.unsaved(&project).is_empty());
    fs::remove_file(scratch.0.join(SCRIPT)).unwrap();
    assert_eq!(read_again(&mut folder, &mut project), Ok(Vec::new()));
    let read = read_again(&mut folder, &mut project);
    assert_eq!(read, Ok(vec![path(SCRIPT)]));
    assert_eq!(project.script(&path(SCRIPT)), None);
    project.undo().unwrap();
    folder.save(&project).unwrap();
    assert_eq!(scratch.files()[SCRIPT], LIGHTS_OUT.as_bytes());
}

#[test]
fn a_script_not_saved_yet_stays_while_its_file_is_the_same() {
    let scratch = Scratch::new("not-saved");
    scratch.write(SHARED, b"fn rattle(me, who) {}");
    let (mut folder, mut project) = scratch.open();
    let mine = Edit::Script(Some("fn mine(me, who) {}".to_string()));
    run(&mut project, vec![(SHARED, mine)]);
    assert_eq!(read_again(&mut folder, &mut project), Ok(Vec::new()));
    let kept = project.script(&path(SHARED));
    assert_eq!(kept, Some("fn mine(me, who) {}"));
}
