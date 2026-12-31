use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use egui::Context;
use tickora_assets::Texts;
use tickora_core::path::AssetPath;
use tickora_level::{
    Added, BakedLight, Baking, MakesReady, News, ProjectAssets, Source, Wakes, has_light_boxes,
    material_texts,
};
use tickora_link::{Question, Shared};
use tickora_project::folder::{ASSET_FOLDER, PROJECT_FILE};
use tickora_project::{
    Author, Backup, Backups, By, Command, Copied, Edit, Json, Keep, Kinds, Level, LevelError,
    MATERIAL_ENDING, MODELS, Named, ObjectId, Outside, Plan, Project, ProjectFile, ProjectFolder,
    Refusal, SCRIPT_ENDING, Step, Why, deletion, deletion_of_objects, is_graph, is_text_file,
    level_of, level_of_light,
};
use tickora_script::check;
use tickora_script::renaming::renaming;
use tickora_script::wiring::keeping_names;

use crate::carried::told;
use crate::light::{self, Finished, Light, LightWork};
use crate::returning::{coming, set_anew, starts_there};

const BRINGS_BACK: &str = "Bring back a backup";
static NOTHING_HIDDEN: BTreeSet<ObjectId> = BTreeSet::new();

fn is_a_model(file: &AssetPath) -> bool {
    MODELS.iter().any(|ending| file.as_str().ends_with(ending))
}

pub struct OpenProject {
    folder: ProjectFolder,
    project: Project,
    assets: ProjectAssets,
    file: AssetPath,
    revision: u64,
    preview: Option<Level>,
    text_preview: Option<(AssetPath, String)>,
    worn: Texts,
    previews: u64,
    unsaved_files: Vec<AssetPath>,
    hidden: BTreeMap<AssetPath, BTreeSet<ObjectId>>,
    added: Added,
    added_at: Option<(u64, u64)>,
    assets_read: u64,
    mistakes: OnceCell<Vec<String>>,
    unreadable: Vec<String>,
    backups: Option<Backups>,
    backup_problem: Option<String>,
    person_worked: bool,
    person_is_ahead_of_backups: bool,
    undone_is_kept: bool,
    light_work: LightWork,
    light: OnceCell<Option<BakedLight>>,
}

impl OpenProject {
    pub fn open(root: &Path) -> Result<OpenProject, String> {
        let (folder, project) = ProjectFolder::open(root, Kinds::engine())
            .map_err(|reason| format!("{} cannot be opened: {reason}", root.display()))?;
        let file = folder
            .first_level(&project)
            .cloned()
            .ok_or_else(|| format!("{} has no levels", root.display()))?;
        let mut assets = ProjectAssets::default();
        let worn = material_texts(&folder, &project);
        assets.wear(root, worn.clone());
        assets.refresh(root);
        let unsaved_files = folder.unsaved(&project);
        Ok(OpenProject {
            folder,
            project,
            assets,
            file,
            revision: 0,
            preview: None,
            text_preview: None,
            worn,
            previews: 0,
            unsaved_files,
            hidden: BTreeMap::new(),
            added: Added::default(),
            added_at: None,
            assets_read: 0,
            mistakes: OnceCell::new(),
            unreadable: Vec::new(),
            backups: None,
            backup_problem: None,
            person_worked: false,
            person_is_ahead_of_backups: false,
            undone_is_kept: false,
            light_work: LightWork::default(),
            light: OnceCell::new(),
        })
    }

