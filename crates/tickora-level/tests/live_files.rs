use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tickora_core::path::AssetPath;
use tickora_level::{MakesReady, News, ProjectAssets};
use tickora_render::Image;

const PATIENCE: Duration = Duration::from_secs(60);
const CRATES: &str = "meshes/crates.glb";
const FLOOR: &str = "meshes/floor.glb";
const PAINT: &str = "textures/paint.png";

fn starter(file: &str) -> PathBuf {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/starter/assets");
    assets.join(file)
}

fn painted(level: u8) -> Vec<u8> {
    let image = Image {
        width: 8,
        height: 8,
        pixels: [level, 0, 0, 255].repeat(64),
    };
    image.to_png().unwrap()
}

struct Project {
    root: PathBuf,
    assets: ProjectAssets,
    prepared: Arc<Mutex<Vec<usize>>>,
}

impl Project {
    fn new(name: &str) -> Project {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("live-files-{name}"));
        let _ = fs::remove_dir_all(&root);
        for folder in ["meshes", "textures"] {
            fs::create_dir_all(root.join("assets").join(folder)).unwrap();
        }
        let prepared: Arc<Mutex<Vec<usize>>> = Arc::default();
        let tells = prepared.clone();
        let makes_ready: MakesReady =
            Arc::new(move |pictures| tells.lock().unwrap().push(pictures.len()));
        let mut project = Project {
            root,
            assets: ProjectAssets::default(),
            prepared,
        };
        for file in [CRATES, FLOOR] {
            project.write(file, &fs::read(starter(file)).unwrap());
        }
        project.write(PAINT, &painted(10));
        project.assets.refresh(&project.root);
        project.assets.read_in_the_background(Some(makes_ready));
        project
    }

    fn write(&self, file: &str, bytes: &[u8]) {
        fs::write(self.root.join("assets").join(file), bytes).unwrap();
    }

    fn news(&mut self) -> News {
        let start = Instant::now();
        while start.elapsed() < PATIENCE {
            if let Some(news) = self.assets.look(&self.root, Box::new(|| {})) {
                return news;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("nothing new came");
    }

    fn nothing_comes(&mut self) {
        for _ in 0..5 {
            assert_eq!(self.assets.look(&self.root, Box::new(|| {})), None);
            assert_eq!(self.assets.finish(&self.root), None);
        }
    }

    fn mesh(&self, file: &str) -> Option<Arc<tickora_render::Mesh>> {
        let file = AssetPath::new(file).unwrap();
        self.assets.set().mesh_in(&file).ok().cloned()
    }

    fn paint(&self) -> Arc<Image> {
        self.assets.set().textures["paint"].image.clone()
    }
}

fn files(news: &News) -> Vec<&str> {
    news.files.iter().map(AssetPath::as_str).collect()
}

#[test]
fn only_what_changed_is_new_and_the_old_picture_is_let_go() {
    let mut project = Project::new("only");
    project.nothing_comes();
    let before = [CRATES, FLOOR].map(|file| project.mesh(file).unwrap());
    let old = Arc::downgrade(&project.paint());
    project.write(PAINT, &painted(200));
    assert_eq!(files(&project.news()), [PAINT]);
    assert_eq!(project.paint().pixels[0], 200);
    assert!(old.upgrade().is_none());
    assert_eq!(*project.prepared.lock().unwrap(), [1]);
    for (file, before) in [CRATES, FLOOR].into_iter().zip(before) {
        assert!(Arc::ptr_eq(&before, &project.mesh(file).unwrap()), "{file}");
    }
    project.nothing_comes();
}

#[test]
fn a_broken_file_keeps_the_last_good_one_and_a_deleted_one_is_missing() {
    let mut project = Project::new("broken");
    let whole = fs::read(starter(CRATES)).unwrap();
    let good = project.mesh(CRATES).unwrap();
    project.write(CRATES, &whole[..whole.len() / 2]);
    let news = project.news();
    assert_eq!(news.broken.len(), 1, "{news:?}");
    assert!(news.broken[0].contains("the last good one"), "{news:?}");
    assert!(Arc::ptr_eq(&good, &project.mesh(CRATES).unwrap()));

    project.write(PAINT, b"\x89PNG");
    let news = project.news();
    assert_eq!(news.broken.len(), 1, "{news:?}");
    assert!(news.broken[0].contains(PAINT), "{news:?}");
    assert_eq!(project.paint().pixels[0], 10);
    let kept = project.assets.warnings();
    assert_eq!(
        kept.filter(|it| it.contains("the last good one")).count(),
        2
    );

    project.write(CRATES, &fs::read(starter(FLOOR)).unwrap());
    assert_eq!(project.news().broken, Vec::<String>::new());
    let floor = project.mesh(FLOOR).unwrap();
    let mended = project.mesh(CRATES).unwrap();
    assert_eq!(mended.triangle_count(), floor.triangle_count());

    fs::remove_file(project.root.join("assets").join(CRATES)).unwrap();
    project.news();
    assert_eq!(project.mesh(CRATES), None);
}

#[test]
fn a_file_deleted_while_a_game_plays_stays_until_it_ends() {
    let mut project = Project::new("deleted");
    let good = project.mesh(CRATES).unwrap();
    project.assets.keep_deleted_files(true);
    for file in [CRATES, PAINT] {
        fs::remove_file(project.root.join("assets").join(file)).unwrap();
    }
    let news = project.news();
    assert!(news.files.is_empty(), "{news:?}");
    assert_eq!(news.broken.len(), 2, "{news:?}");
    for told in &news.broken {
        assert!(told.contains("was deleted; the last good one"), "{told}");
    }
    assert!(Arc::ptr_eq(&good, &project.mesh(CRATES).unwrap()));
    assert_eq!(project.paint().pixels[0], 10);
    project.nothing_comes();

    project.write(PAINT, &painted(90));
    let news = project.news();
    assert_eq!(files(&news), [PAINT]);
    assert!(news.broken.is_empty(), "{news:?}");
    assert_eq!(project.paint().pixels[0], 90);
    assert!(Arc::ptr_eq(&good, &project.mesh(CRATES).unwrap()));

    project.assets.keep_deleted_files(false);
    assert_eq!(files(&project.news()), [CRATES]);
    assert_eq!(project.mesh(CRATES), None);
}

#[test]
fn a_file_that_is_still_being_written_waits_until_it_rests() {
    let mut project = Project::new("restless");
    for level in 20..23 {
        project.write(PAINT, &painted(level));
        let mut longer = painted(level);
        longer.extend(vec![0; usize::from(level)]);
        project.write(PAINT, &longer);
        project.assets.look(&project.root, Box::new(|| {}));
        assert_eq!(project.assets.finish(&project.root), None);
        assert!(project.assets.is_unsettled());
    }
    project.news();
    assert_eq!(project.paint().pixels[0], 22);
    project.nothing_comes();
}

#[test]
fn a_look_goes_on_alone_and_wakes_the_window_only_when_something_changed() {
    let mut project = Project::new("alone");
    let (tells, woken) = std::sync::mpsc::channel();
    let wakes = Box::new(move || tells.send(()).unwrap());
    assert_eq!(project.assets.look(&project.root, wakes), None);
    assert!(woken.recv_timeout(Duration::from_millis(1_500)).is_err());
    project.write(PAINT, &painted(77));
    woken.recv_timeout(PATIENCE).unwrap();
    let news = project.assets.look(&project.root, Box::new(|| {})).unwrap();
    assert_eq!(files(&news), [PAINT]);
    assert_eq!(project.paint().pixels[0], 77);
}

#[test]
fn ten_saves_in_a_second_are_read_once_or_twice() {
    let mut project = Project::new("often");
    let (start, mut saves, mut reads) = (Instant::now(), 0, 0);
    while start.elapsed() < Duration::from_millis(3_000) {
        if saves < 10 && start.elapsed() >= Duration::from_millis(100) * saves {
            saves += 1;
            project.write(PAINT, &painted(100 + saves as u8));
        }
        let news = project.assets.look(&project.root, Box::new(|| {}));
        reads += u32::from(news.is_some());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!((1..=2).contains(&reads), "{reads}");
    assert_eq!(project.paint().pixels[0], 110);
}
