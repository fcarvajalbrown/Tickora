use std::collections::BTreeSet;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::Path;

use tickora_core::path::AssetPath;
use tickora_core::rng::Rng;
use tickora_level::{NOTHING_ADDED, ProjectAssets, Source};
use tickora_link::{Client, Content, Failed, Found, LinkFile, State};
use tickora_project::{
    Author, Command, Kinds, Level, ObjectId, Project, ProjectFolder, SCRIPT_ENDING, Step,
};

const NOT_YOURS: &str = "a person made it, so only a person may";
const HANDED_OVER: &str = "Changes from before the editor opened";
const JOINED: &str = "An editor has this project open: changes show there at once, both share its list of steps, and tickora_save_project saves through it";
const CLOSED: &str = "The editor was closed. This is the project as its files on disk have it; what was not saved went with the person's answer at closing";
const CRASHED: &str = "The editor stopped without closing. Its levels as of the last call are kept here as unsaved changes, and tickora_save_project writes them";
const MAYBE: &str = "the editor went away before it answered, so the step may or may not have been made; look with tickora_list_objects";
static NOTHING_HIDDEN: BTreeSet<ObjectId> = BTreeSet::new();

#[derive(Default)]
pub struct Desk(Option<OpenProject>);

struct Linked {
    client: Client,
    state: State,
}

pub struct OpenProject {
    pub shown: String,
    pub folder: ProjectFolder,
    pub project: Project,
    pub rng: Rng,
    assets: ProjectAssets,
    link: Option<Linked>,
    dead: Option<LinkFile>,
    news: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Again {
    pub step: String,
    pub levels: Vec<String>,
    pub scripts: Vec<String>,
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
            let unsaved = open.unsaved();
            if !unsaved.is_empty() && !discard {
                return Err(format!(
                    "the open project {:?} has unsaved changes in {}; save them, or open with discard true to drop them",
                    open.shown,
                    unsaved.join(", ")
                ));
            }
        }
        let (folder, project) = match create {
            Some(name) => ProjectFolder::create(root, name, Kinds::engine())?,
            None => ProjectFolder::open(root, Kinds::engine())?,
        };
        let open = self.0.insert(OpenProject {
            shown: shown.to_string(),
            folder,
            project,
            rng: Rng::from_seed(RandomState::new().build_hasher().finish()),
            assets: ProjectAssets::default(),
            link: None,
            dead: None,
            news: Vec::new(),
        });
        open.sync();
        Ok(open)
    }

    pub fn project(&mut self) -> Result<&mut OpenProject, String> {
        let open = self
            .0
            .as_mut()
            .ok_or_else(|| "no project is open; call tickora_open_project first".to_string())?;
        open.sync();
        Ok(open)
    }

    pub fn news(&mut self) -> Option<(bool, Vec<String>)> {
        let open = self.0.as_mut()?;
        let news = std::mem::take(&mut open.news);
        (open.is_linked() || !news.is_empty()).then_some((open.is_linked(), news))
    }
}

pub fn list(files: &[AssetPath]) -> String {
    let files: Vec<&str> = files.iter().map(AssetPath::as_str).collect();
    files.join(", ")
}

fn mirror(kinds: &Kinds, content: &Content) -> Result<Project, String> {
    let mut levels = Vec::with_capacity(content.levels.len());
    for (file, text) in &content.levels {
        let level = Level::read(kinds, text.as_bytes());
        levels.push((
            file.clone(),
            level.map_err(|error| format!("{file}: {error}"))?,
        ));
    }
    Project::new(kinds.clone(), levels)
        .and_then(|project| project.with_scripts(content.scripts.clone()))
        .map_err(|refusal| refusal.to_string())
}

fn again_of(step: &Step) -> Again {
    let files = step.changes().iter().map(|change| &change.done().file);
    let files: Vec<String> = files.map(ToString::to_string).collect();
    let (mut scripts, mut levels): (Vec<String>, Vec<String>) = files
        .into_iter()
        .partition(|file| file.ends_with(SCRIPT_ENDING));
    levels.dedup();
    scripts.dedup();
    Again {
        step: step.name().to_string(),
        levels,
        scripts,
    }
}