    pub fn folder(&self) -> &ProjectFolder {
        &self.folder
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn file(&self) -> &AssetPath {
        &self.file
    }

    fn is_another(&mut self) {
        self.revision += 1;
        self.mistakes = OnceCell::new();
        self.light = OnceCell::new();
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn previews(&self) -> u64 {
        self.previews
    }

    pub fn has_unsaved_changes(&self) -> bool {
        !self.unsaved_files.is_empty()
    }

    pub fn assets(&self) -> &ProjectAssets {
        &self.assets
    }

    pub fn asset_folder(&self) -> PathBuf {
        self.folder.root().join(ASSET_FOLDER)
    }

    pub fn assets_read(&self) -> u64 {
        self.assets_read
    }

    pub fn look_outside(&mut self) -> Outside {
        let outside = self.folder.look_outside(&self.project);
        self.unreadable = outside.unreadable().to_vec();
        outside
    }

    pub fn read_again(&mut self) -> Result<Option<String>, String> {
        self.look_outside();
        let seen_twice = self.look_outside().without_clashes();
        let read = self.take_outside(seen_twice, Keep::Mine)?;
        let assets = self.read_assets_again().then(|| "the assets".to_string());
        let read: Vec<String> = assets.into_iter().chain(read).collect();
        Ok((!read.is_empty()).then(|| read.join(" and ")))
    }

    pub fn read_assets_again(&mut self) -> bool {
        let is_news = self.assets.refresh(self.folder.root());
        if is_news {
            self.assets_came();
        }
        is_news
    }

    pub fn read_in_the_background(&mut self, makes_ready: Option<MakesReady>) {
        self.assets.read_in_the_background(makes_ready);
    }

    pub(crate) fn keep_deleted_assets(&mut self, keeps: bool) {
        self.assets.keep_deleted_files(keeps);
    }

    pub fn wait_for_assets(&mut self) -> Option<News> {
        let news = self.assets.finish(self.folder.root())?;
        self.assets_came();
        Some(news)
    }

    pub(crate) fn others_changed(&mut self) -> bool {
        self.assets.others_changed()
    }

    pub fn look_at_assets(&mut self, wakes: Wakes) -> Option<News> {
        let news = self.assets.look(self.folder.root(), wakes)?;
        self.assets_came();
        Some(news)
    }

    fn assets_came(&mut self) {
        self.assets_read += 1;
        self.previews += 1;
    }

    pub fn take_outside(&mut self, outside: Outside, keep: Keep) -> Result<Option<String>, String> {
        if !outside.is_empty() {
            if self.folder.makes_a_step(&self.project, &outside, keep) {
                self.keep_what_was_taken_back()
                    .map_err(|_| self.why_it_waits())?;
            }
            let before = self.folder.on_disk(outside.files());
            self.back_up(Why::Outside, before);
            self.keep_unsaved_work();
        }
        let mut read = Vec::new();
        let taken = self.folder.take_outside(&mut self.project, outside, keep);
        for file in taken.iter().flatten() {
            read.push(file.to_string());
        }
        let lights = self.take_the_lights();
        for file in lights.iter().flatten() {
            read.push(file.to_string());
        }
        if let Ok(files) = &taken {
            let now = self.folder.on_disk(files);
            self.note_who_wrote(By::Another, &now);
        }
        self.wear();
        if !read.is_empty() {
            self.stop_preview();
            if self.level().is_none() {
                self.show_what_changed(vec![self.file.clone()]);
            }
            self.changed();
        }
        taken?;
        lights?;
        Ok((!read.is_empty()).then(|| read.join(" and ")))
    }

    fn take_the_lights(&mut self) -> Result<Vec<AssetPath>, String> {
        if !self.folder.has_other_lights(&self.project)? {
            return Ok(Vec::new());
        }
        self.keep_what_was_taken_back()
            .map_err(|_| self.why_it_waits())?;
        self.folder.read_lights_again(&mut self.project)
    }

    fn wear(&mut self) {
        let texts = material_texts(&self.folder, &self.project);
        self.assets.wear(self.folder.root(), texts.clone());
        if texts != self.worn {
            self.worn = texts;
            self.assets_read += 1;
        }
    }

    pub fn text(&self, file: &AssetPath) -> Option<&str> {
        let shown = self.text_preview.as_ref().filter(|(it, _)| it == file);
        let shown = shown.map(|(_, text)| text.as_str());
        shown.or_else(|| self.project.text(file))
    }

    pub fn preview_text(&mut self, file: &AssetPath, text: String) {
        let wanted = Some((file.clone(), text));
        if self.text_preview == wanted {
            return;
        }
        self.text_preview = wanted;
        self.wear_the_preview();
    }

    pub fn stop_text_preview(&mut self) {
        if self.text_preview.take().is_some() {
            self.wear_the_preview();
        }
    }

    fn wear_the_preview(&mut self) {
        let mut texts = material_texts(&self.folder, &self.project);
        if let Some((file, text)) = &self.text_preview {
            let inside = file.as_str().strip_prefix(ASSET_FOLDER);
            let inside = inside.and_then(|it| it.strip_prefix('/'));
            if let Some(Ok(inside)) = inside.map(AssetPath::new) {
                texts.insert(inside, Some(text.clone()));
            }
        }
        if self.assets.wear(self.folder.root(), texts) {
            self.previews += 1;
        }
    }

    pub fn files_to_add(&self, endings: &[String]) -> Vec<AssetPath> {
        let root = self.folder.root().join(ASSET_FOLDER);
        let inside = |path: &Path| {
            let path = path.strip_prefix(&root).ok()?;
            let parts: Option<Vec<&str>> = path.iter().map(|part| part.to_str()).collect();
            AssetPath::new(&parts?.join("/")).ok()
        };
        let texts = material_texts(&self.folder, &self.project);
        let files = self.assets.files().iter();
        let files = files.filter_map(|file| inside(&file.path));
        let files = files.filter(|file| !file.as_str().ends_with(MATERIAL_ENDING));
        let texts = texts.iter().filter(|(_, text)| text.is_some());
        let mut files: Vec<AssetPath> = files
            .chain(texts.map(|(file, _)| file.clone()))
            .filter(|file| {
                endings
                    .iter()
                    .any(|it| file.as_str().ends_with(it.as_str()))
            })
            .filter(|file| !is_a_model(file) || self.assets.set().mesh_in(file).is_ok())
            .collect();
        files.sort();
        files
    }

    pub fn is_unsaved(&self, file: &AssetPath) -> bool {
        self.unsaved_files.contains(file)
    }

    pub fn show_level(&mut self, file: &AssetPath) -> Result<(), String> {
        if self.project.level(file).is_none() {
            return Err(format!("{file} is not in this project"));
        }
        if *file != self.file {
            self.stop_preview();
            self.file = file.clone();
            self.is_another();
        }
        Ok(())
    }

    fn show_what_changed(&mut self, files: Vec<AssetPath>) {
        let there = |file: &AssetPath| self.project.level(file).is_some();
        let of_scripts: Vec<AssetPath> = files.iter().filter_map(level_of).collect();
        let only_scripts = files.iter().all(|file| {
            file.as_str().ends_with(SCRIPT_ENDING) || is_graph(file.as_str()) || is_text_file(file)
        });
        let of_lights = files.iter().filter_map(level_of_light).collect();
        let files = [files, of_scripts, of_lights].concat();
        let stays = files.contains(&self.file) || (only_scripts && !files.iter().any(there));
        if stays && there(&self.file) {
            return;
        }
        let next = files.into_iter().find(there);
        let any = || self.folder.first_level(&self.project).cloned();
        if let Some(file) = next.or_else(any) {
            self.file = file;
        }
    }

    fn hidden_here(&self) -> &BTreeSet<ObjectId> {
        self.hidden.get(&self.file).unwrap_or(&NOTHING_HIDDEN)
    }

    pub fn is_hidden(&self, id: &ObjectId) -> bool {
        self.hidden_here().contains(id)
    }

    pub fn hides_something(&self) -> bool {
        !self.hidden_here().is_empty()
    }

    pub fn hide(&mut self, ids: impl IntoIterator<Item = ObjectId>) {
        let hidden = self.hidden.entry(self.file.clone()).or_default();
        hidden.extend(ids);
        self.previews += 1;
    }

    pub fn show(&mut self, ids: &[ObjectId]) {
        if let Some(hidden) = self.hidden.get_mut(&self.file) {
            hidden.retain(|id| !ids.contains(id));
        }
        self.previews += 1;
    }

    pub fn show_everything(&mut self) {
        self.hidden.remove(&self.file);
        self.previews += 1;
    }

    pub fn level(&self) -> Option<&Level> {
        self.project.level(&self.file)
    }

    pub fn source(&self) -> Option<Source<'_>> {
        Some(Source {
            level: self.preview.as_ref().or_else(|| self.level())?,
            kinds: self.project.kinds(),
            assets: self.assets.set(),
            hidden: self.hidden_here(),
            added: &self.added,
        })
    }

    pub fn light(&self) -> Option<&BakedLight> {
        let file = light::light_beside(&self.file).ok()?;
        let light = self
            .light
            .get_or_init(|| light::read(self.project.light(&file)));
        light.as_ref()
    }

    pub fn light_now(&self) -> &Light {
        self.light_work.now()
    }

    pub fn light_says(&self) -> String {
        self.light_work.says()
    }

    pub fn is_baking(&self) -> bool {
        self.light_work.share().is_some()
    }

    pub(crate) fn light_work(&self) -> &LightWork {
        &self.light_work
    }

    pub(crate) fn light_work_mut(&mut self) -> &mut LightWork {
        &mut self.light_work
    }

    fn baking(&self) -> Option<Result<Baking, String>> {
        let kinds = self.project.kinds();
        let level = self.level()?;
        let has_boxes = has_light_boxes(level, kinds);
        has_boxes.then(|| Baking::of(level, kinds, self.assets.set()))
    }

    pub(crate) fn look_at_the_light(&mut self, context: &Context) {
        self.light_work.hear_the_look(false);
        if !self.light_work.needs_a_look(self.revision) {
            return;
        }
        let baking = self.baking();
        let file = light::light_beside(&self.file).ok();
        let light = file.and_then(|file| self.project.light(&file)).cloned();
        self.light_work.look(context, self.revision, baking, light);
    }

    pub(crate) fn begin_the_bake(&mut self, context: &Context) -> Result<Option<String>, String> {
        let light = light::light_beside(&self.file)?;
        let Some(baking) = self.baking() else {
            if self.project.light(&light).is_none() {
                return Err("There is no light box. Add one and lay it around a room".to_string());
            }
            let command = Command::new(&light, Edit::Light(None));
            let step = self.run(Author::Person, "Take the baked light away", vec![command]);
            let step = step.map_err(|refusal| refusal.to_string())?;
            return Ok(step.map(|step| step.name().to_string()));
        };
        let file = self.file.clone();
        self.light_work.begin(context, &file, baking?)?;
        Ok(None)
    }

    pub(crate) fn keep_the_light(&mut self, finished: Finished) -> Result<String, String> {
        let bytes = finished.bytes?;
        let light = light::light_beside(&finished.level)?;
        let command = Command::new(&light, Edit::Light(Some(bytes.into())));
        let step = self.run(Author::Person, "Bake Light", vec![command]);
        let step = step.map_err(|refusal| refusal.to_string())?;
        let seconds = finished.seconds;
        Ok(match step {
            Some(_) => format!("Baked the light of {} in {seconds:.1} s", finished.level),
            None => format!("Baked in {seconds:.1} s: the light is as it was"),
        })
    }

    pub(crate) fn forget_what_is_added(&mut self) {
        self.added = Added::default();
        self.added_at = None;
    }

    pub(crate) fn add(&mut self, adds: impl FnOnce(Source) -> Added) {
        let now = (self.revision, self.previews);
        if self.added_at == Some(now) {
            return;
        }
        self.added = Added::default();
        self.added = self.source().map(adds).unwrap_or_default();
        self.added_at = Some(now);
    }

    fn mistakes(&self) -> &[String] {
        self.mistakes.get_or_init(|| {
            let saving = self.folder.about().saving.unwrap_or_default();
            let checked = check(&self.project, &self.file, saving);
            let found = checked.found.iter().map(ToString::to_string);
            found.chain(told(&self.project)).collect()
        })
    }

    pub fn warnings(&self) -> impl Iterator<Item = String> {
        let folder = self.folder.warnings().iter().map(ToString::to_string);
        let mistakes = self.mistakes().iter().cloned();
        let old = matches!(self.light_now(), Light::Old).then(|| {
            let light = light::light_beside(&self.file).map_or(String::new(), |it| it.to_string());
            format!("{light} is older than the level. Bake the light again.")
        });
        let files = self.project.levels().map(|(file, _)| file);
        let ways = files.flat_map(|file| {
            let warnings = self.project.way_warnings(file).into_iter();
            warnings.map(move |warning| format!("{file}: {warning}"))
        });
        self.assets
            .warnings()
            .chain(folder)
            .chain(ways)
            .chain(mistakes)
            .chain(self.unreadable.iter().cloned())
            .chain(old)
    }

    pub fn run(
        &mut self,
        by: Author,
        name: &str,
        commands: Vec<Command>,
    ) -> Result<Option<&Step>, Refusal> {
        let commands = keeping_names(&self.project, commands);
        let ran = self
            .project
            .run(by, name, commands)
            .map(|step| step.is_some());
        self.stop_preview();
        if !ran? {
            return Ok(None);
        }
        if by == Author::Person {
            self.person_did_something();
        }
        if self.level().is_none() {
            self.show_what_changed(vec![self.file.clone()]);
        }
        self.changed();
        Ok(self.project.done().next_back())
    }

    pub fn undo(&mut self) -> Option<&Step> {
        self.stop_preview();
        let step = self.project.undo()?;
        self.folder.was_undone(step);
        let files = step
            .changes()
            .iter()
            .map(|change| change.undone().file.clone());
        let files = files.collect();
        self.person_did_something();
        self.show_what_changed(files);
        self.changed();
        self.project.undone().next()
    }

    pub fn redo(&mut self) -> Option<&Step> {
        self.stop_preview();
        let step = self.project.redo()?;
        self.folder.was_redone(step);
        let files = step
            .changes()
            .iter()
            .map(|change| change.done().file.clone());
        let files = files.collect();
        self.person_did_something();
        self.show_what_changed(files);
        self.changed();
        self.project.done().next_back()
    }

    pub fn preview(&mut self, edits: Vec<Edit>) -> Result<(), LevelError> {
        let level = self.project.preview(&self.file, edits)?;
        if self.source().is_some_and(|source| *source.level != level) {
            self.preview = Some(level);
            self.previews += 1;
        }
        Ok(())
    }

    pub fn stop_preview(&mut self) {
        self.previews += u64::from(self.preview.take().is_some());
    }

    pub fn save(&mut self) -> Result<Vec<AssetPath>, String> {
        self.save_by(By::Person)
    }

    fn save_by(&mut self, by: By) -> Result<Vec<AssetPath>, String> {
        self.back_up_what_is_written_over();
        let problem = self.backup_problem.clone();
        if by == By::Agent {
            self.only_with_a_backup()?;
        }
        let saved = self.folder.save(&self.project);
        self.unsaved_files = self.folder.unsaved(&self.project);
        self.keep_unsaved_work();
        self.backup_problem = self.backup_problem.take().or(problem);
        if let Ok(files) = &saved {
            let by = if self.person_is_ahead_of_backups {
                By::Person
            } else {
                by
            };
            let written = self.folder.on_disk(files);
            self.note_who_wrote(by, &written);
        }
        if self.unsaved_files.is_empty() {
            self.person_is_kept();
        }
        saved
    }

    pub fn save_level(&mut self, file: &AssetPath) -> Result<(), String> {
        self.back_up_what_is_written_over();
        let problem = self.backup_problem.clone();
        let saved = self.folder.save_level(&self.project, file);
        let written = self.folder.on_disk([file]);
        self.note_who_wrote(By::Person, &written);
        self.unsaved_files = self.folder.unsaved(&self.project);
        self.keep_unsaved_work();
        self.backup_problem = self.backup_problem.take().or(problem);
        saved
    }

    pub(crate) fn is_only_on_the_disk(&self, file: &AssetPath) -> bool {
        self.folder.is_only_on_the_disk(&self.project, file)
    }

    fn settings_after(&self, set: &Json) -> Result<ProjectFile, String> {
        let about = self.folder.about().with(set)?;
        starts_there(&about, &self.project)?;
        Ok(about)
    }

    pub(crate) fn what_would_change(&self, about: &Question) -> Result<Vec<String>, String> {
        match about {
            Question::DeleteFile(file) => {
                let files = if self.is_only_on_the_disk(file) {
                    vec![file.to_string()]
                } else {
                    let commands = deletion(&self.project, file)?.into_iter();
                    commands.map(|command| command.file.to_string()).collect()
                };
                let start = self.folder.start_without(&self.project, file);
                Ok(files.into_iter().chain(start).collect())
            }
            Question::Settings(set) => {
                let lines = set_anew(self.folder.about(), &self.settings_after(set)?);
                if lines.is_empty() {
                    return Err("the project is set like this already".to_string());
                }
                Ok(lines)
            }
            Question::DeleteObjects { level, ids } => {
                deletion_of_objects(&self.project, level, ids)?;
                let from = self.project.level(level).ok_or("there is no such level")?;
                let (all, gone) = (from.objects().len(), ids.len());
                let left = match all - gone {
                    1 => "1 object is left in it.".to_string(),
                    left => format!("{left} objects are left in it."),
                };
                let name = from.shown_name(level);
                Ok(vec![
                    format!("Delete {gone} of {all} objects in {name}?"),
                    left,
                ])
            }
            Question::PlayInWindow(level) => {
                let file = level.as_ref().unwrap_or(&self.file);
                match self.project.level(file) {
                    Some(_) => Ok(vec![file.to_string()]),
                    None => Err(format!("there is no level {file}")),
                }
            }
            Question::BringBack(name) => Ok(coming(self, name)?.lines(self)),
        }
    }

    pub(crate) fn do_as_agreed(&mut self, about: &Question) -> Result<String, String> {
        if let Question::BringBack(name) = about {
            return self.bring_back_as_agreed(name);
        }
        let lines = self.what_would_change(about)?;
        self.keep_what_is_agreed_to_go(about)?;
        match about {
            Question::DeleteFile(file) if self.is_only_on_the_disk(file) => {
                self.folder.let_go([file.clone()]);
                Ok(format!("Delete {file}"))
            }
            Question::DeleteFile(file) => {
                let commands = deletion(&self.project, file)?;
                let files: Vec<AssetPath> = commands.iter().map(|it| it.file.clone()).collect();
                let name = format!("Delete {file}");
                self.run(Author::Agent, &name, commands)
                    .map_err(|refusal| refusal.to_string())?;
                self.folder.let_go(files);
                Ok(name)
            }
            Question::Settings(set) => {
                let after = self.settings_after(set)?;
                let before = self.folder.on_disk(&AssetPath::new(PROJECT_FILE));
                self.back_up(Why::Save, before);
                self.only_with_a_backup()?;
                self.folder.change_about(after)?;
                self.is_another();
                Ok(format!("Set {}", lines.join(", ")))
            }
            Question::DeleteObjects { level, ids } => {
                let (name, commands) = deletion_of_objects(&self.project, level, ids)?;
                self.run(Author::Agent, &name, commands)
                    .map_err(|refusal| refusal.to_string())?;
                Ok(name)
            }
            Question::PlayInWindow(_) | Question::BringBack(_) => {
                Err("a project does not do this itself".to_string())
            }
        }
    }

    fn changed(&mut self) {
        self.text_preview = None;
        self.wear();
        self.is_another();
        self.unsaved_files = self.folder.unsaved(&self.project);
    }
}

impl OpenProject {
    pub fn keep_backups(&mut self) {
        match Backups::open(self.folder.root()) {
            Ok(backups) => {
                self.backups = Some(backups);
                self.back_up(Why::Opened, self.folder.all_on_disk());
            }
            Err(reason) => self.backup_problem = Some(reason),
        }
    }

