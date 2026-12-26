use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tickora_core::path::AssetPath;
use tickora_render::{PerspectiveCamera, Rotator};

use crate::marks::Marks;
use crate::shades::Shade;
use crate::tools::{Snap, Tools};

pub const KEPT_IN: &str = "work/editor/levels";
pub const FILE: &str = "views.json";
const FORMAT: &str = "tickora-editor-views 0";
const IGNORE_FILE: &str = ".gitignore";
const IGNORE_ALL: &str = "*\n";
const QUIET_BEFORE_SAVING: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Stand {
    location: [f64; 3],
    rotation: [f64; 3],
    fov: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Left {
    view: Shade,
    #[serde(default)]
    marks: Marks,
    grid: bool,
    icons: bool,
    place: Snap,
    angle: Snap,
    scale: Snap,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    camera: Option<Stand>,
}

#[derive(Serialize, Deserialize)]
struct Written {
    format: String,
    levels: BTreeMap<String, Left>,
}

#[derive(Default)]
pub struct Memory {
    writes: bool,
    root: Option<PathBuf>,
    levels: BTreeMap<String, Left>,
    is_saved: bool,
    changed_at: f64,
    problem: Option<String>,
    not_used: Option<String>,
}

impl Left {
    pub fn of(tools: &Tools, camera: Option<PerspectiveCamera>) -> Left {
        Left {
            view: tools.shade,
            marks: tools.marks,
            grid: tools.grid,
            icons: tools.icons,
            place: tools.place,
            angle: tools.angle,
            scale: tools.scale,
            camera: camera.map(|camera| {
                let Rotator { pitch, yaw, roll } = camera.rotation;
                Stand {
                    location: camera.location,
                    rotation: [pitch, yaw, roll],
                    fov: camera.fov,
                }
            }),
        }
    }

    pub fn give_back(&self, tools: &mut Tools) {
        tools.shade = self.view.or_lit();
        tools.marks = self.marks;
        tools.grid = self.grid;
        tools.icons = self.icons;
        for (tool, left) in [
            (&mut tools.place, self.place),
            (&mut tools.angle, self.angle),
            (&mut tools.scale, self.scale),
        ] {
            if left.step.is_finite() && left.step > 0.0 {
                *tool = left;
            }
        }
    }

    pub fn camera(&self) -> Option<PerspectiveCamera> {
        let stand = self.camera?;
        let [pitch, yaw, roll] = stand.rotation;
        PerspectiveCamera::new(stand.location, Rotator::new(pitch, yaw, roll), stand.fov).ok()
    }
}

fn read(path: &Path) -> Result<BTreeMap<String, Left>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(error.to_string()),
    };
    let written: Written = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    if written.format == FORMAT {
        Ok(written.levels)
    } else {
        Err(format!("its format is {:?}", written.format))
    }
}

impl Memory {
    pub fn writes_files(&mut self) {
        self.writes = true;
    }

    pub fn open(&mut self, root: Option<&Path>) {
        self.problem = None;
        self.save();
        let problem = self.problem.take();
        *self = Memory {
            writes: self.writes,
            root: root.map(Path::to_path_buf),
            is_saved: true,
            problem,
            ..Memory::default()
        };
        let Some(path) = self.path() else {
            return;
        };
        match read(&path) {
            Ok(levels) => self.levels = levels,
            Err(reason) => {
                self.not_used = Some(format!("{} was not used: {reason}", path.display()));
            }
        }
    }

    fn folder(&self) -> Option<PathBuf> {
        let root = self.root.as_ref().filter(|_| self.writes)?;
        Some(root.join(KEPT_IN))
    }

    fn path(&self) -> Option<PathBuf> {
        Some(self.folder()?.join(FILE))
    }

    pub fn get(&self, level: &AssetPath) -> Option<&Left> {
        self.levels.get(level.as_str())
    }

    pub fn keep(&mut self, level: &AssetPath, left: Left, now: f64) {
        if self.get(level) != Some(&left) {
            self.levels.insert(level.as_str().to_string(), left);
            self.is_saved = false;
            self.changed_at = now;
        }
    }

