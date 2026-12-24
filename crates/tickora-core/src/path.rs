use std::fmt;

const DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];
const NUMBERED_DEVICES: [&str; 2] = ["com", "lpt"];
const FORBIDDEN: &str = "\\:*?\"<>|";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssetPath(String);

impl AssetPath {
    pub fn new(text: &str) -> Result<AssetPath, String> {
        if text.is_empty() {
            return Err("the path is empty".to_string());
        }
        if text.starts_with('/') || text.split(['/', '\\']).any(|part| part == "..") {
            return Err(format!("{text:?} leaves the asset folder"));
        }
        if let Some(found) = text
            .chars()
            .find(|c| c.is_control() || FORBIDDEN.contains(*c))
        {
            return Err(format!(
                "{text:?} holds {found:?}; paths are relative and use /"
            ));
        }
        for part in text.split('/') {
            if part.is_empty() || part.ends_with(['.', ' ']) || is_device(part) {
                return Err(format!("{text:?} has the unusable part {part:?}"));
            }
        }
        Ok(AssetPath(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn folder(&self) -> &str {
        self.0.rsplit_once('/').map_or("", |(folder, _)| folder)
    }

    pub fn file_name(&self) -> &str {
        self.0.rsplit_once('/').map_or(&self.0, |(_, name)| name)
    }

    pub fn stem(&self) -> &str {
        let name = self.file_name();
        name.rsplit_once('.').map_or(name, |(stem, _)| stem)
    }

    pub fn beside(&self, text: &str) -> Result<AssetPath, String> {
        AssetPath::new(text)?;
        match self.folder() {
            "" => AssetPath::new(text),
            folder => AssetPath::new(&format!("{folder}/{text}")),
        }
    }
}

impl fmt::Display for AssetPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn is_device(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or(part).to_ascii_lowercase();
    let numbered = stem
        .strip_suffix(|last: char| last.is_ascii_digit())
        .is_some_and(|word| NUMBERED_DEVICES.contains(&word));
    numbered || DEVICES.contains(&stem.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_relative_paths_are_kept_as_written() {
        let path = AssetPath::new("audio/step walk_1.wav").unwrap();
        assert_eq!(path.as_str(), "audio/step walk_1.wav");
        assert_eq!(path.folder(), "audio");
        assert_eq!(path.stem(), "step walk_1");
        assert_eq!(path.beside("b.wav").unwrap().as_str(), "audio/b.wav");
        assert_eq!(AssetPath::new("manifest.json").unwrap().folder(), "");
        assert!(AssetPath::new("command.png").is_ok());
    }

    #[test]
    fn paths_that_leave_the_folder_or_mean_different_files_per_system_are_refused() {
        for bad in [
            "",
            "/etc/passwd",
            "../a.glb",
            "meshes/../../a.glb",
            "meshes/..",
            "..\\a.glb",
            "meshes\\a.glb",
            "C:/a.glb",
            "C:a.glb",
            "//server/share/a.glb",
            "./a.glb",
            "meshes//a.glb",
            "meshes/",
            "a.glb.",
            "a.glb ",
            "NUL",
            "meshes/nul.glb",
            "com1.glb",
            "a.glb:stream",
            "a\0.glb",
        ] {
            assert!(AssetPath::new(bad).is_err(), "{bad:?}");
        }
        assert!(
            AssetPath::new("audio/manifest.json")
                .unwrap()
                .beside("../manifest.json")
                .is_err()
        );
    }
}
