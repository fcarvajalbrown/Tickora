use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use egui::Context;
use tickora_assets::Texts;
use tickora_core::path::AssetPath;
use tickora_level::{
    Added, BakedLight, Baking, ProjectAssets, Source, has_light_boxes, material_texts,
};
use tickora_link::Shared;
use tickora_project::folder::ASSET_FOLDER;
use tickora_project::{
    Author, Command, Edit, Kinds, Level, LevelError, MATERIAL_ENDING, MODELS, ObjectId, Project,
    ProjectFolder, Refusal, SCRIPT_ENDING, Step, is_text_file, level_of, level_of_light,
};
use tickora_script::check;
use tickora_script::wiring::keeping_names;

use crate::light::{self, Finished, Light, LightWork};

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

    pub fn assets_read(&self) -> u64 {
        self.assets_read
    }

    pub fn read_again(&mut self) -> Result<Option<String>, String> {
        let mut read = Vec::new();
        let texts = self.folder.read_scripts_again(&mut self.project);
        for file in texts.iter().flatten() {
            read.push(file.to_string());
        }
        let lights = self.folder.read_lights_again(&mut self.project);
        for file in lights.iter().flatten() {
            read.push(file.to_string());
        }
        self.wear();
        if self.assets.refresh(self.folder.root()) {
            self.assets_read += 1;
            read.insert(0, "the assets".to_string());
        }
        if !read.is_empty() {
            self.stop_preview();
            self.changed();
        }
        texts?;
        lights?;
        Ok((!read.is_empty()).then(|| read.join(" and ")))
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
        let only_scripts = files
            .iter()
            .all(|file| file.as_str().ends_with(SCRIPT_ENDING) || is_text_file(file));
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

    pub(crate) fn is_too_dark(&self) -> bool {
        self.added.too_dark_to_edit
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
            checked.found.iter().map(ToString::to_string).collect()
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
        if self.level().is_none() {
            self.show_what_changed(vec![self.file.clone()]);
        }
        self.changed();
        Ok(self.project.done().next_back())
    }

    pub fn undo(&mut self) -> Option<&Step> {
        self.stop_preview();
        let step = self.project.undo()?;
        let files = step
            .changes()
            .iter()
            .map(|change| change.undone().file.clone());
        let files = files.collect();
        self.show_what_changed(files);
        self.changed();
        self.project.undone().next()
    }

    pub fn redo(&mut self) -> Option<&Step> {
        self.stop_preview();
        let step = self.project.redo()?;
        let files = step
            .changes()
            .iter()
            .map(|change| change.done().file.clone());
        let files = files.collect();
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
        let saved = self.folder.save(&self.project);
        self.unsaved_files = self.folder.unsaved(&self.project);
        saved
    }

    pub fn save_level(&mut self, file: &AssetPath) -> Result<(), String> {
        let saved = self.folder.save_level(&self.project, file);
        self.unsaved_files = self.folder.unsaved(&self.project);
        saved
    }

    fn changed(&mut self) {
        self.text_preview = None;
        self.wear();
        self.is_another();
        self.unsaved_files = self.folder.unsaved(&self.project);
    }
}

impl OpenProject {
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
        OpenProject::run(self, by, name, commands)
            .map(|step| step.is_some())
            .map_err(|refusal| refusal.to_string())
    }

    fn undo(&mut self) -> bool {
        self.unseen(|project| OpenProject::undo(project).is_some())
    }

    fn redo(&mut self) -> bool {
        self.unseen(|project| OpenProject::redo(project).is_some())
    }

    fn save(&mut self) -> Result<Vec<AssetPath>, String> {
        OpenProject::save(self)
    }
}
