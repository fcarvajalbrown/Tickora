use tickora_core::path::AssetPath;

use crate::command::{Command, Edit};
use crate::folder::level_file;
use crate::kind::Value;
use crate::level::Level;
use crate::light_file::light_of;
use crate::project::Project;
use crate::script::{graph_of, script_of};

const PUSHES_THINGS: &str = "pushes_things";

#[derive(Clone, Debug, PartialEq)]
pub struct NewLevel {
    pub file: AssetPath,
    pub step: String,
    pub commands: Vec<Command>,
}

pub fn level_file_named(name: &str) -> Result<AssetPath, String> {
    let words = name.split(|letter: char| !letter.is_alphanumeric());
    let words: Vec<String> = words
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    if words.is_empty() {
        return Err("Write a name with letters or digits".to_string());
    }
    AssetPath::new(&level_file(&words.join("_")))
}

pub fn new_level(project: &Project, name: &str) -> Result<NewLevel, String> {
    let name = name.trim();
    let file = level_file_named(name)?;
    let mut level = Level::new(name);
    level
        .set_world(project.kinds(), PUSHES_THINGS, Value::Flag(true))
        .map_err(|error| error.to_string())?;
    let create = Edit::CreateFile(level);
    Ok(NewLevel {
        step: format!("New level {name}"),
        commands: vec![Command::new(&file, create)],
        file: free(project, file)?,
    })
}

pub fn copied_level(project: &Project, from: &AssetPath, name: &str) -> Result<NewLevel, String> {
    let name = name.trim();
    let file = free(project, level_file_named(name)?)?;
    let level = project.level(from);
    let mut level = level
        .ok_or_else(|| format!("there is no level {from}"))?
        .clone();
    level.name = name.to_string();
    let mut commands = vec![Command::new(&file, Edit::CreateFile(level))];
    for beside in [script_of, graph_of] {
        let (Some(from), Some(to)) = (beside(from), beside(&file)) else {
            continue;
        };
        if project.script(&to).is_some() {
            return Err(format!(
                "{to} is already there, and this would write over it. Choose another name"
            ));
        }
        if let Some(text) = project.script(&from) {
            let copy = Edit::Script(Some(text.to_string()));
            commands.push(Command::new(&to, copy));
        }
    }
    if let (Some(from), Some(to)) = (light_of(from), light_of(&file))
        && let Some(light) = project.light(&from)
    {
        commands.push(Command::new(&to, Edit::Light(Some(light.clone()))));
    }
    Ok(NewLevel {
        step: format!("Save level {name}"),
        commands,
        file,
    })
}

fn free(project: &Project, file: AssetPath) -> Result<AssetPath, String> {
    match project.level(&file) {
        Some(_) => Err(format!("{file} is already there. Choose another name")),
        None => Ok(file),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deletion::deletion;
    use crate::kind::Kinds;
    use crate::light_file::LightBytes;
    use crate::project::Author;

    fn cellar() -> (Project, AssetPath) {
        let file = AssetPath::new("levels/cellar.level.json").unwrap();
        let level = Level::new("Cellar");
        let project = Project::new(Kinds::engine(), [(file.clone(), level)]).unwrap();
        let beside = [script_of(&file), graph_of(&file)].map(Option::unwrap);
        let scripts = beside.map(|file| (file.clone(), format!("text of {file}")));
        (project.with_scripts(scripts).unwrap(), file)
    }

    #[test]
    fn a_file_is_named_after_the_words_of_the_level() {
        let file = |name| level_file_named(name).map(|file| file.to_string());
        let store = "levels/coal_store_2.level.json";
        assert_eq!(file(" Coal: store/2 ").as_deref(), Ok(store));
        assert!(file(" ../ ").is_err() && file("").is_err());
    }

    #[test]
    fn the_baked_light_goes_with_a_copy_and_with_a_level_taken_away() {
        let (project, from) = cellar();
        let light = light_of(&from).unwrap();
        let bytes = LightBytes::from(&b"light"[..]);
        let lights = [(light.clone(), bytes.clone())];
        let mut project = project.with_lights(lights).unwrap();
        let copy = copied_level(&project, &from, "Attic").unwrap();
        project
            .run(Author::Person, &copy.step, copy.commands)
            .unwrap();
        assert_eq!(project.light(&light_of(&copy.file).unwrap()), Some(&bytes));
        let gone = deletion(&project, &from).unwrap();
        project.run(Author::Person, "Delete", gone).unwrap();
        assert_eq!(project.light(&light), None);
        project.undo().unwrap();
        assert_eq!(project.light(&light), Some(&bytes));
    }

    #[test]
    fn a_copy_brings_the_script_and_the_graph_and_goes_back_in_one_step() {
        let (mut project, from) = cellar();
        let copy = copied_level(&project, &from, " Attic ").unwrap();
        assert_eq!(copy.step, "Save level Attic");
        project
            .run(Author::Agent, &copy.step, copy.commands)
            .unwrap();
        assert_eq!(project.level(&copy.file).unwrap().name, "Attic");
        for beside in [script_of, graph_of] {
            let was = project.script(&beside(&from).unwrap());
            assert!(was.is_some());
            assert_eq!(project.script(&beside(&copy.file).unwrap()), was);
        }
        project.undo().unwrap();
        assert_eq!(
            (project.levels().len(), project.functions().count()),
            (1, 2)
        );
    }

    #[test]
    fn nothing_that_is_there_is_written_over() {
        let (project, from) = cellar();
        for told in [
            new_level(&project, "CELLAR"),
            copied_level(&project, &from, "cellar"),
        ] {
            assert!(told.unwrap_err().contains("is already there"));
        }
        for left in ["levels/attic.rhai", "levels/attic.graph.json"] {
            let left = AssetPath::new(left).unwrap();
            let project = project
                .clone()
                .with_scripts([(left.clone(), String::new())]);
            let told = copied_level(&project.unwrap(), &from, "Attic").unwrap_err();
            assert!(told.starts_with(left.as_str()), "{told}");
        }
    }
}
