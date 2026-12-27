use std::fs;
use std::path::{Path, PathBuf};

use tickora_core::path::AssetPath;
use tickora_project::{
    Author, Command, Edit, Hundredths, Kinds, Level, Object, ObjectId, Project, ProjectFile,
    ProjectFolder, Saving, WhileReading, level_file, level_name,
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