impl OpenProject {
    pub fn is_linked(&self) -> bool {
        self.link.is_some()
    }

    pub fn sync(&mut self) {
        if let Some(linked) = &mut self.link {
            match linked.client.state(Some(linked.state.revision)) {
                Ok(state) => self.take(state),
                Err(Failed::Refused(why)) => self.news.push(why),
                Err(Failed::Lost(_)) => self.lost(),
            }
            return;
        }
        let root = self.folder.root().to_path_buf();
        let file = LinkFile::read(&root).ok().flatten();
        if file.is_none() || file == self.dead {
            return;
        }
        match Client::find(&root) {
            Found::Linked(client) => self.join(client),
            Found::Dead(_) => self.dead = file,
            Found::Nothing => {}
        }
    }

    fn join(&mut self, mut client: Client) {
        let mine = self.folder.changes(&self.project);
        self.news.push(JOINED.to_string());
        if !mine.is_empty() {
            self.hand_over(&mut client, mine);
        }
        match client.state(None) {
            Ok(state) => {
                self.dead = None;
                self.link = Some(Linked {
                    client,
                    state: State::default(),
                });
                self.take(state);
            }
            Err(Failed::Refused(why) | Failed::Lost(why)) => {
                self.news
                    .push(format!("The editor did not give its levels: {why}"));
            }
        }
    }

    fn hand_over(&mut self, client: &mut Client, mine: Vec<Command>) {
        let count = mine.len();
        match client.run(HANDED_OVER, &mine) {
            Ok(_) => self.news.push(format!(
                "Your {count} unsaved changes went to the editor as one step, {HANDED_OVER:?}"
            )),
            Err(Failed::Lost(why)) => self.news.push(format!("The editor went away: {why}")),
            Err(Failed::Refused(_)) => {
                let mut refused = Vec::new();
                for command in mine {
                    let one = std::slice::from_ref(&command);
                    if let Err(Failed::Refused(why) | Failed::Lost(why)) =
                        client.run(HANDED_OVER, one)
                    {
                        refused.push(why);
                    }
                }
                self.news.push(format!(
                    "Of your {count} unsaved changes, {} went to the editor and {} no longer fit: {}",
                    count - refused.len(),
                    refused.len(),
                    refused.join("; ")
                ));
            }
        }
    }

    fn take(&mut self, state: State) {
        let Some(linked) = &mut self.link else {
            return;
        };
        let content = state.content.clone();
        linked.state = State {
            content: None,
            ..state
        };
        if let Some(content) = content {
            match mirror(self.project.kinds(), &content) {
                Ok(project) => self.project = project,
                Err(reason) => {
                    self.news
                        .push(format!("The editor's levels cannot be read here: {reason}"));
                    self.lost();
                }
            }
        }
    }

    fn lost(&mut self) {
        self.link = None;
        let root = self.folder.root().to_path_buf();
        let left = LinkFile::read(&root).ok().flatten();
        let fresh = ProjectFolder::open(&root, Kinds::engine());
        match (left, fresh) {
            (Some(file), Ok((folder, _))) => {
                self.dead = Some(file);
                self.folder = folder;
                self.news.push(CRASHED.to_string());
            }
            (Some(file), Err(_)) => {
                self.dead = Some(file);
                self.news.push(CRASHED.to_string());
            }
            (None, Ok((folder, project))) => {
                self.folder = folder;
                self.project = project;
                self.news.push(CLOSED.to_string());
            }
            (None, Err(reason)) => {
                self.news
                    .push(format!("{CLOSED}. They cannot be read: {reason}"));
            }
        }
    }

    pub fn unsaved(&self) -> Vec<String> {
        let files = match &self.link {
            Some(linked) => linked.state.unsaved.clone(),
            None => self.folder.unsaved(&self.project),
        };
        files.iter().map(ToString::to_string).collect()
    }

    pub fn steps(&self) -> (usize, usize) {
        match &self.link {
            Some(linked) => (linked.state.done, linked.state.undone),
            None => (self.project.done().len(), self.project.undone().len()),
        }
    }

