use tickora_core::path::AssetPath;

use crate::error::Warning;
use crate::item_file::{ITEM_ENDING, ITEM_FOLDER};
use crate::meter_file::{METER_ENDING, METER_FOLDER};
use crate::project::Project;
use crate::table_file::{TABLE_ENDING, TABLE_FOLDER};

pub const MATERIAL_FOLDER: &str = "assets/materials/";
pub const MATERIAL_ENDING: &str = ".material.json";
pub(crate) const TEXT_FILES: [(&str, &str); 4] = [
    (MATERIAL_FOLDER, MATERIAL_ENDING),
    (ITEM_FOLDER, ITEM_ENDING),
    (METER_FOLDER, METER_ENDING),
    (TABLE_FOLDER, TABLE_ENDING),
];

pub fn material_file(name: &str) -> Result<AssetPath, String> {
    AssetPath::new(&format!("{MATERIAL_FOLDER}{name}{MATERIAL_ENDING}"))
}

pub fn material_name(file: &AssetPath) -> Option<&str> {
    let name = file.as_str().strip_prefix(MATERIAL_FOLDER)?;
    name.strip_suffix(MATERIAL_ENDING)
        .filter(|name| !name.is_empty() && !name.ends_with('/'))
}

pub fn is_text_file(file: &AssetPath) -> bool {
    TEXT_FILES.iter().any(|(folder, ending)| {
        let inside = file.as_str().strip_prefix(folder);
        inside.is_some() && file.file_name().len() > ending.len() && file.as_str().ends_with(ending)
    })
}

pub(crate) fn check_name(file: &AssetPath) -> Result<(), String> {
    if is_text_file(file) {
        return Ok(());
    }
    let known = TEXT_FILES.map(|(folder, ending)| format!("{folder}rock{ending}"));
    Err(format!(
        "such a text file is called like {}, found {:?}",
        known.join(" or "),
        file.as_str()
    ))
}

pub(crate) fn text_of<'a>(project: &'a Project, file: &AssetPath) -> Option<&'a str> {
    project.script(file).or_else(|| project.text(file))
}

pub(crate) fn all_texts(project: &Project) -> impl Iterator<Item = (&AssetPath, &str)> {
    project.functions().chain(project.texts())
}

pub(crate) fn texts_described(
    project: &Project,
    folder: &str,
    ending: &str,
    mut read: impl FnMut(&str, &[u8]) -> Result<Vec<String>, String>,
) -> Vec<Warning> {
    let mut told = Vec::new();
    for (file, text) in project.texts() {
        let name = file.as_str().strip_prefix(folder);
        let Some(name) = name.and_then(|name| name.strip_suffix(ending)) else {
            continue;
        };
        match read(name, text.as_bytes()) {
            Ok(reasons) => told.extend(reasons.iter().map(|it| format!("{file}: {it}"))),
            Err(reason) => told.push(format!("{file} is not read: {reason}")),
        }
    }
    told.into_iter()
        .map(|reason| Warning {
            object: None,
            reason,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_material_has_a_name_and_a_place() {
        let brass = material_file("meshes/lantern.glb/brass").unwrap();
        assert_eq!(material_name(&brass), Some("meshes/lantern.glb/brass"));
        assert_eq!(check_name(&brass), Ok(()));
        for bad in [
            "assets/materials/.material.json",
            "assets/rock.material.json",
            "assets/materials/rock.json",
        ] {
            let bad = AssetPath::new(bad).unwrap();
            assert!(check_name(&bad).is_err(), "{bad}");
            assert_eq!(material_name(&bad), None);
        }
        assert!(material_file("../rock").is_err());
    }
}
