use std::cmp::Reverse;
use std::collections::BTreeMap;

use tickora_core::path::AssetPath;
use tickora_project::folder::{ASSET_FOLDER, PROJECT_FILE};
use tickora_project::{
    Backup, Command, Edit, Json, Keep, Level, LevelError, ObjectId, Plan, Project, ProjectFile,
};

use crate::backups::{MOST_SHOWN, ago, shortened};
use crate::open::OpenProject;

const ALL_THERE: &str = "everything in this backup is there already, or was changed since then";

pub(crate) struct Coming {
    backup: Backup,
    pub plan: Plan,
    after: Project,
    about: Option<ProjectFile>,
}

struct Told<'a> {
    file: &'a AssetPath,
    lost: usize,
    line: String,
}

fn counted(count: usize) -> String {
    match count {
        1 => "1 object".to_string(),
        count => format!("{count} objects"),
    }
}

fn gone_from<'a>(now: &'a Level, after: &'a Level) -> impl Iterator<Item = &'a ObjectId> {
    let ids = now.objects().map(|object| object.id());
    ids.filter(move |id| after.object(id).is_none())
}

fn told<'a>(file: &'a AssetPath, now: &Project, after: &Project) -> Told<'a> {
    let mut lost = 0;
    let line = match (now.level(file), after.level(file)) {
        (Some(now), Some(after)) => {
            lost = gone_from(now, after).count();
            let [before, then] = [now, after].map(|level| counted(level.objects().len()));
            let goes = match lost {
                0 => String::new(),
                lost => format!(", and loses {}", counted(lost)),
            };
            format!("{file}: has {before} now and {then} then{goes}")
        }
        (None, Some(after)) => {
            let then = counted(after.objects().len());
            format!("{file}: comes back with {then}")
        }
        _ if now.text(file).or_else(|| now.script(file)).is_none() => format!("{file}: comes back"),
        _ => format!("{file}: changes"),
    };
    Told { file, lost, line }
}

fn turn_of(file: &AssetPath, after: &Project) -> usize {
    if after.level(file).is_some() {
        0
    } else if after.script(file).is_some() {
        1
    } else if file.as_str().starts_with(ASSET_FOLDER) {
        3
    } else {
        2
    }
}

fn fitting(told: &[Told]) -> String {
    let (shown, hidden) = told.split_at(told.len().min(MOST_SHOWN));
    let mut lines: Vec<String> = shown.iter().map(|it| it.line.clone()).collect();
    let more = match hidden.len() {
        0 => return lines.join("\n"),
        1 => "and 1 more file".to_string(),
        count => format!("and {count} more files"),
    };
    let lost: usize = hidden.iter().map(|it| it.lost).sum();
    lines.push(match lost {
        0 => more,
        lost => format!("{more}, where {} go away", counted(lost)),
    });
    lines.join("\n")
}

fn backup_named(project: &OpenProject, name: &str) -> Result<Backup, String> {
    let backups = project.backups().ok_or("this editor keeps no backups")?;
    backups.named(name)
}

pub(crate) fn starts_there(about: &ProjectFile, project: &Project) -> Result<(), String> {
    match &about.first_level {
        Some(file) if project.level(file).is_none() => {
            Err(format!("there is no level {file} for the game to start in"))
        }
        _ => Ok(()),
    }
}

pub(crate) fn set_anew(before: &ProjectFile, after: &ProjectFile) -> Vec<String> {
    let told = |value: Option<Json>| {
        value.map_or_else(|| "the usual".to_string(), |value| value.compact())
    };
    let pairs = before.settings().into_iter().zip(after.settings());
    let changes = pairs.filter(|(before, after)| before != after);
    let lines = changes.map(|((name, before), (_, after))| {
        format!("{name}: from {} to {}", told(before), told(after))
    });
    lines.collect()
}

pub(crate) fn coming(project: &OpenProject, name: &str) -> Result<Coming, String> {
    let backup = backup_named(project, name)?;
    let plan = project.plan_to_bring_back(&backup, Keep::Mine)?;
    if plan.is_empty() {
        return Err(ALL_THERE.to_string());
    }
    let after = plan.after(project.project())?;
    let failed =
        |error: LevelError| format!("the backup of {PROJECT_FILE} cannot be read: {error}");
    let about = plan.bytes_at_once(PROJECT_FILE).map(ProjectFile::read);
    let about = about.transpose().map_err(failed)?;
    if let Some(about) = &about {
        starts_there(about, &after)?;
    }
    Ok(Coming {
        backup,
        plan,
        after,
        about,
    })
}

impl Coming {
    pub fn taken_away(&self, now: &Project) -> Vec<Command> {
        let mut gone = Vec::new();
        for file in self.plan.files() {
            let (Some(before), Some(after)) = (now.level(file), self.after.level(file)) else {
                continue;
            };
            let ids = gone_from(before, after).cloned();
            gone.extend(ids.map(|id| Command::new(file, Edit::Delete(id))));
        }
        gone
    }

    pub fn lines(&self, project: &OpenProject) -> Vec<String> {
        let (now, after) = (project.project(), &self.after);
        let changes = self.plan.files().into_iter();
        let mut changes: Vec<Told> = changes.map(|file| told(file, now, after)).collect();
        changes.sort_by_key(|it| (turn_of(it.file, after), Reverse(it.lost), it.file));
        let mut lines = Vec::new();
        let lost: usize = changes.iter().map(|it| it.lost).sum();
        if lost > 0 {
            lines.push(format!("It takes away {}.", counted(lost)));
        }
        lines.push(format!(
            "{}, {}.",
            self.backup.why().about(),
            ago(self.backup.seconds_ago()).to_lowercase()
        ));
        if !changes.is_empty() {
            lines.push(fitting(&changes));
        }
        if let Some(about) = &self.about {
            let set = set_anew(project.folder().about(), about).into_iter();
            lines.extend(set.map(|line| format!("{PROJECT_FILE}, {line}")));
        }
        let at_once = self.plan.written_at_once();
        let at_once: Vec<String> = at_once
            .map(|file| format!("{file}: written at once, Undo does not take it back"))
            .collect();
        let mut stays: BTreeMap<&AssetPath, usize> = BTreeMap::new();
        for clash in self.plan.clashes() {
            *stays.entry(&clash.file).or_default() += 1;
        }
        let stays = stays.into_iter().map(|(file, count)| {
            let changes = if count == 1 { "change" } else { "changes" };
            format!("{file}: kept as it is now where it changed later, {count} {changes}")
        });
        for some in [at_once, stays.collect()] {
            if !some.is_empty() {
                lines.push(shortened(some.into_iter()));
            }
        }
        lines
    }
}