    pub fn save_when_quiet(&mut self, now: f64, is_busy: bool) -> Option<f64> {
        if self.is_saved || self.folder().is_none() {
            return None;
        }
        let quiet = now - self.changed_at;
        if is_busy || quiet < QUIET_BEFORE_SAVING {
            return Some((QUIET_BEFORE_SAVING - quiet).max(0.1));
        }
        self.save();
        None
    }

    pub fn save(&mut self) {
        let (false, Some(folder)) = (self.is_saved, self.folder()) else {
            return;
        };
        self.is_saved = true;
        let written = Written {
            format: FORMAT.to_string(),
            levels: self.levels.clone(),
        };
        let text = serde_json::to_string_pretty(&written).expect("the views are plain data");
        let path = folder.join(FILE);
        let saved = fs::create_dir_all(&folder)
            .and_then(|()| fs::write(folder.join(IGNORE_FILE), IGNORE_ALL))
            .map_err(|error| error.to_string())
            .and_then(|()| {
                crate::layout::replace(&path, &(text + "\n")).map_err(|error| error.to_string())
            });
        self.problem = saved
            .err()
            .map(|reason| format!("{} is not saved: {reason}", path.display()));
    }

    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref().or(self.not_used.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let name = format!("tickora-views-{name}-{}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn level(name: &str) -> AssetPath {
        AssetPath::new(&format!("levels/{name}.level.json")).unwrap()
    }

    fn opened(root: &Path) -> Memory {
        let mut memory = Memory::default();
        memory.writes_files();
        memory.open(Some(root));
        memory
    }

    #[test]
    fn each_level_gets_back_what_was_left_after_the_editor_closed() {
        let root = folder("again");
        let mut tools = Tools {
            shade: Shade::LightOnly,
            grid: false,
            ..Tools::default()
        };
        tools.place.step = 50.0;
        tools.marks.triggers = true;
        let camera =
            PerspectiveCamera::new([1.5, -2.25, 170.0], Rotator::new(-3.0, 40.0, 0.0), 90.0)
                .unwrap();
        let mut memory = opened(&root);
        memory.keep(&level("cellar"), Left::of(&tools, Some(camera)), 0.0);
        memory.keep(&level("attic"), Left::of(&Tools::default(), None), 0.0);
        memory.save();
        assert_eq!(memory.problem(), None);

        let memory = opened(&root);
        let mut back = Tools::default();
        let left = memory.get(&level("cellar")).unwrap();
        left.give_back(&mut back);
        assert_eq!(back, tools);
        assert_eq!(left.camera(), Some(camera));
        memory.get(&level("attic")).unwrap().give_back(&mut back);
        assert_eq!(back, Tools::default());
        assert!(memory.get(&level("roof")).is_none());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn nothing_is_written_while_things_move_or_without_leave() {
        let root = folder("quiet");
        let left = Left::of(&Tools::default(), None);
        let mut silent = Memory::default();
        silent.open(Some(&root));
        silent.keep(&level("cellar"), left, 0.0);
        silent.save();
        assert!(!root.join(KEPT_IN).exists());

        let mut memory = opened(&root);
        assert_eq!(memory.save_when_quiet(0.0, false), None);
        memory.keep(&level("cellar"), left, 1.0);
        assert!(memory.save_when_quiet(1.2, false).is_some());
        assert!(memory.save_when_quiet(9.0, true).is_some());
        assert!(!root.join(KEPT_IN).exists());
        assert_eq!(memory.save_when_quiet(9.0, false), None);
        assert!(root.join(KEPT_IN).join(FILE).exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_file_that_cannot_be_read_is_told_and_not_used() {
        let root = folder("broken");
        fs::create_dir_all(root.join(KEPT_IN)).unwrap();
        fs::write(root.join(KEPT_IN).join(FILE), "{").unwrap();
        let mut memory = opened(&root);
        assert!(memory.problem().unwrap().contains("was not used"));
        assert!(memory.get(&level("cellar")).is_none());
        memory.keep(&level("cellar"), Left::of(&Tools::default(), None), 0.0);
        memory.save();
        assert!(memory.problem().unwrap().contains("was not used"));
        fs::remove_dir_all(&root).unwrap();
    }
}