    pub fn file(&self, wanted: Option<&str>) -> Result<AssetPath, String> {
        let levels = || self.project.levels().map(|(file, _)| file);
        let Some(wanted) = wanted else {
            return self
                .folder
                .first_level(&self.project)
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

    fn failed(&mut self, failed: Failed) -> String {
        match failed {
            Failed::Refused(why) => why,
            Failed::Lost(_) => {
                self.lost();
                MAYBE.to_string()
            }
        }
    }

    pub fn run(&mut self, name: &str, commands: Vec<Command>) -> Result<bool, String> {
        let Some(linked) = &mut self.link else {
            return self
                .project
                .run(Author::Agent, name, commands)
                .map(|step| step.is_some())
                .map_err(|refusal| refusal.to_string());
        };
        match linked.client.run(name, &commands) {
            Ok((made, _)) => {
                self.sync();
                Ok(made)
            }
            Err(failed) => Err(self.failed(failed)),
        }
    }

    fn again(&mut self, back: bool) -> Result<Again, String> {
        let what = if back { "undo" } else { "redo" };
        let Some(linked) = &mut self.link else {
            let next = if back {
                self.project.done().next_back()
            } else {
                self.project.undone().next()
            };
            may_take(next, what)?;
            let step = if back {
                self.project.undo()
            } else {
                self.project.redo()
            };
            return step.map(again_of).ok_or_else(|| nothing(what));
        };
        let taken = if back {
            linked.client.undo()
        } else {
            linked.client.redo()
        };
        match taken {
            Ok(taken) => {
                self.sync();
                Ok(Again {
                    step: taken.step,
                    levels: taken.levels,
                    scripts: taken.scripts,
                })
            }
            Err(failed) => Err(self.failed(failed)),
        }
    }

    pub fn undo(&mut self) -> Result<Again, String> {
        self.again(true)
    }

    pub fn redo(&mut self) -> Result<Again, String> {
        self.again(false)
    }

    pub fn save(&mut self) -> Result<Vec<String>, String> {
        let Some(linked) = &mut self.link else {
            let written = self.folder.save(&self.project)?;
            return Ok(written.iter().map(ToString::to_string).collect());
        };
        match linked.client.save() {
            Ok((written, _)) => {
                self.sync();
                Ok(written)
            }
            Err(failed) => Err(self.failed(failed)),
        }
    }

    pub fn source(&mut self, file: &AssetPath) -> Result<Source<'_>, String> {
        self.assets.refresh(self.folder.root());
        Ok(Source {
            level: self.level(file)?,
            kinds: self.project.kinds(),
            assets: self.assets.set(),
            hidden: &NOTHING_HIDDEN,
            added: &NOTHING_ADDED,
        })
    }

    pub fn asset_warnings(&self) -> impl Iterator<Item = String> {
        self.assets.warnings()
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
        assert_eq!(open.undo().unwrap().step, "Agent's");
        assert_eq!(open.redo().unwrap().step, "Agent's");
    }

    #[test]
    fn the_agent_takes_back_a_line_and_its_function_together() {
        let mut desk = Desk::default();
        let nowhere = Path::new("a-folder-that-is-not-there");
        let open = desk.open("room", nowhere, Some("Room"), false).unwrap();
        let file = open.file(None).unwrap();
        let script = tickora_project::script_of(&file).unwrap();
        let before = open.project.level(&file).unwrap().write();
        let line = tickora_project::Line::new("started", "wake_up", true).unwrap();
        let text = "fn wake_up(me, who) {}";
        let commands = vec![
            Command::new(&file, Edit::On(vec![line])),
            Command::new(&script, Edit::Script(Some(text.to_string()))),
        ];
        assert_eq!(open.run("Wake up", commands), Ok(true));
        assert_eq!(open.undo().unwrap().scripts.len(), 1);
        assert_eq!(open.project.level(&file).unwrap().write(), before);
        assert_eq!(open.project.script(&script), None);
        open.redo().unwrap();
        assert_eq!(open.project.script(&script), Some(text));
        assert!(!open.project.level(&file).unwrap().on().is_empty());
    }
}
