use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tickora_link::{ManyDeletes, without_mark};

use crate::moves::MouseStyle;

const FORMAT: &str = "tickora-editor-settings 0";
const MOST_RECENT: usize = 10;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    format: String,
    #[serde(default)]
    pub mouse: MouseStyle,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
    #[serde(default)]
    pub agent_deletes: ManyDeletes,
    #[serde(default)]
    recent: Vec<PathBuf>,
}

#[derive(Default)]
pub struct SettingsFile {
    path: Option<PathBuf>,
    settings: Settings,
    unread: Option<String>,
    unsaved: Option<String>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            format: FORMAT.to_string(),
            mouse: MouseStyle::default(),
            look: None,
            agent_deletes: ManyDeletes::default(),
            recent: Vec::new(),
        }
    }
}

fn read(path: &Path) -> Result<Settings, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Settings::default()),
        Err(error) => return Err(error.to_string()),
    };
    let settings: Settings =
        serde_json::from_str(without_mark(&text)).map_err(|error| error.to_string())?;
    if settings.format == FORMAT {
        Ok(settings)
    } else {
        Err(format!("its format is {:?}", settings.format))
    }
}

impl SettingsFile {
    pub fn open(path: &Path) -> SettingsFile {
        let (settings, unread) = match read(path) {
            Ok(settings) => (settings, None),
            Err(reason) => {
                let told = format!("{} was not used: {reason}", path.display());
                (Settings::default(), Some(told))
            }
        };
        SettingsFile {
            path: Some(path.to_path_buf()),
            settings,
            unread,
            unsaved: None,
        }
    }

    pub fn get(&self) -> &Settings {
        &self.settings
    }

    pub fn recent(&self) -> &[PathBuf] {
        &self.settings.recent
    }

    pub fn problem(&self) -> Option<&str> {
        self.unsaved.as_deref().or(self.unread.as_deref())
    }

    pub fn change(&mut self, change: impl FnOnce(&mut Settings)) {
        let before = self.settings.clone();
        change(&mut self.settings);
        let Some(path) = self.path.as_ref().filter(|_| before != self.settings) else {
            return;
        };
        let text = serde_json::to_string_pretty(&self.settings).expect("settings are plain data");
        self.unsaved = crate::layout::replace(path, &(text + "\n"))
            .err()
            .map(|error| format!("{} is not saved: {error}", path.display()));
    }

    pub fn remember(&mut self, project: &Path) {
        let project = std::path::absolute(project).unwrap_or_else(|_| project.to_path_buf());
        self.change(|settings| {
            settings.recent.retain(|known| *known != project);
            settings.recent.insert(0, project);
            settings.recent.truncate(MOST_RECENT);
        });
    }

    pub fn forget(&mut self, project: &Path) {
        self.change(|settings| settings.recent.retain(|known| known != project));
    }
}