    pub fn backups(&self) -> Option<&Backups> {
        self.backups.as_ref()
    }

    pub fn backup_problem(&self) -> Option<&str> {
        self.backup_problem.as_deref()
    }

    fn with_backups(&mut self, does: impl FnOnce(&mut Backups) -> Result<(), String>) {
        if let Some(backups) = &mut self.backups {
            self.backup_problem = does(backups).err();
        }
    }

    fn back_up(&mut self, why: Why, files: Vec<(AssetPath, Vec<u8>)>) {
        self.with_backups(|backups| backups.keep(why, files).map(drop));
    }

    fn note_who_wrote(&mut self, by: By, files: &[(AssetPath, Vec<u8>)]) {
        if let Some(backups) = &mut self.backups
            && let Err(reason) = backups.wrote(by, files)
        {
            self.backup_problem = Some(reason);
        }
    }

    pub(crate) fn makes_backups(&self) -> bool {
        self.backups.is_some() && self.backup_problem.is_none()
    }

    fn only_with_a_backup(&self) -> Result<(), String> {
        self.backup_problem.as_ref().map_or(Ok(()), |reason| {
            Err(format!(
                "nothing is changed, because what is here now cannot be kept as a backup: {reason}"
            ))
        })
    }

    fn keep_what_goes(
        &mut self,
        why: Why,
        project: &Project,
        more: &[AssetPath],
    ) -> Result<bool, String> {
        let mut files = self.folder.unsaved(project);
        files.extend(more.iter().cloned());
        let mut kept = self.folder.as_they_are(project);
        kept.retain(|(file, _)| files.contains(file));
        self.with_backups(|backups| backups.keep_what_goes(why, &kept));
        self.only_with_a_backup()?;
        Ok(self.backups.is_some() && !kept.is_empty())
    }

