use std::collections::BTreeMap;
use std::sync::Arc;

use tickora_core::path::AssetPath;

use crate::project::{LEVEL_ENDING, LEVEL_FOLDER, Project};

pub const LIGHT_ENDING: &str = ".light.tkp";

pub type LightBytes = Arc<[u8]>;

#[derive(Clone, Debug, Default)]
pub(crate) struct SavedLights(pub(crate) BTreeMap<AssetPath, LightBytes>);

pub fn light_of(level: &AssetPath) -> Option<AssetPath> {
    let stem = level.as_str().strip_suffix(LEVEL_ENDING)?;
    AssetPath::new(&format!("{stem}{LIGHT_ENDING}")).ok()
}

pub fn level_of_light(light: &AssetPath) -> Option<AssetPath> {
    let stem = light.as_str().strip_suffix(LIGHT_ENDING)?;
    AssetPath::new(&format!("{stem}{LEVEL_ENDING}")).ok()
}

pub(crate) fn check_name(file: &AssetPath) -> Result<(), String> {
    let is_good = file.as_str().starts_with(LEVEL_FOLDER)
        && file
            .file_name()
            .strip_suffix(LIGHT_ENDING)
            .is_some_and(|name| !name.is_empty());
    if is_good {
        return Ok(());
    }
    Err(format!(
        "baked light is a file like {LEVEL_FOLDER}cellar{LIGHT_ENDING}, found {:?}",
        file.as_str()
    ))
}

pub fn light_text(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn read_light_text(text: &str) -> Result<LightBytes, String> {
    let digits: Option<Vec<u32>> = text.chars().map(|digit| digit.to_digit(16)).collect();
    let digits = digits.filter(|digits| digits.len().is_multiple_of(2));
    let digits = digits.ok_or("baked light is written as pairs of the digits 0 to f")?;
    Ok(digits
        .chunks_exact(2)
        .map(|pair| (pair[0] * 16 + pair[1]) as u8)
        .collect())
}

impl SavedLights {
    pub fn differs(&self, file: &AssetPath, bytes: &LightBytes) -> bool {
        self.0.get(file).is_none_or(|saved| saved != bytes)
    }

    pub fn gone<'a>(&'a self, project: &'a Project) -> impl Iterator<Item = &'a AssetPath> {
        self.0.keys().filter(|file| project.light(file).is_none())
    }

    pub fn changed<'a>(
        &self,
        project: &'a Project,
    ) -> impl Iterator<Item = (&'a AssetPath, &'a LightBytes)> {
        project
            .lights()
            .filter(|(file, bytes)| self.differs(file, bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_lies_beside_its_level() {
        let level = AssetPath::new("levels/deep/well.level.json").unwrap();
        let light = light_of(&level).unwrap();
        assert_eq!(light.as_str(), "levels/deep/well.light.tkp");
        assert_eq!(level_of_light(&light), Some(level.clone()));
        assert_eq!(check_name(&light), Ok(()));
        assert_eq!(light_of(&light), None);
        for bad in ["levels/.light.tkp", "assets/well.light.tkp", "levels/a.tkp"] {
            assert!(check_name(&AssetPath::new(bad).unwrap()).is_err(), "{bad}");
        }
    }

    #[test]
    fn light_goes_through_text_and_back() {
        let bytes = [0, 1, 0x7f, 0xff];
        assert_eq!(light_text(&bytes), "00017fff");
        assert_eq!(*read_light_text("00017fff").unwrap(), bytes);
        for bad in ["0", "0g", "\u{e9}"] {
            assert!(read_light_text(bad).is_err(), "{bad}");
        }
    }
}
