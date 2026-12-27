use tickora_core::path::AssetPath;

use crate::command::{Command, Edit};
use crate::project::Project;
use crate::script::{graph_of, script_of};

pub fn deletion(project: &Project, file: &AssetPath) -> Result<Vec<Command>, String> {
    if project.level(file).is_some() {
        if project.levels().len() == 1 {
            return Err(format!("{file} is the only level, and a project needs one"));
        }
        let beside = [script_of(file), graph_of(file)].into_iter().flatten();
        let beside = beside.filter(|beside| project.script(beside).is_some());
        let beside = beside.map(|beside| Command::new(&beside, Edit::Script(None)));
        let level = Command::new(file, Edit::DeleteFile);
        return Ok(std::iter::once(level).chain(beside).collect());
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