    pub(crate) fn take_away(
        &mut self,
        file: &AssetPath,
        name: &str,
        commands: Vec<Command>,
    ) -> Result<(), String> {
        let files: Vec<AssetPath> = commands.iter().map(|it| it.file.clone()).collect();
        self.keep_what_goes(Why::Removed, &self.project.clone(), &files)?;
        self.run(Author::Person, name, commands)
            .map_err(|refusal| refusal.error.to_string())?;
        self.folder.let_go([file.clone()]);
        Ok(())
    }

    fn keep_what_is_agreed_to_go(&mut self, about: &Question) -> Result<(), String> {
        let files = match about {
            Question::DeleteFile(file) if self.is_only_on_the_disk(file) => {
                let kept = self.folder.on_disk([file]);
                self.with_backups(|backups| backups.keep_what_goes(Why::Taken, &kept));
                return self.only_with_a_backup();
            }
            Question::DeleteFile(file) => {
                let commands = deletion(&self.project, file)?.into_iter();
                commands.map(|command| command.file).collect()
            }
            Question::DeleteObjects { level, .. } => vec![level.clone()],
            Question::Settings(_) | Question::PlayInWindow(_) | Question::BringBack(_) => {
                return Ok(());
            }
        };
        let now = self.project.clone();
        self.keep_what_goes(Why::Taken, &now, &files)?;
        self.keep_what_was_taken_back()?;
        self.person_is_kept();
        Ok(())
    }

