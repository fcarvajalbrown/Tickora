use std::collections::{BTreeSet, VecDeque};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::ErrorKind;
use std::path::Path;
use std::time::{Duration, Instant};

use tickora_core::path::AssetPath;
use tickora_core::rng::Rng;
use tickora_level::{
    Added, NOTHING_ADDED, ProjectAssets, Source, add_placed_models, material_texts,
};
use tickora_link::{
    Client, Content, Debugging, Failed, Guard, LinkFile, ManyDeletes, PlayOrder, Playing, Question,
    Questions, Reply, Rule, State, deletes, settings_of_the_person, without_mark,
};
use tickora_project::{
    Author, Backups, By, Command, Edit, GRAPH_ENDING, Hundredths, ITEM_ENDING, Json, Kinds, Level,
    MATERIAL_ENDING, METER_ENDING, Named, ObjectId, Project, ProjectFolder, SCRIPT_ENDING, Step,
    Why, check_takes_no_file_away, level_of, project_kinds, read_light_text,
};
use tickora_script::renaming::{Renaming, renaming};
use tickora_script::wiring::keeping_names;

use crate::packing::Packing;

const NOT_YOURS: &str = "a person made it, so only a person may";
const HANDED_OVER: &str = "Changes from before the editor opened";
const JOINED: &str = "An editor has this project open: changes show there at once, both share its list of steps, and tickora_save_project saves through it";
const CLOSED: &str = "The editor was closed. This is the project as its files on disk have it; what was not saved went with the person's answer at closing";
const CRASHED: &str = "The editor stopped without closing. Its levels as of the last call are kept here as unsaved changes, and tickora_save_project writes them";
const NOT_GONE_YET: &str = "These were deleted or moved in the editor but had not left the disk, so they are here again; tickora_delete_file asks the person anew once an editor is open";
const MAYBE: &str = "the editor went away before it answered, so the step may or may not have been made; look with tickora_list_objects";
const JOINED_AGAIN: &str = "The link to the editor broke and was made again";
const NOT_HANDED_OVER: &str =
    "The editor did not take your unsaved changes, so they stay here and go to it later";
const NO_EDITOR_NOW: &str = "the editor went away before the person answered; look with tickora_list_objects and tickora_open_project what is there now";
const PLAY_MAYBE: &str = "the editor did not answer in time, so the game may still be starting; call tickora_play again to look";
const STOP_MAYBE: &str = "the game has not ended yet; call tickora_play again to look";
const STARTS_WITHIN: Duration = Duration::from_secs(45);
const ASKS_AGAIN_AFTER: Duration = Duration::from_millis(100);
const MOST_ASKED: usize = 32;
const NOTHING_IS_ALLOWED: ManyDeletes = ManyDeletes {
    rule: Rule::Deny,
    above: 0,
};
const NOBODY_TO_ASK: &str = "No editor has this project open, so nobody can be asked here: ask the person to open it in the editor and call this again, or to delete them there";
const NO_BACKUP: &str =
    "Nothing is saved, because what is on the disk now cannot be kept as a backup";
const NO_BACKUP_OF_THE_EDITOR: &str = "What was not saved in the editor cannot be kept as a backup, so nothing can be changed or saved here";
const NOTHING_SEEN: u64 = u64::MAX;
const TRIES_A_DEAD_LINK_AFTER: Duration = Duration::from_secs(10);
static NOTHING_HIDDEN: BTreeSet<ObjectId> = BTreeSet::new();

#[derive(Default)]
pub struct Desk {
    open: Option<OpenProject>,
    pub packings: Vec<Packing>,
}

struct Linked {
    client: Client,
    file: LinkFile,
    state: State,
}

