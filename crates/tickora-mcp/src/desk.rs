use std::collections::BTreeSet;
use std::fs;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use tickora_assets::AssetSet;
use tickora_core::path::AssetPath;
use tickora_core::rng::Rng;
use tickora_level::{Lens, LevelView, Source};
use tickora_project::folder::ASSET_FOLDER;
use tickora_project::{Author, Command, Kinds, Level, Project, ProjectFolder, Step};

const NOT_YOURS: &str = "a person made it, so only a person may";

#[derive(Default)]
pub struct Desk(Option<OpenProject>);

pub struct OpenProject {
    pub shown: String,
    pub folder: ProjectFolder,
    pub project: Project,
    pub rng: Rng,
    assets: Assets,
}

#[derive(Default)]
struct Assets {
    files: Vec<(PathBuf, u64, Option<SystemTime>)>,
    set: AssetSet,
    problem: Option<String>,
}

fn list_files(folder: &Path, files: &mut Vec<(PathBuf, u64, Option<SystemTime>)>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(about) = entry.metadata() else {
            continue;
        };
        if about.is_dir() {
            list_files(&entry.path(), files);
        } else {
            files.push((entry.path(), about.len(), about.modified().ok()));
        }
    }
}

impl Assets {
    fn refresh(&mut self, root: &Path) {
        let folder = root.join(ASSET_FOLDER);
        let mut files = Vec::new();
        list_files(&folder, &mut files);
        files.sort();
        if files == self.files {
            return;
        }
        let read = if files.is_empty() {
            Ok(AssetSet::default())
        } else {
            read_inside(root, &folder)
        };
        let (set, problem) = match read {
            Ok(set) => (set, None),
            Err(problem) => (AssetSet::default(), Some(problem)),
        };
        *self = Assets {
            files,
            set,
            problem,
        };
    }
}

fn read_inside(root: &Path, folder: &Path) -> Result<AssetSet, String> {
    let real = |path: &Path| path.canonicalize().map_err(|error| error.to_string());
    if !real(folder)?.starts_with(real(root)?) {
        return Err(format!(
            "{ASSET_FOLDER} is a link that leaves the project folder"
        ));
    }
    AssetSet::from_folder(folder)
        .map(AssetSet::with_normal_maps)
        .map_err(|error| error.to_string())
}

impl Desk {
    pub fn open(
        &mut self,
        shown: &str,
        root: &Path,
        create: Option<&str>,
        discard: bool,
    ) -> Result<&mut OpenProject, String> {
        if let Some(open) = &self.0 {
            let unsaved = open.folder.unsaved(&open.project);
            if !unsaved.is_empty() && !discard {
                return Err(format!(
                    "the open project {:?} has unsaved changes in {}; save them, or open with discard true to drop them",
                    open.shown,
                    list(&unsaved)
                ));
            }
        }
        let (folder, project) = match create {
            Some(name) => ProjectFolder::create(root, name, Kinds::engine())?,
            None => ProjectFolder::open(root, Kinds::engine())?,
        };
        Ok(self.0.insert(OpenProject {
            shown: shown.to_string(),
            folder,
            project,
            rng: Rng::from_seed(RandomState::new().build_hasher().finish()),
            assets: Assets::default(),
        }))
    }

    pub fn project(&mut self) -> Result<&mut OpenProject, String> {
        self.0
            .as_mut()
            .ok_or_else(|| "no project is open; call tickora_open_project first".to_string())
    }
}

pub fn list(files: &[AssetPath]) -> String {
    let files: Vec<&str> = files.iter().map(AssetPath::as_str).collect();
    files.join(", ")
}

impl OpenProject {
    pub fn file(&self, wanted: Option<&str>) -> Result<AssetPath, String> {
        let levels = || self.project.levels().map(|(file, _)| file);
        let Some(wanted) = wanted else {
            let first = self.folder.about().first_level.as_ref();
            return first
                .filter(|file| self.project.level(file).is_some())
                .or_else(|| levels().next())
                .cloned()
                .ok_or_else(|| "this project has no levels".to_string());
        };
        levels()
            .find(|file| file.as_str() == wanted)
            .cloned()
            .ok_or_else(|| {
                let known: Vec<AssetPath> = levels().cloned().collect();
                format!("there is no level {wanted:?}; there is {}", list(&known))
            })
    }

    pub fn level(&self, file: &AssetPath) -> Result<&Level, String> {
        self.project
            .level(file)
            .ok_or_else(|| format!("there is no level {file}"))
    }

    pub fn run(&mut self, name: &str, commands: Vec<Command>) -> Result<bool, String> {
        self.project
            .run(Author::Agent, name, commands)
            .map(|step| step.is_some())
            .map_err(|refusal| refusal.to_string())
    }

    pub fn undo(&mut self) -> Result<&Step, String> {
        may_take(self.project.done().next_back(), "undo")?;
        self.project.undo().ok_or_else(|| nothing("undo"))
    }

    pub fn redo(&mut self) -> Result<&Step, String> {
        may_take(self.project.undone().next(), "redo")?;
        self.project.redo().ok_or_else(|| nothing("redo"))
    }

    pub fn save(&mut self) -> Result<Vec<AssetPath>, String> {
        self.folder.save(&self.project)
    }

    pub fn view(&mut self, file: &AssetPath, lens: Lens) -> Result<LevelView, String> {
        self.assets.refresh(self.folder.root());
        let source = Source {
            level: self.level(file)?,
            kinds: self.project.kinds(),
            assets: &self.assets.set,
            hidden: &BTreeSet::new(),
        };
        Ok(LevelView::new(source, lens))
    }

    pub fn asset_problem(&self) -> Option<&str> {
        self.assets.problem.as_deref()
    }
}

fn nothing(what: &str) -> String {
    format!("there is nothing to {what}")
}

fn may_take(step: Option<&Step>, what: &str) -> Result<(), String> {
    match step {
        None => Err(nothing(what)),
        Some(step) if step.by() == Author::Agent => Ok(()),
        Some(step) => Err(format!(
            "the step to {what} is {:?}; {NOT_YOURS} {what} it",
            step.name()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tickora_project::Edit;

    #[test]
    fn the_agent_takes_back_only_its_own_last_step() {
        let mut desk = Desk::default();
        let nowhere = Path::new("a-folder-that-is-not-there");
        let open = desk.open("room", nowhere, Some("Room"), false).unwrap();
        assert_eq!(open.undo().unwrap_err(), "there is nothing to undo");
        let file = open.file(None).unwrap();
        let rename = |name: &str| vec![Command::new(&file, Edit::NameLevel(name.to_string()))];
        assert_eq!(open.run("Agent's", rename("One")), Ok(true));
        open.project
            .run(Author::Person, "Person's", rename("Two"))
            .unwrap();
        let error = open.undo().err().unwrap();
        assert!(error.contains("Person's"), "{error}");
        assert_eq!(open.level(&file).unwrap().name, "Two");
        open.project.undo().unwrap();
        assert!(open.redo().is_err());
        assert_eq!(open.undo().unwrap().name(), "Agent's");
        assert_eq!(open.redo().unwrap().name(), "Agent's");
    }
}