    fn keep_what_was_taken_back(&mut self) -> Result<(), String> {
        if !self.has_undone_of_the_person() {
            return Ok(());
        }
        let changes = self.project.undone().flat_map(Step::changes);
        let files = changes.flat_map(|change| [change.done(), change.undone()]);
        let files: Vec<AssetPath> = files.map(|command| command.file.clone()).collect();
        let mut ahead = self.project.clone();
        while ahead.redo().is_some() {}
        self.undone_is_kept |= self.keep_what_goes(Why::Taken, &ahead, &files)?;
        Ok(())
    }

    fn why_it_waits(&self) -> String {
        let reason = self.backup_problem.as_deref().unwrap_or_default();
        format!(
            "Another program's change waits, because what you had undone cannot be kept as a backup: {reason}"
        )
    }

    pub(crate) fn tells_of_kept_undone(&mut self) -> bool {
        std::mem::take(&mut self.undone_is_kept)
    }

    fn keep_what_the_agent_takes(&mut self, after: &Project) -> Result<(), String> {
        let now = self.project.clone();
        self.keep_what_was_taken_back()?;
        if self.person_worked && !self.folder.files_with_lost_work(&now, after).is_empty() {
            self.keep_what_goes(Why::Taken, &now, &[])?;
            self.person_is_kept();
        }
        Ok(())
    }

