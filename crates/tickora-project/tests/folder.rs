use std::fs;
use std::path::{Path, PathBuf};

use tickora_core::path::AssetPath;
use tickora_project::{
    Author, Command, Edit, Hundredths, Json, Keep, Kinds, Level, Object, ObjectId, Project,
    ProjectFile, ProjectFolder, Saving, WhileReading, copied_level, deletion, level_file,
    level_name,
};

const HAND_WRITTEN: &str = r#"{"objects": [
  {"kind": "start", "at": [1.0, 2, 3], "id": "start-aaaa"}],
  "name": "Cellar", "format": "tickora-level 0"}"#;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let outer =
            std::env::temp_dir().join(format!("tickora-folder-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&outer);
        fs::create_dir_all(outer.join("game")).unwrap();
        Scratch(outer)
    }

    fn game(&self) -> PathBuf {
        self.0.join("game")
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.game().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.game().join(file)).unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(windows)]
fn link_folder(target: &Path, link: &Path) {
    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([link, target])
        .stdout(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
}

#[cfg(unix)]
fn link_folder(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).unwrap()
}

fn names(files: &[AssetPath]) -> Vec<&str> {
    files.iter().map(AssetPath::as_str).collect()
}

fn place(project: &mut Project, file: &str, id: &str) {
    let object = Object::new(ObjectId::new(id).unwrap(), "start", [Hundredths::ZERO; 3]);
    let command = Command::new(&path(file), Edit::Create(object));
    project.run(Author::Agent, "Place", vec![command]).unwrap();
}

#[test]
fn a_new_project_is_written_by_the_first_save_and_reads_back() {
    let scratch = Scratch::new("new");
    let (mut folder, project) =
        ProjectFolder::create(&scratch.game(), "Mine", Kinds::engine()).unwrap();
    assert_eq!(fs::read_dir(scratch.game()).unwrap().count(), 0);
    let both = ["tickora.json", "levels/main.level.json"];
    assert_eq!(names(&folder.unsaved(&project)), both);
    assert_eq!(folder.save(&project).unwrap().len(), 2);
    assert!(folder.unsaved(&project).is_empty());
    assert_eq!(names(&folder.save(&project).unwrap()), [""; 0]);
    assert_eq!(
        scratch.read("tickora.json"),
        "{\n  \"format\": \"tickora-project 0\",\n  \"name\": \"Mine\",\n  \"first_level\": \"levels/main.level.json\"\n}\n"
    );
    let (again, read) = ProjectFolder::open(&scratch.game(), Kinds::engine()).unwrap();
    assert_eq!(read, project);
    assert_eq!(again.about(), folder.about());
    assert!(ProjectFolder::create(&scratch.game(), "Again", Kinds::engine()).is_err());
}

