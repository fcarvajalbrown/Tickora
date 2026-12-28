use std::collections::BTreeMap;

use tickora_core::path::AssetPath;
use tickora_project::{Backup, Keep, Level, Project};

use crate::backups::{ago, shortened};
use crate::open::OpenProject;

const ALL_THERE: &str = "everything in this backup is there already, or was changed since then";

fn counted(level: &Level) -> String {
    match level.objects().len() {
        1 => "1 object".to_string(),
        count => format!("{count} objects"),
    }
}

fn told(file: &AssetPath, now: &Project, after: &Project) -> String {
    match (now.level(file), after.level(file)) {
        (Some(now), Some(after)) => format!(
            "{file}: has {} now and {} then",
            counted(now),
            counted(after)
        ),
        (None, Some(after)) => format!("{file}: comes back with {}", counted(after)),
        _ if now.text(file).or_else(|| now.script(file)).is_none() => format!("{file}: comes back"),
        _ => format!("{file}: changes"),
    }
}

pub(crate) fn backup_named(project: &OpenProject, name: &str) -> Result<Backup, String> {
    let backups = project.backups().ok_or("this editor keeps no backups")?;
    backups.named(name)
}

pub(crate) fn what_comes_back(project: &OpenProject, name: &str) -> Result<Vec<String>, String> {
    let backup = backup_named(project, name)?;
    let plan = project.plan_to_bring_back(&backup, Keep::Mine)?;
    if plan.is_empty() {
        return Err(ALL_THERE.to_string());
    }
    let after = plan.after(project.project())?;
    let changes = plan.files().into_iter();
    let changes: Vec<String> = changes
        .map(|file| told(file, project.project(), &after))
        .collect();
    let mut lines = vec![format!(
        "{}, {}.",
        backup.why().about(),
        ago(backup.seconds_ago()).to_lowercase()
    )];
    if !changes.is_empty() {
        lines.push(shortened(changes.into_iter()));
    }
    let at_once = plan.written_at_once();
    lines
        .extend(at_once.map(|file| format!("{file}: written at once, Undo does not take it back")));
    let mut stays: BTreeMap<&AssetPath, usize> = BTreeMap::new();
    for clash in plan.clashes() {
        *stays.entry(&clash.file).or_default() += 1;
    }
    let stays = stays.into_iter();
    lines.extend(stays.map(|(file, count)| {
        let changes = if count == 1 { "change" } else { "changes" };
        format!("{file}: kept as it is now where it changed later, {count} {changes}")
    }));
    Ok(lines)
}
