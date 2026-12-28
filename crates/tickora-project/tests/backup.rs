use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command as Program, Stdio};
use std::time::{Duration, Instant};

use tickora_core::path::AssetPath;
use tickora_project::{
    Author, BACKUP_FOLDER, Backup, Backups, By, Command, Edit, Hundredths, Keep, Kinds, Level,
    Object, ObjectId, Project, ProjectFolder, Why,
};

const LEVELS: [&str; 3] = [
    "levels/a.level.json",
    "levels/b.level.json",
    "levels/c.level.json",
];
const SCRIPT: &str = "scripts/doors.rhai";
const WORDS: &str = "languages/es.json";
const WRITES_IN: &str = "TICKORA_BACKUP_TEST_WRITES_IN";
const OBJECTS: usize = 400;
const KILLED: u64 = 12;
const PATIENCE: Duration = Duration::from_secs(60);

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let name = format!("tickora-backup-{name}-{}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&root);
        let scratch = Scratch(root);
        scratch.write(
            "tickora.json",
            "{\"format\": \"tickora-project 0\", \"name\": \"Test\"}",
        );
        for file in LEVELS {
            scratch.write(file, &Level::new("First").write());
        }
        scratch.write(SCRIPT, "first");
        scratch.write(WORDS, "{}");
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

    fn open(&self) -> (ProjectFolder, Project, Backups) {
        let (folder, project) = ProjectFolder::open(&self.0, Kinds::engine()).unwrap();
        (folder, project, Backups::open(&self.0).unwrap())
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

fn writes(project: &mut Project, text: &str) {
    let script = Edit::Script(Some(text.to_string()));
    let mut commands = vec![Command::new(&path(SCRIPT), script)];
    for file in LEVELS {
        let name = Edit::NameLevel(text.to_string());
        commands.push(Command::new(&path(file), name));
    }
    project.run(Author::Person, "Write", commands).unwrap();
}

fn names(files: &[(AssetPath, Vec<u8>)]) -> Vec<&str> {
    files.iter().map(|(file, _)| file.as_str()).collect()
}

fn whys(backups: &Backups) -> Vec<Why> {
    let all = backups.all().unwrap();
    all.iter().map(Backup::why).collect()
}

#[test]
fn only_what_changed_since_the_last_copy_is_copied() {
    let scratch = Scratch::new("changed");
    let (folder, mut project, mut backups) = scratch.open();
    let first = backups.keep(Why::Opened, folder.all_on_disk()).unwrap();
    assert_eq!(first.unwrap().read_files().unwrap().len(), 6);
    let again = backups.keep(Why::Play, folder.as_they_are(&project));
    assert_eq!(again, Ok(None));
    let script = Edit::Script(Some("second".to_string()));
    let command = Command::new(&path(SCRIPT), script);
    project.run(Author::Person, "Write", vec![command]).unwrap();
    let second = backups.keep(Why::Play, folder.as_they_are(&project));
    let second = second.unwrap().unwrap().read_files().unwrap();
    assert_eq!(names(&second), [SCRIPT]);
    assert_eq!(second[0].1, b"second");
    let mut later = Backups::open(&scratch.0).unwrap();
    let same = later.keep(Why::Play, folder.as_they_are(&project));
    assert_eq!(same, Ok(None));
    let ignored = scratch.0.join(BACKUP_FOLDER).join(".gitignore");
    assert_eq!(fs::read_to_string(ignored).unwrap(), "*\n");
}

#[test]
fn unsaved_work_is_one_copy_that_goes_when_it_is_saved() {
    let scratch = Scratch::new("unsaved");
    let (mut folder, mut project, mut backups) = scratch.open();
    for text in ["one", "two"] {
        writes(&mut project, text);
        backups
            .keep_unsaved(&folder.unsaved_work(&project))
            .unwrap();
        assert_eq!(whys(&backups), [Why::Unsaved]);
    }
    assert!(backups.never_saved().unwrap().is_empty());
    let next = Backups::open(&scratch.0).unwrap();
    assert_eq!(next.never_saved().unwrap().len(), 1);
    folder.save(&project).unwrap();
    backups
        .keep_unsaved(&folder.unsaved_work(&project))
        .unwrap();
    assert!(whys(&backups).is_empty());
    writes(&mut project, "three");
    backups
        .leave_unsaved(&folder.unsaved_work(&project))
        .unwrap();
    assert_eq!(whys(&backups), [Why::Left]);
}

#[test]
fn work_never_saved_comes_back_as_one_step_and_newer_work_on_the_disk_is_a_clash() {
    let scratch = Scratch::new("comes-back");
    let (folder, mut project, mut backups) = scratch.open();
    writes(&mut project, "mine");
    backups
        .keep_unsaved(&folder.unsaved_work(&project))
        .unwrap();
    drop((folder, project, backups));
    let newer = Level::new("Newer").write();
    scratch.write(LEVELS[1], &newer);

    let (mut folder, mut project, backups) = scratch.open();
    let work = backups.never_saved().unwrap()[0].unsaved_work().unwrap();
    let before = folder.as_they_are(&project);
    let plan = folder.plan_to_bring_back(&project, &work, Keep::Mine);
    let plan = plan.unwrap();
    let clashes: Vec<(&str, &str)> = plan
        .clashes()
        .iter()
        .map(|clash| (clash.file.as_str(), clash.mine.as_str()))
        .collect();
    assert_eq!(clashes, [(LEVELS[1], "\"Newer\"")]);
    assert_eq!(
        folder.bring_back(&mut project, plan, "Bring back"),
        Ok(true)
    );
    assert_eq!(project.done().len(), 1);
    assert_eq!(project.level(&path(LEVELS[0])).unwrap().name, "mine");
    assert_eq!(project.level(&path(LEVELS[1])).unwrap().name, "Newer");
    assert_eq!(scratch.read(LEVELS[1]), newer);
    assert_eq!(scratch.read(SCRIPT), "first");
    project.undo().unwrap();
    assert_eq!(folder.as_they_are(&project), before);
}

#[test]
fn a_file_without_steps_is_written_when_it_is_brought_back_unless_it_just_changed() {
    let scratch = Scratch::new("words");
    let (mut folder, mut project, mut backups) = scratch.open();
    let first = backups.keep(Why::Opened, folder.all_on_disk());
    let first = first.unwrap().unwrap().unsaved_work().unwrap();
    let plan = |folder: &ProjectFolder, project: &Project| {
        folder.plan_to_bring_back(project, &first, Keep::Mine)
    };
    assert!(plan(&folder, &project).unwrap().is_empty());
    scratch.write(WORDS, "{ }");
    let outside = folder.look_outside(&project);
    folder
        .take_outside(&mut project, outside, Keep::Mine)
        .unwrap();
    let back = plan(&folder, &project).unwrap();
    let files: Vec<&str> = back.written_at_once().map(AssetPath::as_str).collect();
    assert_eq!(files, [WORDS]);
    scratch.write(WORDS, "{  }");
    assert!(
        folder
            .bring_back(&mut project, back.clone(), "Back")
            .is_err()
    );
    assert_eq!(scratch.read(WORDS), "{  }");
    scratch.write(WORDS, "{ }");
    assert_eq!(folder.bring_back(&mut project, back, "Back"), Ok(true));
    assert_eq!(scratch.read(WORDS), "{}");
    assert!(folder.look_outside(&project).is_empty());
}

#[test]
fn thinning_takes_only_old_backups_and_nothing_a_person_put_there() {
    let scratch = Scratch::new("thinning");
    let all = scratch.0.join(BACKUP_FOLDER);
    let old = |day: usize| all.join(format!("2020-01-{day:02}_10-00-00_before-saving"));
    for day in 1..=25 {
        fs::create_dir_all(old(day).join("scripts")).unwrap();
        fs::write(old(day).join(SCRIPT), format!("{day}")).unwrap();
    }
    let mine = [
        all.join("mine"),
        all.join("2020-01-01_10-00-00_keep-this"),
        scratch.0.join("work/editor/play"),
    ];
    for folder in &mine {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join("note.txt"), "keep").unwrap();
    }
    fs::write(all.join("2020-01-02_10-00-00_before-play"), "a file").unwrap();
    let (folder, _, mut backups) = scratch.open();
    backups.keep(Why::Opened, folder.all_on_disk()).unwrap();
    let left: Vec<usize> = (1..=25).filter(|day| old(*day).exists()).collect();
    assert_eq!(left, (7..=25).collect::<Vec<usize>>());
    assert!(mine.iter().all(|folder| folder.join("note.txt").exists()));
    assert!(all.join("2020-01-02_10-00-00_before-play").exists());
    assert_eq!(scratch.read(SCRIPT), "first");
}

#[test]
#[cfg(windows)]
fn an_old_backup_that_another_program_holds_stops_no_new_one() {
    use std::os::windows::fs::OpenOptionsExt;
    let scratch = Scratch::new("held");
    let old = |day: usize| {
        let name = format!("{BACKUP_FOLDER}/2020-01-{day:02}_10-00-00_before-saving/{SCRIPT}");
        scratch.0.join(name)
    };
    for day in 1..=25 {
        fs::create_dir_all(old(day).parent().unwrap()).unwrap();
        fs::write(old(day), format!("{day}")).unwrap();
    }
    let held = fs::File::options().read(true).share_mode(0).open(old(1));
    let held = held.unwrap();
    let (folder, _, mut backups) = scratch.open();
    let kept = backups.keep(Why::BringBack, folder.all_on_disk());
    assert!(kept.unwrap().is_some());
    assert!(old(1).exists() && !old(2).exists());
    drop(held);
    scratch.write(SCRIPT, "second");
    let (folder, _, mut backups) = scratch.open();
    backups.keep(Why::Save, folder.all_on_disk()).unwrap();
    assert!(!old(1).exists());
}

fn big_level(name: &str) -> Level {
    let kinds = Kinds::engine();
    let mut level = Level::new(name);
    for number in 0..OBJECTS {
        let id = ObjectId::new(&format!("point_light-{number:04}")).unwrap();
        let lamp = Object::new(id, "point_light", [Hundredths::ZERO; 3]);
        level.insert(&kinds, lamp).unwrap();
    }
    level
}

#[test]
#[ignore = "it writes until the test below kills it"]
fn it_saves_and_backs_up_until_it_is_killed() {
    let Some(root) = std::env::var_os(WRITES_IN) else {
        return;
    };
    let root = PathBuf::from(root);
    let (mut folder, mut project) = ProjectFolder::open(&root, Kinds::engine()).unwrap();
    let mut backups = Backups::open(&root).unwrap();
    let start = Instant::now();
    let mut turn = 0;
    while start.elapsed() < PATIENCE {
        turn += 1;
        writes(&mut project, &format!("turn {turn}"));
        backups
            .keep_unsaved(&folder.unsaved_work(&project))
            .unwrap();
        backups.keep(Why::Save, folder.all_on_disk()).unwrap();
        folder.save(&project).unwrap();
        backups.keep_unsaved(&[]).unwrap();
        fs::write(root.join("turn"), turn.to_string()).unwrap();
    }
}

fn is_whole(root: &Path) {
    let (folder, _) = ProjectFolder::open(root, Kinds::engine()).unwrap();
    for file in LEVELS {
        let bytes = fs::read(root.join(file)).unwrap();
        let level = Level::read(&Kinds::engine(), &bytes).unwrap();
        assert_eq!(level.objects().len(), OBJECTS, "{file}");
    }
    assert!(!folder.all_on_disk().is_empty());
}

#[test]
fn a_program_killed_while_it_writes_leaves_no_half_file_and_no_half_backup() {
    let scratch = Scratch::new("killed");
    for file in LEVELS {
        scratch.write(file, &big_level("turn 0").write());
    }
    for round in 0..KILLED {
        let _ = fs::remove_file(scratch.0.join("turn"));
        let mut writer = Program::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact"])
            .arg("it_saves_and_backs_up_until_it_is_killed")
            .env(WRITES_IN, &scratch.0)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let start = Instant::now();
        while !scratch.0.join("turn").exists() && start.elapsed() < PATIENCE {
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(round * 13));
        let was_running = writer.try_wait().unwrap().is_none();
        writer.kill().unwrap();
        writer.wait().unwrap();
        assert!(was_running, "it ended by itself");
        is_whole(&scratch.0);
        let backups = Backups::open(&scratch.0).unwrap();
        for backup in backups.all().unwrap() {
            for (file, bytes) in backup.read_files().unwrap() {
                if file.as_str().ends_with(".level.json") {
                    let level = Level::read(&Kinds::engine(), &bytes).unwrap();
                    assert_eq!(level.objects().len(), OBJECTS, "{file}");
                }
            }
        }
    }
}

fn copies(by: By, text: &str) -> Vec<(By, AssetPath, Vec<u8>)> {
    vec![(by, path(SCRIPT), text.as_bytes().to_vec())]
}

#[test]
fn what_only_an_agent_s_backup_holds_is_copied_again_for_the_person() {
    let scratch = Scratch::new("whose");
    let (_, _, mut backups) = scratch.open();
    let mut keep = |by| backups.keep_by(Why::Save, copies(by, "same")).unwrap();
    assert_eq!(keep(By::Agent).unwrap().by(), By::Agent);
    assert_eq!(keep(By::Agent), None);
    assert_eq!(keep(By::Person).unwrap().by(), By::Person);
    assert_eq!(keep(By::Agent), None);
    assert_eq!(keep(By::Person), None);
}

#[test]
fn the_last_version_of_the_person_stays_behind_any_number_of_newer_backups() {
    let scratch = Scratch::new("last-version");
    let (_, _, mut backups) = scratch.open();
    let first = backups.keep_by(Why::Save, copies(By::Person, "mine"));
    let first = first.unwrap().unwrap();
    backups
        .keep_by(Why::Save, copies(By::Agent, "theirs"))
        .unwrap();
    for turn in 0..30 {
        let words = vec![(By::Person, path(WORDS), format!("{turn}").into_bytes())];
        backups.keep_by(Why::Save, words).unwrap();
    }
    let all = backups.all().unwrap();
    assert!(all.contains(&first));
    assert!(all.len() < 30, "{} are left", all.len());
}
