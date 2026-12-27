use tickora_core::path::AssetPath;

use crate::error::LevelError;
use crate::graph::{GRAPH_ENDING, GRAPH_FOLDER};
use crate::project::{LEVEL_ENDING, LEVEL_FOLDER, check_not_taken};

pub const SCRIPT_FOLDER: &str = "scripts/";
pub const SCRIPT_ENDING: &str = ".rhai";

pub fn script_of(level: &AssetPath) -> Option<AssetPath> {
    let name = level.as_str().strip_suffix(LEVEL_ENDING)?;
    AssetPath::new(&format!("{name}{SCRIPT_ENDING}")).ok()
}

pub fn graph_of(level: &AssetPath) -> Option<AssetPath> {
    let name = level.as_str().strip_suffix(LEVEL_ENDING)?;
    AssetPath::new(&format!("{name}{GRAPH_ENDING}")).ok()
}

pub fn is_graph(file: &str) -> bool {
    file.ends_with(GRAPH_ENDING)
}

pub fn is_shared(file: &str) -> bool {
    file.starts_with(SCRIPT_FOLDER) || file.starts_with(GRAPH_FOLDER)
}

pub fn level_of(script: &AssetPath) -> Option<AssetPath> {
    let text = script.as_str();
    let name = text
        .strip_suffix(SCRIPT_ENDING)
        .or_else(|| text.strip_suffix(GRAPH_ENDING))?;
    let level = name.starts_with(LEVEL_FOLDER);
    let file = level.then(|| AssetPath::new(&format!("{name}{LEVEL_ENDING}")))?;
    file.ok()
}

pub(crate) fn check_name(file: &AssetPath) -> Result<(), String> {
    let text = file.as_str();
    let (shared, ending) = if is_graph(text) {
        (GRAPH_FOLDER, GRAPH_ENDING)
    } else {
        (SCRIPT_FOLDER, SCRIPT_ENDING)
    };
    let is_inside = [LEVEL_FOLDER, shared]
        .iter()
        .any(|folder| text.starts_with(folder));
    let has_a_name = file
        .file_name()
        .strip_suffix(ending)
        .is_some_and(|name| !name.is_empty());
    if is_inside && has_a_name {
        Ok(())
    } else if is_graph(text) {
        Err(format!(
            "a graph is a file like {LEVEL_FOLDER}cellar{GRAPH_ENDING} or {GRAPH_FOLDER}doors{GRAPH_ENDING}, found {text:?}"
        ))
    } else {
        Err(format!(
            "a script is a file like {LEVEL_FOLDER}cellar{SCRIPT_ENDING} or {SCRIPT_FOLDER}doors{SCRIPT_ENDING}, found {text:?}"
        ))
    }
}

pub(crate) fn readable(
    mut files: Vec<AssetPath>,
    has_a_level: impl Fn(&AssetPath) -> bool,
) -> (Vec<AssetPath>, Vec<String>) {
    files.sort_by_key(|file| (!has_a_level(file), file.clone()));
    let mut kept: Vec<AssetPath> = Vec::new();
    let mut refused = Vec::new();
    for file in files {
        let fits = check_name(&file)
            .map_err(LevelError::new)
            .and_then(|()| check_not_taken(&file, kept.iter()));
        match fits {
            Ok(()) => kept.push(file),
            Err(reason) => refused.push(format!("{file} is not read: {reason}")),
        }
    }
    kept.sort();
    (kept, refused)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(text: &str) -> AssetPath {
        AssetPath::new(text).unwrap()
    }

    #[test]
    fn a_level_and_its_script_have_the_same_name() {
        let level = path("levels/a/cellar.level.json");
        let script = path("levels/a/cellar.rhai");
        assert_eq!(script_of(&level).as_ref(), Some(&script));
        assert_eq!(level_of(&script), Some(level));
        assert_eq!(level_of(&path("scripts/doors.rhai")), None);
        assert_eq!(script_of(&script), None);
    }

    #[test]
    fn of_two_names_that_differ_in_case_one_is_read_and_a_level_keeps_its_own() {
        let files = [
            "levels/Cellar",
            "levels/cellar",
            "scripts/Doors",
            "scripts/doors",
        ];
        let files = files.map(|name| path(&format!("{name}.rhai")));
        let cellar = path("levels/cellar.level.json");
        let (kept, refused) = readable(files.to_vec(), |file| {
            level_of(file).as_ref() == Some(&cellar)
        });
        assert_eq!(kept, [files[1].clone(), files[2].clone()]);
        assert_eq!(
            refused,
            [
                r#"levels/Cellar.rhai is not read: the name "levels/Cellar.rhai" is taken by "levels/cellar.rhai""#,
                r#"scripts/doors.rhai is not read: the name "scripts/doors.rhai" is taken by "scripts/Doors.rhai""#,
            ]
        );
    }

    #[test]
    fn a_graph_lies_beside_its_level_or_in_the_folder_of_graphs() {
        let level = path("levels/a/cellar.level.json");
        let graph = path("levels/a/cellar.graph.json");
        assert_eq!(graph_of(&level).as_ref(), Some(&graph));
        assert_eq!(level_of(&graph), Some(level));
        assert_eq!(level_of(&path("graphs/doors.graph.json")), None);
        for good in [
            "levels/a.graph.json",
            "graphs/a.graph.json",
            "graphs/b/a.graph.json",
        ] {
            assert_eq!(check_name(&path(good)), Ok(()));
            assert!(is_graph(good));
        }
        for bad in ["a.graph.json", "graphs/.graph.json", "scripts/a.graph.json"] {
            assert!(check_name(&path(bad)).is_err(), "{bad}");
        }
        assert!(is_shared("graphs/a.graph.json") && is_shared("scripts/a.rhai"));
        assert!(!is_shared("levels/a.graph.json"));
    }

    #[test]
    fn a_script_lies_beside_its_level_or_in_the_folder_of_scripts() {
        for good in ["levels/a.rhai", "scripts/a.rhai", "scripts/b/a.rhai"] {
            assert_eq!(check_name(&path(good)), Ok(()));
        }
        for bad in ["a.rhai", "scripts/.rhai", "scripts/a.txt", "assets/a.rhai"] {
            assert!(check_name(&path(bad)).is_err(), "{bad}");
        }
    }
}