#[test]
fn a_save_touches_only_the_levels_that_changed() {
    let scratch = Scratch::new("touch");
    scratch.write("tickora.json", r#"{"format": "tickora-project 0"}"#);
    scratch.write("levels/cellar.level.json", HAND_WRITTEN);
    scratch.write("levels/up/attic.level.json", HAND_WRITTEN);
    scratch.write("levels/notes.txt", "not a level");
    let (mut folder, mut project) = ProjectFolder::open(&scratch.game(), Kinds::engine()).unwrap();
    assert_eq!(project.levels().len(), 2);
    place(&mut project, "levels/cellar.level.json", "start-bbbb");
    assert_eq!(
        names(&folder.unsaved(&project)),
        ["levels/cellar.level.json"]
    );
    project.undo().unwrap();
    assert!(folder.save(&project).unwrap().is_empty());
    assert_eq!(scratch.read("levels/cellar.level.json"), HAND_WRITTEN);

    project.redo().unwrap();
    assert_eq!(folder.save(&project).unwrap().len(), 1);
    let level = project.level(&path("levels/cellar.level.json")).unwrap();
    assert_eq!(scratch.read("levels/cellar.level.json"), level.write());
    assert_eq!(scratch.read("levels/up/attic.level.json"), HAND_WRITTEN);
    assert_eq!(
        fs::read_dir(scratch.game().join("levels")).unwrap().count(),
        3
    );
}

#[test]
fn a_file_another_program_changed_is_not_overwritten() {
    let scratch = Scratch::new("changed");
    scratch.write("tickora.json", r#"{"format": "tickora-project 0"}"#);
    for file in ["levels/a.level.json", "levels/b.level.json"] {
        scratch.write(file, HAND_WRITTEN);
    }
    let (mut folder, mut project) = ProjectFolder::open(&scratch.game(), Kinds::engine()).unwrap();
    place(&mut project, "levels/a.level.json", "start-bbbb");
    place(&mut project, "levels/b.level.json", "start-bbbb");
    scratch.write("levels/b.level.json", "theirs");
    let error = folder.save(&project).unwrap_err();
    assert!(error.contains("levels/b.level.json"), "{error}");
    assert_eq!(scratch.read("levels/a.level.json"), HAND_WRITTEN);
    assert_eq!(scratch.read("levels/b.level.json"), "theirs");
    assert_eq!(folder.unsaved(&project).len(), 2);
}

#[test]
fn a_save_that_fails_halfway_says_what_it_wrote() {
    let scratch = Scratch::new("halfway");
    scratch.write("tickora.json", r#"{"format": "tickora-project 0"}"#);
    let files = ["levels/a.level.json", "levels/b.level.json"];
    for file in files {
        scratch.write(file, HAND_WRITTEN);
    }
    let (mut folder, mut project) = ProjectFolder::open(&scratch.game(), Kinds::engine()).unwrap();
    for file in files {
        place(&mut project, file, "start-bbbb");
    }
    let in_the_way = scratch.game().join("levels/b.level.json.saving");
    fs::create_dir_all(&in_the_way).unwrap();
    let error = folder.save(&project).unwrap_err();
    assert!(
        error.starts_with("levels/b.level.json cannot be written: "),
        "{error}"
    );
    assert!(
        error.ends_with("; already saved: levels/a.level.json"),
        "{error}"
    );
    assert_eq!(names(&folder.unsaved(&project)), ["levels/b.level.json"]);
    assert_eq!(scratch.read("levels/b.level.json"), HAND_WRITTEN);
    let error = folder.save(&project).unwrap_err();
    assert!(error.starts_with("nothing is saved: "), "{error}");
    fs::remove_dir(&in_the_way).unwrap();
    assert_eq!(
        names(&folder.save(&project).unwrap()),
        ["levels/b.level.json"]
    );
}

#[test]
fn a_save_never_deletes_a_level() {
    let scratch = Scratch::new("deleted");
    scratch.write("tickora.json", r#"{"format": "tickora-project 0"}"#);
    scratch.write("levels/a.level.json", HAND_WRITTEN);
    let (mut folder, mut project) = ProjectFolder::open(&scratch.game(), Kinds::engine()).unwrap();
    let delete = Command::new(&path("levels/a.level.json"), Edit::DeleteFile);
    project.run(Author::Person, "Delete", vec![delete]).unwrap();
    assert_eq!(names(&folder.unsaved(&project)), ["levels/a.level.json"]);
    assert!(folder.save(&project).is_err());
    assert_eq!(scratch.read("levels/a.level.json"), HAND_WRITTEN);
}

#[test]
fn a_folder_that_cannot_be_read_says_which_file() {
    let scratch = Scratch::new("bad");
    let open = || ProjectFolder::open(&scratch.game(), Kinds::engine());
    assert!(open().unwrap_err().contains("tickora.json is missing"));
    for bad in [
        "",
        "[]",
        r#"{"name": "a"}"#,
        r#"{"format": "tickora-level 0"}"#,
        r#"{"format": "tickora-project 1"}"#,
        r#"{"format": "tickora-project 0", "name": 3}"#,
        r#"{"format": "tickora-project 0", "first_level": "../a.level.json"}"#,
        r#"{"format": "tickora-project 0", "name": "a", "name": "b"}"#,
    ] {
        scratch.write("tickora.json", bad);
        let error = open().unwrap_err();
        assert!(error.starts_with("tickora.json: "), "{bad}: {error}");
    }
    let gone = r#"{"format": "tickora-project 0", "first_level": "levels/gone.level.json"}"#;
    scratch.write("tickora.json", gone);
    assert_eq!(open().unwrap().0.warnings().len(), 1);
    scratch.write("levels/a.level.json", "{");
    scratch.write("levels/b.level.json", r#"{"format": "tickora-level 7"}"#);
    let error = open().unwrap_err();
    assert!(error.contains("levels/a.level.json: "), "{error}");
    assert!(error.contains("levels/b.level.json: "), "{error}");
}

#[test]
fn unknown_parts_of_the_project_file_are_kept() {
    let text = "{\n  \"format\": \"tickora-project 0\",\n  \"name\": \"Mine\",\n  \"settings\": {\n    \"later\": 1.50\n  }\n}\n";
    let about = ProjectFile::read(text.as_bytes()).unwrap();
    assert_eq!(about.write(), text);
}

#[test]
fn links_out_of_the_project_are_neither_read_nor_written() {
    let scratch = Scratch::new("links");
    let outside = scratch.0.join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("a.level.json"), HAND_WRITTEN).unwrap();
    scratch.write("tickora.json", r#"{"format": "tickora-project 0"}"#);
    scratch.write("levels/in.level.json", HAND_WRITTEN);
    link_folder(&outside, &scratch.game().join("levels").join("away"));
    let (mut folder, mut project) = ProjectFolder::open(&scratch.game(), Kinds::engine()).unwrap();
    assert_eq!(project.levels().len(), 1);
    assert_eq!(folder.warnings().len(), 1);
    let new = Command::new(
        &path("levels/away/new.level.json"),
        Edit::CreateFile(Level::new("New")),
    );
    project.run(Author::Agent, "New", vec![new]).unwrap();
    let error = folder.save(&project).unwrap_err();
    assert!(error.contains("leaves the project folder"), "{error}");
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);

    let other = Scratch::new("linked");
    other.write("tickora.json", r#"{"format": "tickora-project 0"}"#);
    link_folder(&outside, &other.game().join("levels"));
    assert!(ProjectFolder::open(&other.game(), Kinds::engine()).is_err());
}

#[test]
fn a_project_says_how_the_game_is_saved_and_a_wrong_word_is_refused() {
    let read = |rest: &str| {
        let text = format!(r#"{{"format": "tickora-project 0", "name": "Mine"{rest}}}"#);
        ProjectFile::read(text.as_bytes())
    };
    assert_eq!(read("").unwrap().saving, None);
    for way in Saving::ALL {
        let about = read(&format!(r#", "saving": "{}""#, way.name())).unwrap();
        assert_eq!(about.saving, Some(way));
        let again = ProjectFile::read(about.write().as_bytes()).unwrap();
        assert_eq!(again, about);
    }
    let error = read(r#", "saving": "always""#).unwrap_err().to_string();
    assert!(
        error.contains("automatic") && error.contains("always"),
        "{error}"
    );
}

#[test]
fn a_project_says_whether_the_world_stops_while_a_note_is_read() {
    let read = |rest: &str| {
        let text = format!(r#"{{"format": "tickora-project 0", "name": "Mine"{rest}}}"#);
        ProjectFile::read(text.as_bytes())
    };
    assert_eq!(read("").unwrap().reading, None);
    assert_eq!(WhileReading::default(), WhileReading::Stops);
    for way in WhileReading::ALL {
        let about = read(&format!(r#", "reading": "{}""#, way.name())).unwrap();
        assert_eq!(about.reading, Some(way));
        assert_eq!(ProjectFile::read(about.write().as_bytes()), Ok(about));
    }
    let error = read(r#", "reading": "waits""#).unwrap_err().to_string();
    assert!(
        error.contains("goes_on") && error.contains("waits"),
        "{error}"
    );
}

#[test]
fn a_level_is_named_by_its_file_with_its_subfolder() {
    let name = |file: &str| level_name(&AssetPath::new(file).unwrap()).map(str::to_string);
    assert_eq!(name("levels/hall.level.json").as_deref(), Some("hall"));
    assert_eq!(name("levels/a/hall.level.json").as_deref(), Some("a/hall"));
    assert_eq!(name("rooms/hall.level.json"), None);
    assert_eq!(level_file("a/hall"), "levels/a/hall.level.json");
}

const FUSE: &str = "items/fuse.item.json";
const FUSE_TEXT: &str =
    "{\n  \"format\": \"tickora-item 0\",\n  \"label\": \"fuse\",\n  \"model\": \"a.glb\"\n}\n";

fn with_two_levels(scratch: &Scratch) -> (ProjectFolder, Project) {
    scratch.write(
        "tickora.json",
        r#"{"format": "tickora-project 0", "name": "Game", "mine": 7}"#,
    );
    scratch.write("levels/cellar.level.json", HAND_WRITTEN);
    scratch.write("levels/attic.level.json", HAND_WRITTEN);
    scratch.write("levels/attic.rhai", "fn a(me, who) {}\n");
    scratch.write(FUSE, FUSE_TEXT);
    ProjectFolder::open(&scratch.game(), Kinds::engine()).unwrap()
}

#[test]
fn a_file_leaves_the_disk_only_after_it_was_let_go_and_comes_back_with_undo() {
    let scratch = Scratch::new("deletion");
    let (mut folder, mut project) = with_two_levels(&scratch);
    let attic = path("levels/attic.level.json");
    for file in [&attic, &path(FUSE)] {
        let commands = deletion(&project, file).unwrap();
        project.run(Author::Agent, "Delete", commands).unwrap();
    }
    let refused = folder.save(&project).unwrap_err();
    assert!(
        refused.contains("saving does not delete files"),
        "{refused}"
    );
    assert_eq!(scratch.read(FUSE), FUSE_TEXT);

    folder.let_go([
        attic.clone(),
        path("levels/attic.rhai"),
        path(FUSE),
        path("levels/cellar.level.json"),
    ]);
    let written = folder.save(&project).unwrap();
    assert_eq!(written.len(), 3, "{written:?}");
    for file in ["levels/attic.level.json", "levels/attic.rhai", FUSE] {
        assert!(!scratch.game().join(file).exists(), "{file}");
    }
    assert!(folder.unsaved(&project).is_empty());
    let last = deletion(&project, &path("levels/cellar.level.json")).unwrap_err();
    assert!(last.contains("the only level"), "{last}");

    project.undo().unwrap();
    project.undo().unwrap();
    folder.save(&project).unwrap();
    assert_eq!(scratch.read(FUSE), FUSE_TEXT);
    assert!(scratch.game().join("levels/attic.level.json").exists());
    let again = deletion(&project, &attic).unwrap();
    project.run(Author::Agent, "Delete", again).unwrap();
    assert!(folder.save(&project).is_err(), "one yes is for one time");
}

#[test]
fn a_setting_changes_alone_and_never_over_another_program() {
    let scratch = Scratch::new("settings");
    let (mut folder, _) = with_two_levels(&scratch);
    let set = |text: &str| Json::parse(text).unwrap();
    let about = folder.about().with(&set(
        r#"{"saving": "menu", "first_level": "levels/attic.level.json"}"#,
    ));
    folder.change_about(about.unwrap()).unwrap();
    let (again, _) = ProjectFolder::open(&scratch.game(), Kinds::engine()).unwrap();
    assert_eq!(again.about(), folder.about());
    assert_eq!(again.about().saving, Some(Saving::Menu));
    assert!(scratch.read("tickora.json").contains("\"mine\": 7"));
    let usual = folder.about().with(&set(r#"{"saving": null}"#)).unwrap();
    assert_eq!(usual.saving, None);
    for bad in [
        r#"{"mine": 8}"#,
        r#"{"saving": "never"}"#,
        r#"{"name": null}"#,
        r#"{"format": "x"}"#,
        "[]",
    ] {
        assert!(folder.about().with(&set(bad)).is_err(), "{bad}");
    }
    let other = r#"{"format": "tickora-project 0", "name": "By another"}"#;
    scratch.write("tickora.json", other);
    assert!(folder.change_about(usual).is_err());
    assert_eq!(scratch.read("tickora.json"), other);
}

const STORE: &str = "levels/store.level.json";
const STORE_SCRIPT: &str = "levels/store.rhai";
const STORE_GRAPH: &str = "levels/store.graph.json";
const GRAPH_TEXT: &str = r#"{"format": "tickora-graph 0", "functions": {}}"#;

fn rename(project: &mut Project, by: Author, file: &str, name: &str) {
    let edit = Edit::NameLevel(name.to_string());
    let commands = vec![Command::new(&path(file), edit)];
    project.run(by, "Rename", commands).unwrap();
}

fn makes_the_store(project: &mut Project, by: Author) {
    let made = copied_level(project, &path("levels/attic.level.json"), "Store").unwrap();
    let mut commands = made.commands;
    let graph = Edit::Script(Some(GRAPH_TEXT.to_string()));
    commands.push(Command::new(&path(STORE_GRAPH), graph));
    project.run(by, &made.step, commands).unwrap();
}

fn undo(folder: &mut ProjectFolder, project: &mut Project) {
    folder.was_undone(project.undo().unwrap());
}

fn are_there(scratch: &Scratch) -> [bool; 3] {
    [STORE, STORE_SCRIPT, STORE_GRAPH].map(|file| scratch.game().join(file).exists())
}

#[test]
fn a_level_that_was_made_saved_and_taken_back_goes_with_the_next_save_and_comes_back_whole() {
    for by in [Author::Person, Author::Agent] {
        let scratch = Scratch::new("taken-back");
        let (mut folder, mut project) = with_two_levels(&scratch);
        makes_the_store(&mut project, by);
        folder.save(&project).unwrap();
        let texts = [STORE, STORE_SCRIPT, STORE_GRAPH].map(|file| scratch.read(file));
        scratch.write("levels/store.tkc", "made by the game");
        undo(&mut folder, &mut project);
        rename(
            &mut project,
            Author::Person,
            "levels/attic.level.json",
            "Mine",
        );
        project.undo().unwrap();
        project.redo().unwrap();
        folder.save(&project).unwrap();
        assert_eq!(are_there(&scratch), [false; 3], "{by:?}");
        assert!(scratch.read("levels/attic.level.json").contains("Mine"));
        assert!(scratch.game().join("levels/store.tkc").exists());
        assert!(folder.unsaved(&project).is_empty());

        makes_the_store(&mut project, by);
        folder.save(&project).unwrap();
        undo(&mut folder, &mut project);
        folder.save(&project).unwrap();
        folder.was_redone(project.redo().unwrap());
        folder.save(&project).unwrap();
        let back = [STORE, STORE_SCRIPT, STORE_GRAPH].map(|file| scratch.read(file));
        assert_eq!(back, texts);
        undo(&mut folder, &mut project);
        folder.save(&project).unwrap();
        assert_eq!(are_there(&scratch), [false; 3]);
    }
}

#[test]
fn a_level_of_the_agent_that_holds_saved_work_of_a_person_stays_and_the_way_out_is_told() {
    for (file, edit) in [
        (STORE, Edit::NameLevel("Mine".to_string())),
        (
            STORE_SCRIPT,
            Edit::Script(Some("fn b(me, who) {}".to_string())),
        ),
    ] {
        let scratch = Scratch::new("others-work");
        let (mut folder, mut project) = with_two_levels(&scratch);
        makes_the_store(&mut project, Author::Agent);
        folder.save(&project).unwrap();
        let work = vec![Command::new(&path(file), edit)];
        project.run(Author::Person, "Work", work).unwrap();
        folder.save(&project).unwrap();
        undo(&mut folder, &mut project);
        undo(&mut folder, &mut project);
        let told = folder.save(&project).unwrap_err();
        for words in [
            STORE,
            "work of somebody else",
            "Redo",
            "delete the file itself",
            "tickora_delete_file",
        ] {
            assert!(told.contains(words), "{told}");
        }
        assert_eq!(are_there(&scratch), [true; 3]);

        project.redo().unwrap();
        folder.save(&project).unwrap();
        undo(&mut folder, &mut project);
        folder.save(&project).unwrap();
        assert_eq!(are_there(&scratch), [false; 3], "his work was not in it");
    }
}

#[test]
fn work_of_a_person_that_was_never_saved_does_not_hold_the_level_of_the_agent() {
    let scratch = Scratch::new("unsaved-work");
    let (mut folder, mut project) = with_two_levels(&scratch);
    makes_the_store(&mut project, Author::Agent);
    folder.save(&project).unwrap();
    rename(&mut project, Author::Person, STORE, "Mine");
    undo(&mut folder, &mut project);
    undo(&mut folder, &mut project);
    folder.save(&project).unwrap();
    assert_eq!(are_there(&scratch), [false; 3]);
}

#[test]
fn deleting_the_file_by_hand_or_agreeing_to_it_ends_the_refusal() {
    for by_hand in [true, false] {
        let scratch = Scratch::new("way-out");
        let (mut folder, mut project) = with_two_levels(&scratch);
        makes_the_store(&mut project, Author::Agent);
        rename(&mut project, Author::Person, STORE, "Mine");
        folder.save(&project).unwrap();
        undo(&mut folder, &mut project);
        undo(&mut folder, &mut project);
        folder.save(&project).unwrap_err();
        assert!(folder.is_only_on_the_disk(&project, &path(STORE)));
        if by_hand {
            fs::remove_file(scratch.game().join(STORE)).unwrap();
        } else {
            folder.let_go([path(STORE)]);
        }
        folder.save(&project).unwrap();
        assert_eq!(are_there(&scratch), [false; 3]);
        assert!(!folder.is_only_on_the_disk(&project, &path(STORE)));
    }
}

#[test]
fn a_level_that_was_there_or_was_changed_outside_is_not_taken() {
    let scratch = Scratch::new("not-ours");
    let (mut folder, mut project) = with_two_levels(&scratch);
    makes_the_store(&mut project, Author::Agent);
    folder.save(&project).unwrap();
    let theirs = scratch.read(STORE).replace("Store", "Theirs");
    scratch.write(STORE, &theirs);
    undo(&mut folder, &mut project);
    let told = folder.save(&project).unwrap_err();
    assert!(told.contains("another program changed"), "{told}");
    assert_eq!(scratch.read(STORE), theirs);
    folder.look_outside(&project);
    let outside = folder.look_outside(&project);
    assert_eq!(outside.clashes().len(), 1, "the person is asked");
    let (mut asked, mut answered) = (folder.clone(), project.clone());
    asked
        .take_outside(&mut answered, outside.clone(), Keep::Theirs)
        .unwrap();
    assert_eq!(answered.level(&path(STORE)).unwrap().name, "Theirs");
    folder
        .take_outside(&mut project, outside, Keep::Mine)
        .unwrap();
    let told = folder.save(&project).unwrap_err();
    assert!(told.contains("it was there before"), "{told}");
    assert_eq!(scratch.read(STORE), theirs);

    let (mut folder, mut project) = ProjectFolder::open(&scratch.game(), Kinds::engine()).unwrap();
    let gone = vec![Command::new(&path(STORE), Edit::DeleteFile)];
    project.run(Author::Person, "Delete", gone).unwrap();
    let told = folder.save(&project).unwrap_err();
    assert!(told.contains("it was there before"), "{told}");
}

#[test]
fn a_file_with_the_same_bytes_that_was_there_already_is_not_ours() {
    let scratch = Scratch::new("same-bytes");
    let (mut folder, mut project) = with_two_levels(&scratch);
    makes_the_store(&mut project, Author::Agent);
    let same = project.level(&path(STORE)).unwrap().write();
    scratch.write(STORE, &same);
    folder.save(&project).unwrap();
    undo(&mut folder, &mut project);
    folder.save(&project).unwrap_err();
    assert_eq!(scratch.read(STORE), same);
}

#[test]
fn the_level_the_game_starts_in_stays_until_another_is_named() {
    let scratch = Scratch::new("starts-in");
    let (mut folder, mut project) = with_two_levels(&scratch);
    makes_the_store(&mut project, Author::Agent);
    folder.save(&project).unwrap();
    let starts_in = |folder: &mut ProjectFolder, file: &str| {
        let set = Json::parse(&format!(r#"{{"first_level": "{file}"}}"#)).unwrap();
        let about = folder.about().with(&set).unwrap();
        folder.change_about(about).unwrap();
    };
    starts_in(&mut folder, STORE);
    undo(&mut folder, &mut project);
    let told = folder.save(&project).unwrap_err();
    assert!(
        told.contains("the game starts in") && told.contains("Name another first_level"),
        "{told}"
    );
    assert_eq!(are_there(&scratch), [true; 3]);
    starts_in(&mut folder, "levels/attic.level.json");
    folder.save(&project).unwrap();
    assert_eq!(are_there(&scratch), [false; 3]);
}

#[test]
fn without_a_named_first_level_the_next_by_name_is_told() {
    let scratch = Scratch::new("starts-next");
    let (mut folder, project) = with_two_levels(&scratch);
    let [attic, cellar] = ["levels/attic.level.json", "levels/cellar.level.json"].map(path);
    let told = folder.start_without(&project, &attic).unwrap();
    assert!(told.contains("the game starts in levels/cellar"), "{told}");
    assert_eq!(folder.start_without(&project, &cellar), None);
    let set = Json::parse(r#"{"first_level": "levels/cellar.level.json"}"#).unwrap();
    let about = folder.about().with(&set).unwrap();
    folder.change_about(about).unwrap();
    let told = folder.start_without(&project, &cellar).unwrap();
    assert!(told.contains("does not start"), "{told}");
    assert_eq!(folder.start_without(&project, &attic), None);
}

#[test]
fn a_deletion_nobody_agreed_to_does_not_live_on_an_older_yes() {
    let scratch = Scratch::new("older-yes");
    let (mut folder, mut project) = with_two_levels(&scratch);
    let attic = path("levels/attic.level.json");
    let deletes = |project: &mut Project| {
        let commands = deletion(project, &attic).unwrap();
        project.run(Author::Agent, "Delete", commands).unwrap();
    };
    deletes(&mut project);
    folder.let_go([attic.clone(), path("levels/attic.rhai")]);
    folder.save(&project).unwrap();
    undo(&mut folder, &mut project);
    folder.save(&project).unwrap();
    deletes(&mut project);
    folder.save(&project).unwrap_err();
    undo(&mut folder, &mut project);
    folder.was_redone(project.redo().unwrap());
    folder.save(&project).unwrap_err();
    assert!(scratch.game().join("levels/attic.level.json").exists());
}

#[test]
fn a_new_level_with_the_name_of_a_deleted_one_can_be_taken_back() {
    let scratch = Scratch::new("same-name");
    let (mut folder, mut project) = with_two_levels(&scratch);
    let attic = path("levels/attic.level.json");
    let commands = deletion(&project, &attic).unwrap();
    project.run(Author::Agent, "Delete", commands).unwrap();
    folder.let_go([attic.clone(), path("levels/attic.rhai")]);
    folder.save(&project).unwrap();
    let new = vec![Command::new(&attic, Edit::CreateFile(Level::new("Attic")))];
    project.run(Author::Agent, "New", new).unwrap();
    folder.save(&project).unwrap();
    undo(&mut folder, &mut project);
    folder.save(&project).unwrap();
    assert!(!scratch.game().join("levels/attic.level.json").exists());
    undo(&mut folder, &mut project);
    folder.save(&project).unwrap();
    assert!(scratch.game().join("levels/attic.level.json").exists());
}

#[test]
#[test]
fn a_project_names_the_font_of_its_words() {
    let read = |rest: &str| {
        let text = format!(r#"{{"format": "tickora-project 0", "name": "Mine"{rest}}}"#);
        ProjectFile::read(text.as_bytes())
    };
    assert_eq!(read("").unwrap().font, None);
    for file in ["fonts/House.ttf", "fonts/old/House.otf"] {
        let about = read(&format!(r#", "font": "{file}""#)).unwrap();
        assert_eq!(about.font.as_ref().unwrap().as_str(), file);
        assert_eq!(ProjectFile::read(about.write().as_bytes()), Ok(about));
    }
    for file in ["House.ttf", "fonts/House.woff2", "fonts/../House.ttf"] {
        let error = read(&format!(r#", "font": "{file}""#)).unwrap_err();
        assert!(error.to_string().contains("font"), "{error}");
    }
}
