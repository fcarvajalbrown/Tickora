use std::fs;
use std::path::PathBuf;

use tickora_core::path::AssetPath;
use tickora_project::{
    Author, Clash, Command, Edit, Field, Hundredths, Json, Keep, Kinds, Level, MOST_CREATURES,
    Object, ObjectId, Outside, Project, ProjectFolder, Value,
};

const LEVEL: &str = "levels/cellar.level.json";
const SCRIPT: &str = "levels/cellar.rhai";
const MATERIAL: &str = "assets/materials/rock.material.json";
const WORDS: &str = "languages/es.json";
const CELLAR: &str = r#"{
  "format": "tickora-level 0",
  "name": "Cellar",
  "objects": [
    {
      "id": "point_light-aaaa",
      "kind": "point_light",
      "name": "Lamp",
      "at": [10, 20, 30],
      "set": {
        "intensity": 4
      }
    },
    {
      "id": "start-bbbb",
      "kind": "start",
      "at": [0, 0, 0]
    }
  ]
}
"#;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let name = format!("tickora-outside-{name}-{}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&root);
        let scratch = Scratch(root);
        scratch.write(
            "tickora.json",
            "{\"format\": \"tickora-project 0\", \"name\": \"Test\"}",
        );
        scratch.write(LEVEL, CELLAR);
        scratch
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).unwrap()
    }

    fn open(&self) -> (ProjectFolder, Project) {
        ProjectFolder::open(&self.0, Kinds::engine()).unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn path(file: &str) -> AssetPath {
    AssetPath::new(file).unwrap()
}

fn lamp() -> ObjectId {
    ObjectId::new("point_light-aaaa").unwrap()
}

fn does(project: &mut Project, edit: Edit) {
    let command = Command::new(&path(LEVEL), edit);
    project.run(Author::Person, "Mine", vec![command]).unwrap();
}

fn intensity(value: f64) -> Edit {
    let value = Some(Value::Real(value));
    Edit::Change(lamp(), Field::Setting("intensity".to_string(), value))
}

fn takes(folder: &mut ProjectFolder, project: &mut Project, outside: Outside, keep: Keep) {
    folder.take_outside(project, outside, keep).unwrap();
}

fn level(project: &Project) -> String {
    project.level(&path(LEVEL)).unwrap().write()
}

fn steps(project: &Project) -> Vec<(Author, String)> {
    let steps = project.done();
    steps
        .map(|step| (step.by(), step.name().to_string()))
        .collect()
}

#[test]
fn a_level_changed_outside_is_one_step_that_undo_takes_back() {
    let scratch = Scratch::new("one-step");
    let (mut folder, mut project) = scratch.open();
    assert!(folder.look_outside(&project).is_empty());
    let theirs = CELLAR
        .replace("Cellar", "Attic")
        .replace("\"intensity\": 4", "\"intensity\": 9")
        .replace("[0, 0, 0]", "[5, 0, 0]");
    scratch.write(LEVEL, &theirs);
    let outside = folder.look_outside(&project);
    assert!(outside.clashes().is_empty());
    takes(&mut folder, &mut project, outside, Keep::Mine);
    assert_eq!(level(&project), theirs);
    let name = format!("Read {LEVEL} again");
    assert_eq!(steps(&project), [(Author::Outside, name)]);
    assert!(folder.unsaved(&project).is_empty());
    assert!(folder.look_outside(&project).is_empty());
    project.undo().unwrap();
    assert_eq!(level(&project), CELLAR);
    folder.save(&project).unwrap();
    assert_eq!(scratch.read(LEVEL), CELLAR);
}

#[test]
fn what_the_editor_saves_is_no_change_from_outside() {
    let scratch = Scratch::new("own-save");
    scratch.write(SCRIPT, "fn f(me, who) {}");
    scratch.write(MATERIAL, "{}");
    let (mut folder, mut project) = scratch.open();
    does(&mut project, intensity(7.0));
    let script = Edit::Script(Some("fn g(me, who) {}".to_string()));
    let material = Edit::Text(Some("{ }".to_string()));
    let commands = vec![
        Command::new(&path(SCRIPT), script),
        Command::new(&path(MATERIAL), material),
    ];
    project.run(Author::Person, "Write", commands).unwrap();
    assert_eq!(folder.save(&project).unwrap().len(), 3);
    for _ in 0..3 {
        assert!(folder.look_outside(&project).is_empty());
    }
    assert_eq!(project.done().len(), 2);
}

#[test]
fn different_settings_changed_on_both_sides_are_joined_without_a_question() {
    let scratch = Scratch::new("joined");
    let (mut folder, mut project) = scratch.open();
    does(&mut project, intensity(7.0));
    scratch.write(LEVEL, &CELLAR.replace("[10, 20, 30]", "[11, 20, 30]"));
    let outside = folder.look_outside(&project);
    assert!(outside.clashes().is_empty());
    takes(&mut folder, &mut project, outside, Keep::Mine);
    let both = CELLAR
        .replace("[10, 20, 30]", "[11, 20, 30]")
        .replace("\"intensity\": 4", "\"intensity\": 7");
    assert_eq!(level(&project), both);
    folder.save(&project).unwrap();
    assert_eq!(scratch.read(LEVEL), both);
}

#[test]
fn the_same_setting_changed_on_both_sides_is_a_clash_and_either_can_be_kept() {
    for (keep, kept) in [(Keep::Mine, 7), (Keep::Theirs, 9)] {
        let scratch = Scratch::new("clash");
        let (mut folder, mut project) = scratch.open();
        does(&mut project, intensity(7.0));
        let theirs = CELLAR
            .replace("\"intensity\": 4", "\"intensity\": 9")
            .replace("Cellar", "Attic");
        scratch.write(LEVEL, &theirs);
        let outside = folder.look_outside(&project);
        let clash = Clash {
            file: path(LEVEL),
            what: "Lamp: intensity".to_string(),
            mine: "7".to_string(),
            theirs: "9".to_string(),
        };
        assert_eq!(outside.clashes(), [clash]);
        assert!(folder.save(&project).is_err());
        assert_eq!(scratch.read(LEVEL), theirs);
        takes(&mut folder, &mut project, outside, keep);
        let wanted = theirs.replace("\"intensity\": 9", &format!("\"intensity\": {kept}"));
        assert_eq!(level(&project), wanted);
        folder.save(&project).unwrap();
        assert_eq!(scratch.read(LEVEL), wanted);
    }
}

#[test]
fn an_object_deleted_on_one_side_and_changed_on_the_other_is_a_clash() {
    let scratch = Scratch::new("deleted");
    let (mut folder, mut project) = scratch.open();
    does(&mut project, Edit::Delete(lamp()));
    scratch.write(
        LEVEL,
        &CELLAR.replace("\"intensity\": 4", "\"intensity\": 9"),
    );
    let outside = folder.look_outside(&project);
    assert_eq!(outside.clashes()[0].what, "Lamp: the whole object");
    assert_eq!(outside.clashes()[0].mine, "deleted");
    takes(&mut folder, &mut project, outside, Keep::Theirs);
    assert!(level(&project).contains("\"intensity\": 9"));
}

fn creature(id: &str) -> Object {
    let id = ObjectId::new(id).unwrap();
    Object::new(id, "creature", [Hundredths::ZERO; 3])
}

#[test]
fn two_changes_that_make_no_level_together_are_a_clash_of_the_whole_file() {
    let scratch = Scratch::new("no-level");
    let kinds = Kinds::engine();
    let mut full = Level::new("Full");
    for number in 1..MOST_CREATURES {
        let creature = creature(&format!("creature-{number}"));
        full.insert(&kinds, creature).unwrap();
    }
    scratch.write(LEVEL, &full.write());
    let (mut folder, mut project) = scratch.open();
    does(&mut project, Edit::Create(creature("creature-mine")));
    full.insert(&kinds, creature("creature-theirs")).unwrap();
    scratch.write(LEVEL, &full.write());
    let outside = folder.look_outside(&project);
    assert_eq!(outside.clashes().len(), 1);
    assert_eq!(outside.clashes()[0].what, "the whole file");
    takes(&mut folder, &mut project, outside, Keep::Theirs);
    assert_eq!(level(&project), full.write());
}

#[test]
fn members_this_version_does_not_know_are_taken_too() {
    let scratch = Scratch::new("unknown");
    let (mut folder, mut project) = scratch.open();
    let texts = [
        CELLAR.replace(
            "\"at\": [0, 0, 0]",
            "\"at\": [0, 0, 0],\n      \"later\": 1",
        ),
        CELLAR.replace("  \"objects\"", "  \"later\": 2,\n  \"objects\""),
    ];
    for theirs in texts {
        scratch.write(LEVEL, &theirs);
        let outside = folder.look_outside(&project);
        takes(&mut folder, &mut project, outside, Keep::Mine);
        assert!(level(&project).contains("\"later\""));
        assert!(folder.unsaved(&project).is_empty());
    }
    assert_eq!(project.done().len(), 2);
}

#[test]
fn a_half_written_or_broken_level_changes_nothing_and_is_told() {
    let scratch = Scratch::new("broken");
    let (mut folder, mut project) = scratch.open();
    scratch.write(LEVEL, &CELLAR[..100]);
    let outside = folder.look_outside(&project);
    assert!(outside.is_empty() && outside.unreadable().is_empty());
    let outside = folder.look_outside(&project);
    assert!(outside.is_empty());
    assert!(outside.unreadable()[0].starts_with(LEVEL));
    does(&mut project, intensity(7.0));
    assert!(folder.save(&project).is_err());
    scratch.write(LEVEL, &CELLAR.replace("Cellar", "Attic"));
    let outside = folder.look_outside(&project);
    assert!(outside.unreadable().is_empty());
    takes(&mut folder, &mut project, outside, Keep::Mine);
    assert!(level(&project).contains("Attic"));
}

#[test]
fn a_level_that_went_away_comes_back_with_undo_and_a_new_one_is_no_step() {
    let scratch = Scratch::new("gone");
    let (mut folder, mut project) = scratch.open();
    fs::remove_file(scratch.0.join(LEVEL)).unwrap();
    assert!(folder.look_outside(&project).is_empty());
    let outside = folder.look_outside(&project);
    takes(&mut folder, &mut project, outside, Keep::Mine);
    assert!(project.level(&path(LEVEL)).is_none());
    project.undo().unwrap();
    folder.save(&project).unwrap();
    assert_eq!(scratch.read(LEVEL), CELLAR);

    let attic = "levels/attic.level.json";
    scratch.write(attic, CELLAR);
    scratch.write("levels/attic.rhai", "fn f(me, who) {}");
    let outside = folder.look_outside(&project);
    assert_eq!(outside.files().count(), 2);
    takes(&mut folder, &mut project, outside, Keep::Mine);
    assert!(project.level(&path(attic)).is_some());
    assert_eq!(project.done().len(), 0);
    assert!(folder.unsaved(&project).is_empty());
}

#[test]
fn a_script_and_a_material_ask_when_both_sides_changed_them() {
    let scratch = Scratch::new("texts");
    scratch.write(SCRIPT, "one");
    scratch.write(MATERIAL, r#"{"rough": 1}"#);
    let (mut folder, mut project) = scratch.open();
    let [mine, theirs] = [r#"{"rough": 0}"#, r#"{"rough": 0.5}"#];
    let commands = vec![
        Command::new(&path(SCRIPT), Edit::Script(Some("mine\nmine".to_string()))),
        Command::new(&path(MATERIAL), Edit::Text(Some(mine.to_string()))),
    ];
    project.run(Author::Person, "Write", commands).unwrap();
    scratch.write(SCRIPT, "theirs");
    scratch.write(MATERIAL, theirs);
    let outside = folder.look_outside(&project);
    let told = outside.clashes().iter();
    let told: Vec<(&str, &str)> = told
        .map(|it| (it.file.as_str(), it.mine.as_str()))
        .collect();
    assert_eq!(told, [(MATERIAL, "1 line"), (SCRIPT, "2 lines")]);
    let rest = outside.clone().without_clashes();
    assert!(rest.is_empty());
    takes(&mut folder, &mut project, outside, Keep::Theirs);
    assert_eq!(project.script(&path(SCRIPT)), Some("theirs"));
    assert_eq!(project.text(&path(MATERIAL)), Some(theirs));
    assert_eq!(project.done().len(), 2);
    project.undo().unwrap();
    assert_eq!(project.text(&path(MATERIAL)), Some(mine));
}

#[test]
fn a_material_that_is_half_written_waits_for_a_second_look() {
    let scratch = Scratch::new("half-material");
    scratch.write(MATERIAL, "{}");
    let (mut folder, project) = scratch.open();
    scratch.write(MATERIAL, "{");
    assert!(folder.look_outside(&project).is_empty());
    assert_eq!(folder.look_outside(&project).files().count(), 1);
}

#[test]
fn an_item_and_a_meter_changed_outside_are_one_step() {
    let scratch = Scratch::new("carried");
    let files = ["items/rope.item.json", "meters/fear.meter.json"];
    for file in files {
        scratch.write(file, "{}");
    }
    let (mut folder, mut project) = scratch.open();
    for file in files {
        scratch.write(file, "{ }");
    }
    let outside = folder.look_outside(&project);
    takes(&mut folder, &mut project, outside, Keep::Mine);
    let name = format!("Read {} again", files.join(" and "));
    assert_eq!(steps(&project), [(Author::Outside, name)]);
    assert_eq!(project.text(&path(files[0])), Some("{ }"));
    project.undo().unwrap();
    assert_eq!(project.text(&path(files[0])), Some("{}"));
    assert_eq!(folder.unsaved(&project).len(), 2);
}

#[test]
fn a_setting_of_the_project_changed_here_is_no_change_from_outside() {
    let scratch = Scratch::new("own-settings");
    let (mut folder, project) = scratch.open();
    let set = Json::parse("{\"saving\": \"menu\"}").unwrap();
    let about = folder.about().with(&set).unwrap();
    folder.change_about(about).unwrap();
    assert!(folder.look_outside(&project).is_empty());
}

#[test]
fn the_project_file_words_and_kinds_are_read_again_without_a_step() {
    let scratch = Scratch::new("others");
    let (mut folder, mut project) = scratch.open();
    let about = format!(
        "{{\"format\": \"tickora-project 0\", \"name\": \"Other\", \"first_level\": \"{LEVEL}\"}}"
    );
    scratch.write("tickora.json", &about);
    scratch.write(WORDS, "{");
    scratch.write("kinds/bat.kind.json", "{}");
    let outside = folder.look_outside(&project);
    assert_eq!(outside.files().count(), 3);
    takes(&mut folder, &mut project, outside, Keep::Mine);
    assert_eq!(folder.about().name, "Other");
    let warnings: Vec<String> = folder.warnings().iter().map(ToString::to_string).collect();
    let warnings = warnings.join("\n");
    assert!(warnings.contains("open the project again"), "{warnings}");
    assert!(warnings.contains(WORDS), "{warnings}");
    assert_eq!(project.done().len(), 0);
    assert!(folder.look_outside(&project).is_empty());
    fs::remove_file(scratch.0.join(WORDS)).unwrap();
    folder.look_outside(&project);
    let outside = folder.look_outside(&project);
    takes(&mut folder, &mut project, outside, Keep::Mine);
    let warnings = folder.warnings().iter();
    assert!(
        !warnings
            .map(ToString::to_string)
            .any(|it| it.contains(WORDS))
    );
}
