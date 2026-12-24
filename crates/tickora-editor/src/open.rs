use std::collections::BTreeSet;
use std::path::Path;

use tickora_core::path::AssetPath;
use tickora_level::{ProjectAssets, Source};
use tickora_project::{
    Author, Command, Kinds, Level, ObjectId, Project, ProjectFolder, Refusal, Step,
};

static NOTHING_HIDDEN: BTreeSet<ObjectId> = BTreeSet::new();

pub struct OpenProject {
    folder: ProjectFolder,
    project: Project,
    assets: ProjectAssets,
    file: AssetPath,
    revision: u64,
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
        Ok(OpenProject {
            folder,
            project,
            assets,
            file,
            revision: 0,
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

    pub fn level(&self) -> Option<&Level> {
        self.project.level(&self.file)
    }

    pub fn source(&self) -> Option<Source<'_>> {
        Some(Source {
            level: self.level()?,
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
        let step = self.project.run(by, name, commands)?;
        self.revision += u64::from(step.is_some());
        Ok(step)
    }

    pub fn undo(&mut self) -> Option<&Step> {
        let step = self.project.undo()?;
        self.revision += 1;
        Some(step)
    }

    pub fn redo(&mut self) -> Option<&Step> {
        let step = self.project.redo()?;
        self.revision += 1;
        Some(step)
    }
}