    fn person_did_something(&mut self) {
        self.person_worked = true;
        self.person_is_ahead_of_backups = true;
    }

    fn person_is_kept(&mut self) {
        self.person_worked = false;
        self.person_is_ahead_of_backups = false;
    }

    fn has_undone_of_the_person(&self) -> bool {
        let mut undone = self.project.undone();
        undone.any(|step| step.by() == Author::Person)
    }

    fn has_work_of_the_person(&self) -> bool {
        self.person_worked || self.has_undone_of_the_person()
    }

    fn back_up_what_is_written_over(&mut self) {
        if let Some(backups) = &mut self.backups {
            let kept = backups.keep_before_saving(&self.folder, &self.unsaved_files);
            self.backup_problem = kept.err();
        }
    }

    pub fn back_up_before_play(&mut self) {
        if self.backups.is_some() {
            self.keep_unsaved_work();
            if self.backup_problem.is_none() {
                self.back_up_as_it_is(Why::Play);
            }
        }
    }

    fn back_up_as_it_is(&mut self, why: Why) {
        let unsaved = if self.person_is_ahead_of_backups {
            By::Person
        } else {
            By::Agent
        };
        let (not_saved, files) = (&self.unsaved_files, self.folder.as_they_are(&self.project));
        let Some(backups) = &mut self.backups else {
            return;
        };
        let files = files.into_iter().map(|(file, bytes)| {
            let by = if not_saved.contains(&file) {
                unsaved
            } else {
                backups.writer(&file, &bytes)
            };
            (by, file, bytes)
        });
        let files = files.collect();
        self.backup_problem = backups.keep_by(why, files).err();
        self.person_is_ahead_of_backups &= self.backup_problem.is_some();
    }

