use tickora_core::path::AssetPath;

use crate::command::{Command, Edit};
use crate::id::ObjectId;
use crate::light_file::light_of;
use crate::project::{Author, Project, Step};
use crate::script::{graph_of, script_of};

pub fn deletion(project: &Project, file: &AssetPath) -> Result<Vec<Command>, String> {
    if project.level(file).is_some() {
        if project.levels().len() == 1 {
            return Err(format!("{file} is the only level, and a project needs one"));
        }
        let beside = [script_of(file), graph_of(file)].into_iter().flatten();
        let beside = beside.filter(|beside| project.script(beside).is_some());
        let beside = beside.map(|beside| Command::new(&beside, Edit::Script(None)));
        let light = light_of(file).filter(|light| project.light(light).is_some());
        let light = light.map(|light| Command::new(&light, Edit::Light(None)));
        let level = Command::new(file, Edit::DeleteFile);
        return Ok(std::iter::once(level).chain(beside).chain(light).collect());
    }
    if project.script(file).is_some() {
        return Ok(vec![Command::new(file, Edit::Script(None))]);
    }
    if project.text(file).is_some() {
        return Ok(vec![Command::new(file, Edit::Text(None))]);
    }
    Err(format!(
        "{file} is no level, script, graph, material, item or meter of this project"
    ))
}

pub fn deletion_of_objects(
    project: &Project,
    file: &AssetPath,
    ids: &[ObjectId],
) -> Result<(String, Vec<Command>), String> {
    let level = project.level(file);
    let level = level.ok_or_else(|| format!("there is no level {file}"))?;
    if let Some(gone) = ids.iter().find(|id| level.object(id).is_none()) {
        return Err(format!("{gone} is no longer in {file}"));
    }
    let what = match ids {
        [] => return Err("no object is named".to_string()),
        [id] => id.to_string(),
        ids => format!("{} objects", ids.len()),
    };
    let edits = ids.iter().map(|id| Edit::Delete(id.clone()));
    let name = format!("Delete {what} in {}", level.shown_name(file));
    Ok((name, edits.map(|edit| Command::new(file, edit)).collect()))
}

pub(crate) fn agreed_deletions(step: &Step) -> Vec<AssetPath> {
    let changes = step.changes().iter().map(|change| change.done());
    let takes = |edit: &Edit| match edit {
        Edit::Text(None) => step.by() != Author::Outside,
        Edit::DeleteFile | Edit::Script(None) => step.by() == Author::Agent,
        _ => false,
    };
    changes
        .filter(|command| takes(&command.edit))
        .map(|command| command.file.clone())
        .collect()
}

pub fn check_takes_no_file_away(project: &Project, commands: &[Command]) -> Result<(), String> {
    let takes = |command: &&Command| match &command.edit {
        Edit::DeleteFile | Edit::MoveFile(_) => project.level(&command.file).is_some(),
        Edit::Script(None) => project.script(&command.file).is_some(),
        Edit::Text(None) => project.text(&command.file).is_some(),
        _ => false,
    };
    match commands.iter().find(takes) {
        None => Ok(()),
        Some(command) => Err(format!(
            "this would take {} away, and an agent may do that only after the person agreed: use tickora_delete_file, which asks. Nothing was changed",
            command.file
        )),
    }
}
