use std::collections::BTreeSet;
use std::path::Path;

use tickora_core::path::AssetPath;
use tickora_level::{ProjectAssets, Source};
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
    unsaved: bool,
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
        let unsaved = !folder.unsaved(&project).is_empty();
        Ok(OpenProject {
            folder,
            project,
            assets,
            file,
            revision: 0,
            preview: None,
            previews: 0,
            unsaved,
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
        self.unsaved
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
        })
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
        self.project.undo()?;
        self.changed();
        self.project.undone().next()
    }

    pub fn redo(&mut self) -> Option<&Step> {
        self.stop_preview();
        self.project.redo()?;
        self.changed();
        self.project.done().next_back()
    }

    pub fn preview(&mut self, edit: Edit) -> Result<(), LevelError> {
        let level = self.project.preview(Command::new(&self.file, edit))?;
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
        self.unsaved = !self.folder.unsaved(&self.project).is_empty();
        saved
    }

    fn changed(&mut self) {
        self.revision += 1;
        self.unsaved = !self.folder.unsaved(&self.project).is_empty();
    }
}