    pub fn keep_unsaved_work(&mut self) {
        if self.backups.is_some() {
            let work = self.folder.unsaved_work(&self.project);
            self.with_backups(|backups| backups.keep_unsaved(&work));
        }
    }

    pub fn leave_unsaved_work(&mut self) {
        if self.backups.is_some() {
            let work = self.folder.unsaved_work(&self.project);
            self.with_backups(|backups| backups.leave_unsaved(&work));
        }
    }

    fn copies(&self, backup: &Backup) -> Result<Vec<Copied>, String> {
        if matches!(backup.why(), Why::Left | Why::Unsaved) {
            return backup.unsaved_work();
        }
        let here: BTreeMap<AssetPath, Vec<u8>> =
            self.folder.as_they_are(&self.project).into_iter().collect();
        let files = backup.read_files()?.into_iter();
        let copies = files.map(|(file, now)| Copied {
            before: here.get(&file).cloned(),
            file,
            now,
        });
        Ok(copies.collect())
    }

    pub fn plan_to_bring_back(&self, backup: &Backup, keep: Keep) -> Result<Plan, String> {
        let copies = self.copies(backup)?;
        self.folder.plan_to_bring_back(&self.project, &copies, keep)
    }

    pub fn bring_back(&mut self, backup: &Backup, keep: Keep) -> Result<bool, String> {
        let plan = self.plan_to_bring_back(backup, keep)?;
        self.put_back(plan, Author::Person)
    }