pub struct OpenProject {
    pub shown: String,
    pub folder: ProjectFolder,
    pub project: Project,
    pub rng: Rng,
    assets: ProjectAssets,
    added: Added,
    link: Option<Linked>,
    dead: Option<(LinkFile, Instant)>,
    news: Vec<String>,
    guard: Guard,
    noes: Questions,
    holds_work_of_an_editor: bool,
    asked: VecDeque<Asked>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub number: u64,
    pub about: Question,
    pub had_starts: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deleted {
    Done,
    MustAsk,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub written: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Again {
    pub step: String,
    pub levels: Vec<String>,
    pub scripts: Vec<String>,
    pub materials: Vec<String>,
    pub items: Vec<String>,
    pub meters: Vec<String>,
}

impl Desk {
    pub fn may_open_another(&mut self, discard: bool) -> Result<(), String> {
        let Some(open) = self.open.as_mut().filter(|_| !discard) else {
            return Ok(());
        };
        open.sync();
        let unsaved = open.unsaved();
        if unsaved.is_empty() || open.is_linked() {
            return Ok(());
        }
        Err(format!(
            "the open project {:?} has unsaved changes in {}; save them, or open with discard true to drop them",
            open.shown,
            unsaved.join(", ")
        ))
    }

    pub fn open(
        &mut self,
        shown: &str,
        root: &Path,
        create: Option<&str>,
        discard: bool,
    ) -> Result<&mut OpenProject, String> {
        self.may_open_another(discard)?;
        let (folder, project) = match create {
            Some(name) => ProjectFolder::create(root, name, Kinds::engine())?,
            None => ProjectFolder::open(root, Kinds::engine())?,
        };
        let before = self.open.take();
        let same = before.as_ref().filter(|open| open.folder.root() == root);
        let noes = same.map(|open| open.noes.clone()).unwrap_or_default();
        let guard = before.map(|open| open.guard).unwrap_or_default();
        let open = self.open.insert(OpenProject {
            shown: shown.to_string(),
            folder,
            project,
            rng: Rng::from_seed(RandomState::new().build_hasher().finish()),
            assets: ProjectAssets::default(),
            added: Added::default(),
            link: None,
            dead: None,
            news: Vec::new(),
            guard,
            noes,
            holds_work_of_an_editor: false,
            asked: VecDeque::new(),
        });
        open.sync();
        Ok(open)
    }

    pub fn project(&mut self) -> Result<&mut OpenProject, String> {
        let open = self
            .open
            .as_mut()
            .ok_or_else(|| "no project is open; call tickora_open_project first".to_string())?;
        open.sync();
        Ok(open)
    }

    pub fn news(&mut self) -> Option<(bool, Vec<String>)> {
        let open = self.open.as_mut()?;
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
    let mut lights = Vec::with_capacity(content.lights.len());
    for (file, text) in &content.lights {
        lights.push((file.clone(), read_light_text(text)?));
    }
    Project::new(kinds.clone(), levels)
        .and_then(|project| project.with_scripts(content.scripts.clone()))
        .and_then(|project| project.with_texts(content.texts.clone()))
        .and_then(|project| project.with_lights(lights))
        .map_err(|refusal| refusal.to_string())
}

fn reason(failed: Failed) -> String {
    match failed {
        Failed::Refused(why) | Failed::MustAsk(why) | Failed::Busy(why) | Failed::Lost(why) => why,
    }
}

fn sorted_files(step: String, files: Vec<String>) -> Again {
    let with = |ending: &str| {
        let mut found: Vec<String> = files
            .iter()
            .filter(|file| file.ends_with(ending))
            .cloned()
            .collect();
        found.dedup();
        found
    };
    let (materials, items, meters) = (with(MATERIAL_ENDING), with(ITEM_ENDING), with(METER_ENDING));
    let scripts = [with(SCRIPT_ENDING), with(GRAPH_ENDING)].concat();
    let known = [&materials, &items, &meters, &scripts];
    let mut levels = files.clone();
    levels.retain(|file| !known.iter().any(|sort| sort.contains(file)));
    levels.dedup();
    Again {
        step,
        levels,
        scripts,
        materials,
        items,
        meters,
    }
}

fn again_of(step: &Step) -> Again {
    let files = step.changes().iter().map(|change| &change.done().file);
    sorted_files(
        step.name().to_string(),
        files.map(ToString::to_string).collect(),
    )
}

impl OpenProject {
    pub fn is_linked(&self) -> bool {
        self.link.is_some()
    }

    pub fn sync(&mut self) {
        if self.refresh() || self.refresh() {
            return;
        }
        if self.link.is_none() {
            self.meet();
        }
    }

    fn refresh(&mut self) -> bool {
        let Some(linked) = &mut self.link else {
            return false;
        };
        match linked.client.state(Some(linked.state.revision)) {
            Ok(state) => self.take(state),
            Err(Failed::Refused(why) | Failed::MustAsk(why) | Failed::Busy(why)) => {
                self.news.push(why);
            }
            Err(Failed::Lost(_)) => {
                self.lost();
                return false;
            }
        }
        true
    }

    fn meet(&mut self) {
        let Some(file) = LinkFile::read(self.folder.root()).ok().flatten() else {
            return;
        };
        let is_dead = |(dead, at): &(LinkFile, Instant)| {
            *dead == file && at.elapsed() < TRIES_A_DEAD_LINK_AFTER
        };
        if self.dead.as_ref().is_some_and(is_dead) {
            return;
        }
        match Client::connect(&file) {
            Ok(client) => self.join(client, file),
            Err(_) => self.dead = Some((file, Instant::now())),
        }
    }

    fn kinds_now(&self) -> Kinds {
        let root = self.folder.root();
        ProjectFolder::open(root, Kinds::engine()).map_or_else(
            |_| project_kinds(root, Kinds::engine()).0,
            |(_, project)| project.kinds().clone(),
        )
    }

    fn can_read(&self, client: &mut Client) -> Result<(), String> {
        let state = client.state(None).map_err(reason)?;
        let content = state.content.ok_or("it sent no levels")?;
        mirror(&self.kinds_now(), &content).map(|_| ())
    }

    fn join(&mut self, mut client: Client, file: LinkFile) {
        if let Err(why) = self.can_read(&mut client) {
            self.news
                .push(format!("The editor's levels cannot be read here: {why}"));
            self.dead = Some((file, Instant::now()));
            return;
        }
        let mine = self.folder.changes(&self.project);
        if !mine.is_empty() && !self.hand_over(&mut client, mine) {
            self.dead = Some((file, Instant::now()));
            return;
        }
        self.news.push(JOINED.to_string());
        self.dead = None;
        self.holds_work_of_an_editor = false;
        self.link = Some(Linked {
            client,
            file,
            state: State {
                revision: NOTHING_SEEN,
                ..State::default()
            },
        });
        self.refresh();
    }

    fn hand_over(&mut self, client: &mut Client, mine: Vec<Command>) -> bool {
        let count = mine.len();
        match client.run(HANDED_OVER, &mine) {
            Ok(_) => {
                self.news.push(format!(
                    "Your {count} unsaved changes went to the editor as one step, {HANDED_OVER:?}"
                ));
                return true;
            }
            Err(Failed::Lost(why) | Failed::Busy(why)) => {
                self.news.push(format!("{NOT_HANDED_OVER}: {why}"));
                return false;
            }
            Err(Failed::Refused(_) | Failed::MustAsk(_)) => {}
        }
        let mut refused = Vec::new();
        let mut left_out = 0;
        let mut kept_out = BTreeSet::new();
        for command in &mine {
            if level_of(&command.file).is_some_and(|level| kept_out.contains(&level)) {
                refused.push(format!("{}: its level was not taken", command.file));
                left_out += 1;
                continue;
            }
            match client.run(HANDED_OVER, std::slice::from_ref(command)) {
                Ok(_) => {}
                Err(Failed::MustAsk(why)) => {
                    if refused.last() != Some(&why) {
                        refused.push(why);
                    }
                    left_out += 1;
                }
                Err(Failed::Refused(why)) => {
                    left_out += 1;
                    if matches!(command.edit, Edit::CreateFile(_)) {
                        kept_out.insert(command.file.clone());
                    }
                    refused.push(why);
                }
                Err(Failed::Lost(why) | Failed::Busy(why)) => {
                    self.news.push(format!("{NOT_HANDED_OVER}: {why}"));
                    return false;
                }
            }
        }
        self.news.push(format!(
            "Of your {count} unsaved changes, {} went to the editor and {} no longer fit: {}",
            count - left_out,
            left_out,
            refused.join("; ")
        ));
        true
    }

    fn take(&mut self, state: State) {
        let Some(linked) = &mut self.link else {
            return;
        };
        let files_may_differ = state.content.is_some() || state.unsaved != linked.state.unsaved;
        let content = state.content.clone();
        linked.state = State {
            content: None,
            ..state
        };
        if files_may_differ {
            let root = self.folder.root().to_path_buf();
            if let Ok((folder, _)) = ProjectFolder::open(&root, Kinds::engine()) {
                self.folder = folder;
            }
        }
        let Some(content) = content else {
            return;
        };
        match mirror(&self.kinds_now(), &content) {
            Ok(project) => self.project = project,
            Err(why) => {
                self.news
                    .push(format!("The editor's levels cannot be read here: {why}"));
                let unreadable = self.link.take();
                self.dead = unreadable.map(|linked| (linked.file, Instant::now()));
            }
        }
    }

    fn lost(&mut self) {
        let Some(was) = self.link.take() else {
            return;
        };
        let root = self.folder.root().to_path_buf();
        let left = LinkFile::read(&root).ok().flatten();
        if left.as_ref() == Some(&was.file) {
            if let Ok(client) = Client::connect(&was.file) {
                self.link = Some(Linked { client, ..was });
                self.news.push(JOINED_AGAIN.to_string());
            } else {
                self.dead = Some((was.file, Instant::now()));
                self.news.push(CRASHED.to_string());
                self.keep_what_was_not_gone_yet();
                self.holds_work_of_an_editor = true;
                if let Err(why) = self.keep_what_the_editor_held() {
                    self.news.push(why);
                }
            }
            return;
        }
        match ProjectFolder::open(&root, Kinds::engine()) {
            Ok((folder, project)) => {
                self.folder = folder;
                self.project = project;
                self.news.push(CLOSED.to_string());
            }
            Err(why) => self
                .news
                .push(format!("{CLOSED}. They cannot be read: {why}")),
        }
    }

    fn keep_what_was_not_gone_yet(&mut self) {
        match self.folder.with_what_is_gone(&self.project) {
            Ok((_, files)) if files.is_empty() => {}
            Ok((project, files)) => {
                self.project = project;
                self.news.push(format!("{NOT_GONE_YET}: {}", list(&files)));
            }
            Err(why) => self.news.push(why),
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
            Failed::Refused(why) | Failed::MustAsk(why) | Failed::Busy(why) => why,
            Failed::Lost(_) => {
                self.lost();
                MAYBE.to_string()
            }
        }
    }

    pub fn remember(&mut self, asked: Asked) {
        self.asked.retain(|known| known.number != asked.number);
        self.asked.push_back(asked);
        while self.asked.len() > MOST_ASKED {
            self.asked.pop_front();
        }
    }

    pub fn asked(&self, number: u64) -> Option<&Asked> {
        self.asked.iter().find(|known| known.number == number)
    }

    pub fn many_deletes(&self) -> ManyDeletes {
        let of_the_editor = self.link.as_ref().map(|linked| linked.state.many_deletes);
        let alone = || many_deletes_of_the_person().unwrap_or(NOTHING_IS_ALLOWED);
        of_the_editor.map_or_else(alone, Option::unwrap_or_default)
    }

    fn check_deletes(&mut self, deleted: usize) -> Result<(), String> {
        if deleted == 0 {
            return Ok(());
        }
        self.guard.many = many_deletes_of_the_person().map_err(|why| {
            format!("{why}, so it is not known how many objects the person lets an agent delete. Nothing was changed. Ask the person to mend or delete that file")
        })?;
        let checked = self.guard.check(deleted);
        checked.map_err(|stopped| stopped.why(NOBODY_TO_ASK))
    }

    pub fn delete(&mut self, name: &str, commands: Vec<Command>) -> Result<Deleted, String> {
        let Some(linked) = &mut self.link else {
            return self.run(name, commands).map(|_| Deleted::Done);
        };
        match linked.client.run(name, &commands) {
            Ok(_) => {
                self.sync();
                Ok(Deleted::Done)
            }
            Err(Failed::MustAsk(_)) => Ok(Deleted::MustAsk),
            Err(failed) => Err(self.failed(failed)),
        }
    }

    pub fn run(&mut self, name: &str, commands: Vec<Command>) -> Result<bool, String> {
        self.check_the_noes(&commands)?;
        if self.link.is_none() {
            let deleted = deletes(&commands);
            self.check_deletes(deleted)?;
            let made = self.run_alone(name, commands)?;
            self.guard.count(deleted);
            return Ok(made);
        }
        let Some(linked) = &mut self.link else {
            return self.run_alone(name, commands);
        };
        match linked.client.run(name, &commands) {
            Ok((made, _)) => {
                self.sync();
                Ok(made)
            }
            Err(failed) => Err(self.failed(failed)),
        }
    }

    fn check_the_noes(&mut self, commands: &[Command]) -> Result<(), String> {
        if self.is_linked() {
            return Ok(());
        }
        self.guard.held_back = self.noes.held_back();
        self.guard.check_not_held_back(commands)
    }

    fn run_alone(&mut self, name: &str, commands: Vec<Command>) -> Result<bool, String> {
        self.keep_what_the_editor_held()?;
        check_takes_no_file_away(&self.project, &commands)?;
        let commands = keeping_names(&self.project, commands);
        self.project
            .run(Author::Agent, name, commands)
            .map(|step| step.is_some())
            .map_err(|refusal| refusal.to_string())
    }

    fn again(&mut self, back: bool) -> Result<Again, String> {
        let what = if back { "undo" } else { "redo" };
        if self.link.is_none() {
            self.keep_what_the_editor_held()?;
            let next = if back {
                self.project.done().next_back()
            } else {
                self.project.undone().next()
            };
            let changes = next.into_iter().flat_map(Step::changes);
            let commands = changes.map(|it| if back { it.undone() } else { it.done() });
            let commands: Vec<Command> = commands.cloned().collect();
            self.check_the_noes(&commands)?;
        }
        if self.link.is_none() && !back {
            let next = self.project.undone().next();
            let again = next.into_iter().flat_map(Step::changes);
            let deleted = deletes(again.map(|change| change.done()));
            may_take(next, what)?;
            self.check_deletes(deleted)?;
            self.guard.count(deleted);
        }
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
            let step = step.ok_or_else(|| nothing(what))?;
            if back {
                self.folder.was_undone(step);
            } else {
                self.folder.was_redone(step);
            }
            return Ok(again_of(step));
        };
        let taken = if back {
            linked.client.undo()
        } else {
            linked.client.redo()
        };
        match taken {
            Ok(taken) => {
                self.sync();
                let files = [taken.levels, taken.scripts, taken.texts].concat();
                Ok(sorted_files(taken.step, files))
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

    pub fn rename(
        &mut self,
        what: Named,
        from: &str,
        to: &str,
    ) -> Result<(String, Vec<String>), String> {
        let Some(linked) = &mut self.link else {
            return self.rename_alone(what, from, to);
        };
        match linked.client.rename(what, from, to) {
            Ok((taken, by_hand)) => {
                self.sync();
                Ok((taken.step, by_hand))
            }
            Err(failed) => Err(self.failed(failed)),
        }
    }

    fn rename_alone(
        &mut self,
        what: Named,
        from: &str,
        to: &str,
    ) -> Result<(String, Vec<String>), String> {
        self.guard.held_back = self.noes.held_back();
        self.guard.check_may_go(&what.file(from)?)?;
        self.keep_what_the_editor_held()?;
        let Renaming {
            step,
            old,
            commands,
            by_hand,
            ..
        } = renaming(&self.project, what, from, to)?;
        self.project
            .run(Author::Agent, &step, commands)
            .map_err(|refusal| refusal.to_string())?;
        self.folder.let_go([old]);
        Ok((step, by_hand))
    }

    pub fn save(&mut self) -> Result<Saved, String> {
        let mut warnings = self.levels_that_lose_much();
        let Some(linked) = &mut self.link else {
            self.keep_what_the_editor_held()?;
            self.back_up_what_is_written_over()?;
            let written = self.folder.save(&self.project)?;
            warnings.extend(self.note_that_an_agent_wrote(&written));
            return Ok(Saved {
                written: written.iter().map(ToString::to_string).collect(),
                warnings,
            });
        };
        match linked.client.save() {
            Ok((written, _)) => {
                self.sync();
                Ok(Saved { written, warnings })
            }
            Err(failed) => Err(self.failed(failed)),
        }
    }

    fn back_up_what_is_written_over(&self) -> Result<(), String> {
        let files = self.folder.unsaved(&self.project);
        if self.folder.on_disk(&files).is_empty() {
            return Ok(());
        }
        let kept = Backups::open(self.folder.root())
            .and_then(|mut backups| backups.keep_before_saving(&self.folder, &files));
        kept.map_err(|why| format!("{NO_BACKUP}: {why}"))?;
        Ok(())
    }

    fn note_that_an_agent_wrote(&self, written: &[AssetPath]) -> Option<String> {
        let written = self.folder.on_disk(written);
        let noted = Backups::open(self.folder.root())
            .and_then(|mut backups| backups.wrote(By::Agent, &written));
        noted.err()
    }

    fn keep_what_the_editor_held(&mut self) -> Result<(), String> {
        if !self.holds_work_of_an_editor {
            return Ok(());
        }
        let work = self.folder.unsaved(&self.project);
        let mut held = self.folder.as_they_are(&self.project);
        held.retain(|(file, _)| work.contains(file));
        let kept = Backups::open(self.folder.root())
            .and_then(|mut backups| backups.keep_what_goes(Why::Taken, &held));
        kept.map_err(|why| format!("{NO_BACKUP_OF_THE_EDITOR}: {why}"))?;
        self.holds_work_of_an_editor = false;
        Ok(())
    }

    fn levels_that_lose_much(&self) -> Vec<String> {
        let levels: Vec<&AssetPath> = self.project.levels().map(|(file, _)| file).collect();
        let on_disk = self.folder.on_disk(levels).into_iter();
        let fewer = on_disk.filter_map(|(file, bytes)| {
            let before = Level::read(self.project.kinds(), &bytes).ok()?;
            let before = before.objects().len();
            let now = self.project.level(&file)?.objects().len();
            (now * 2 < before).then(|| {
                format!("{file} had {before} objects when it was last saved and has {now} now")
            })
        });
        fewer.collect()
    }

    pub fn ask_the_person(
        &mut self,
        about: &Question,
        again: Option<u64>,
        wait: Duration,
    ) -> Result<Reply, String> {
        let until = Instant::now() + wait;
        let mut again = again;
        loop {
            let linked = self.link.as_mut().ok_or(NO_EDITOR_NOW)?;
            match linked.client.ask_the_person(about, again) {
                Ok(Reply::Waiting(number)) if Instant::now() < until => {
                    again = Some(number);
                    std::thread::sleep(ASKS_AGAIN_AFTER);
                }
                Ok(reply) => {
                    if reply == Reply::No {
                        self.noes.refuse(about.clone());
                    }
                    self.sync();
                    return Ok(reply);
                }
                Err(Failed::Lost(_)) => {
                    self.lost();
                    return Err(NO_EDITOR_NOW.to_string());
                }
                Err(failed) => return Err(reason(failed)),
            }
        }
    }

    pub fn debug(&mut self, asked: &Debugging) -> Result<Json, String> {
        let linked = self.link.as_mut().ok_or(NO_EDITOR_NOW)?;
        match linked.client.debug(asked) {
            Err(Failed::Lost(_)) => {
                self.lost();
                Err(NO_EDITOR_NOW.to_string())
            }
            told => told.map_err(reason),
        }
    }

    pub fn play(&mut self, order: PlayOrder) -> Result<Playing, String> {
        let until = Instant::now() + STARTS_WITHIN;
        let maybe = if order == PlayOrder::Stop {
            STOP_MAYBE
        } else {
            PLAY_MAYBE
        };
        let is_on_its_way = |playing: &Playing| {
            playing.is_starting || (order == PlayOrder::Stop && playing.is_playing)
        };
        let mut next = order;
        loop {
            let linked = self.link.as_mut().ok_or(NO_EDITOR_NOW)?;
            match linked.client.play(next) {
                Ok(playing) if !is_on_its_way(&playing) => {
                    return match playing.broke {
                        Some(why) if order == PlayOrder::Start => {
                            Err(format!("the game did not start, or broke at once: {why}"))
                        }
                        _ => Ok(playing),
                    };
                }
                Ok(_) => next = PlayOrder::Look,
                Err(Failed::Busy(_)) if next != order => {}
                Err(Failed::Lost(_)) => {
                    self.lost();
                    return Err(maybe.to_string());
                }
                Err(failed) => return Err(reason(failed)),
            }
            if Instant::now() >= until {
                return Err(maybe.to_string());
            }
            std::thread::sleep(ASKS_AGAIN_AFTER);
        }
    }

    pub fn settings(&self) -> serde_json::Value {
        let settings = self.folder.about().settings().into_iter();
        let text = |value: Option<tickora_project::Json>| value.map(|value| value.compact());
        let value = |text: String| serde_json::from_str(&text).unwrap_or_default();
        settings
            .map(|(name, held)| {
                let held: serde_json::Value = text(held).map(value).unwrap_or_default();
                (name.to_string(), held)
            })
            .collect::<serde_json::Map<_, _>>()
            .into()
    }

    pub fn source(&mut self, file: &AssetPath) -> Result<Source<'_>, String> {
        self.refresh_assets();
        let level = self
            .project
            .level(file)
            .ok_or_else(|| format!("there is no level {file}"))?;
        let bare = bare_source(level, self.project.kinds(), &self.assets);
        self.added = placed_models(bare);
        Ok(Source {
            added: &self.added,
            ..bare
        })
    }

    pub fn dropped(
        &mut self,
        file: &AssetPath,
        after: Vec<Edit>,
        ids: &[ObjectId],
    ) -> Result<Vec<(ObjectId, [Hundredths; 3])>, String> {
        let level = self.project.preview(file, after);
        let level = level.map_err(|error| error.to_string())?;
        self.refresh_assets();
        let bare = bare_source(&level, self.project.kinds(), &self.assets);
        let added = placed_models(bare);
        let source = Source {
            added: &added,
            ..bare
        };
        Ok(source.dropped(ids))
    }

    fn refresh_assets(&mut self) {
        let root = self.folder.root();
        self.assets
            .wear(root, material_texts(&self.folder, &self.project));
        self.assets.refresh(root);
    }

    pub fn asset_warnings(&self) -> impl Iterator<Item = String> {
        self.assets.warnings()
    }
}

fn many_deletes_of_the_person() -> Result<ManyDeletes, String> {
    #[derive(serde::Deserialize)]
    struct Kept {
        #[serde(default)]
        agent_deletes: ManyDeletes,
    }
    let Some(file) = settings_of_the_person() else {
        return Ok(ManyDeletes::default());
    };
    let failed = |why: String| format!("{} cannot be read ({why})", file.display());
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(ManyDeletes::default()),
        Err(error) => return Err(failed(error.to_string())),
    };
    let kept = serde_json::from_str::<Kept>(without_mark(&text));
    kept.map(|kept| kept.agent_deletes)
        .map_err(|error| failed(error.to_string()))
}

fn bare_source<'a>(level: &'a Level, kinds: &'a Kinds, assets: &'a ProjectAssets) -> Source<'a> {
    Source {
        level,
        kinds,
        assets: assets.set(),
        hidden: &NOTHING_HIDDEN,
        added: &NOTHING_ADDED,
    }
}

fn placed_models(source: Source) -> Added {
    let mut added = Added::default();
    add_placed_models(source, &mut added);
    added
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
    fn alone_the_agent_takes_no_file_away_but_takes_back_its_own_new_one() {
        let mut desk = Desk::default();
        let nowhere = Path::new("a-folder-that-is-not-there");
        let open = desk.open("room", nowhere, Some("Room"), false).unwrap();
        let level = open.file(None).unwrap();
        let script = tickora_project::script_of(&level).unwrap();
        let fear = AssetPath::new("meters/fear.meter.json").unwrap();
        let text = || Some("{}".to_string());
        open.run("Write", vec![Command::new(&script, Edit::Script(text()))])
            .unwrap();
        open.run("Fear", vec![Command::new(&fear, Edit::Text(text()))])
            .unwrap();
        for (file, edit) in [
            (&level, Edit::DeleteFile),
            (&script, Edit::Script(None)),
            (&fear, Edit::Text(None)),
        ] {
            let told = open.run("Take away", vec![Command::new(file, edit)]);
            assert!(told.unwrap_err().contains("tickora_delete_file"));
        }
        assert_eq!(open.steps(), (2, 0));
        assert_eq!(open.undo().unwrap().meters, [fear.as_str()]);
        assert_eq!(open.project.text(&fear), None);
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
