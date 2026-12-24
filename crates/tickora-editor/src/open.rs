use std::collections::BTreeSet;
use std::path::Path;

use tickora_core::path::AssetPath;
use tickora_level::{Added, ProjectAssets, Source};
use tickora_project::{
    Author, Command, Edit, Kinds, Level, LevelError, ObjectId, Project, ProjectFolder, Refusal,
    Step,
};

static NOTHING_HIDDEN: BTreeSet<ObjectId> = BTreeSet::new();

pub struct OpenProject {
    folder: ProjectFolder,
    project: Project,
    assets: ProjectAssets,
    file: AssetPath,
    revision: u64,
    preview: Option<Level>,
    previews: u64,
    unsaved_files: Vec<AssetPath>,
    added: Added,
    added_at: Option<(u64, u64)>,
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
        assets.refresh(root);
        let unsaved_files = folder.unsaved(&project);
        Ok(OpenProject {
            folder,
            project,
            assets,
            file,
            revision: 0,
            preview: None,
            previews: 0,
            unsaved_files,
            added: Added::default(),
            added_at: None,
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
            self.revision += 1;
        }
        Ok(())
    }

    fn show_what_changed(&mut self, files: Vec<AssetPath>) {
        let there = |file: &AssetPath| self.project.level(file).is_some();
        if files.contains(&self.file) && there(&self.file) {
            return;
        }
        if let Some(file) = files.into_iter().find(there) {
            self.file = file;
        }
    }

    pub fn level(&self) -> Option<&Level> {
        self.project.level(&self.file)
    }

    pub fn source(&self) -> Option<Source<'_>> {
        Some(Source {
            level: self.preview.as_ref().or_else(|| self.level())?,
            kinds: self.project.kinds(),
            assets: self.assets.set(),
            hidden: &NOTHING_HIDDEN,
            added: &self.added,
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

    pub fn warnings(&self) -> impl Iterator<Item = String> {
        let assets = self.assets.problem().map(str::to_string);
        let folder = self.folder.warnings().iter().map(ToString::to_string);
        assets.into_iter().chain(folder)
    }

    pub fn run(
        &mut self,
        by: Author,
        name: &str,
        commands: Vec<Command>,
    ) -> Result<Option<&Step>, Refusal> {
        let ran = self
            .project
            .run(by, name, commands)
            .map(|step| step.is_some());
        self.stop_preview();
        if !ran? {
            return Ok(None);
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

    fn changed(&mut self) {
        self.revision += 1;
        self.unsaved_files = self.folder.unsaved(&self.project);
    }
}