    fn bring_back_as_agreed(&mut self, name: &str) -> Result<String, String> {
        let plan = coming(self, name)?.plan;
        let now = self.project.clone();
        self.keep_what_goes(Why::Taken, &now, &[])?;
        self.put_back(plan, Author::Agent)?;
        self.person_is_kept();
        Ok(BRINGS_BACK.to_string())
    }

    fn put_back(&mut self, plan: Plan, by: Author) -> Result<bool, String> {
        if plan.makes_a_step() {
            self.keep_what_was_taken_back()?;
        }
        self.keep_unsaved_work();
        self.back_up_as_it_is(Why::BringBack);
        if let Some(reason) = &self.backup_problem {
            return Err(format!("nothing is brought back: {reason}"));
        }
        self.stop_preview();
        let back = self
            .folder
            .bring_back_by(&mut self.project, plan, (by, BRINGS_BACK));
        if by == Author::Person {
            self.person_did_something();
        }
        if self.level().is_none() {
            self.show_what_changed(vec![self.file.clone()]);
        }
        self.changed();
        back
    }

    fn unseen(&mut self, takes: fn(&mut OpenProject) -> bool) -> bool {
        let shown = self.file.clone();
        let took = takes(self);
        if took && self.project.level(&shown).is_some() && self.file != shown {
            self.file = shown;
            self.is_another();
        }
        took
    }
}

impl Shared for OpenProject {
    fn project(&self) -> &Project {
        &self.project
    }

    fn revision(&self) -> u64 {
        self.revision
    }

    fn unsaved(&self) -> Vec<AssetPath> {
        self.unsaved_files.clone()
    }

    fn run(&mut self, by: Author, name: &str, commands: Vec<Command>) -> Result<bool, String> {
        if by == Author::Agent && self.has_work_of_the_person() {
            let mut after = self.project.clone();
            let commands = keeping_names(&after, commands.clone());
            let made = after.run(by, name, commands);
            if made.map_err(|refusal| refusal.to_string())?.is_some() {
                self.keep_what_the_agent_takes(&after)?;
            }
        }
        OpenProject::run(self, by, name, commands)
            .map(|step| step.is_some())
            .map_err(|refusal| refusal.to_string())
    }

    fn undo(&mut self) -> bool {
        let before = (self.person_worked, self.person_is_ahead_of_backups);
        let took = self.unseen(|project| OpenProject::undo(project).is_some());
        (self.person_worked, self.person_is_ahead_of_backups) = before;
        took
    }

    fn redo(&mut self) -> bool {
        let before = (self.person_worked, self.person_is_ahead_of_backups);
        let took = self.unseen(|project| OpenProject::redo(project).is_some());
        (self.person_worked, self.person_is_ahead_of_backups) = before;
        took
    }

    fn save(&mut self) -> Result<Vec<AssetPath>, String> {
        self.save_by(By::Agent)
    }

    fn rename(&mut self, what: Named, from: &str, to: &str) -> Result<Vec<String>, String> {
        let found = renaming(&self.project, what, from, to)?;
        let files = found.commands.iter().map(|command| command.file.clone());
        let files: Vec<AssetPath> = files.collect();
        let now = self.project.clone();
        self.keep_what_goes(Why::Taken, &now, &files)?;
        self.keep_what_was_taken_back()?;
        OpenProject::run(self, Author::Agent, &found.step, found.commands)
            .map_err(|refusal| refusal.to_string())?;
        self.person_is_kept();
        self.folder.let_go([found.old]);
        Ok(found.by_hand)
    }
}
