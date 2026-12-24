use std::path::{Path, PathBuf};

use egui::{Context, Key, Label, TextEdit};
use tickora_core::path::AssetPath;
use tickora_new::{Engine, Order as NewGame};
use tickora_project::folder::{PROJECT_FILE, ProjectFile};

use crate::app::EditorApp;
use crate::orders::FolderFor;
use crate::windows::modal;
use crate::{icons, look};

const EMPTY_ROOM: &str = "levels/empty_room.level.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Start {
    Horror,
    EmptyRoom,
}

pub(crate) struct Making {
    name: String,
    folder: PathBuf,
    start: Start,
    refused: Option<String>,
    fresh: bool,
}

impl Start {
    const ALL: [Start; 2] = [Start::Horror, Start::EmptyRoom];

    fn name(self) -> &'static str {
        match self {
            Start::Horror => "A small horror game",
            Start::EmptyRoom => "An empty room",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Start::Horror => "A cellar to escape from, with a creature that hears you",
            Start::EmptyRoom => "The same game code, opened in a room with nothing in it",
        }
    }
}

fn first_folder(recent: &[PathBuf]) -> PathBuf {
    let beside = recent.first().and_then(|project| project.parent());
    let home = || {
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
        home.map(PathBuf::from).unwrap_or_default()
    };
    beside.map_or_else(home, Path::to_path_buf)
}

fn plain(name: &str) -> String {
    let words = name.split(|letter: char| !letter.is_ascii_alphanumeric());
    let words = words.filter(|word| !word.is_empty());
    words.map(str::to_lowercase).collect::<Vec<_>>().join("-")
}

fn begin_in_the_empty_room(root: &Path) -> Result<(), String> {
    let file = root.join(PROJECT_FILE);
    let failed = |error: std::io::Error| format!("{} failed: {error}", file.display());
    let bytes = std::fs::read(&file).map_err(failed)?;
    let mut about = ProjectFile::read(&bytes).map_err(|error| error.to_string())?;
    about.first_level = Some(AssetPath::new(EMPTY_ROOM)?);
    std::fs::write(&file, about.write()).map_err(failed)
}

impl Making {
    fn new(recent: &[PathBuf]) -> Making {
        Making {
            name: "My Game".to_string(),
            folder: first_folder(recent),
            start: Start::Horror,
            refused: None,
            fresh: true,
        }
    }

    fn root(&self) -> PathBuf {
        self.folder.join(plain(&self.name))
    }

    fn check(&self) -> Result<PathBuf, String> {
        tickora_new::check_name(&plain(&self.name))?;
        if !self.folder.is_dir() {
            return Err(format!("There is no folder {}", self.folder.display()));
        }
        let root = self.root();
        if root.exists() {
            return Err(format!("{} is there already", root.display()));
        }
        Ok(root)
    }

    fn make(&self) -> Result<PathBuf, String> {
        let game = NewGame {
            name: plain(&self.name),
            path: Some(self.check()?),
            engine: Engine::Here,
        };
        let root = tickora_new::create(&tickora_new::engine_folder(), &game)?;
        if self.start == Start::EmptyRoom {
            begin_in_the_empty_room(&root)?;
        }
        Ok(root)
    }
}

impl EditorApp {
    pub(crate) fn begin_a_project(&mut self) {
        self.making = Some(Making::new(self.settings.recent()));
    }

    pub(crate) fn put_project_in(&mut self, folder: PathBuf) {
        if let Some(making) = &mut self.making {
            making.folder = folder;
            making.refused = None;
        }
    }

    pub(crate) fn ask_for_a_project(&mut self, context: &Context) {
        let Some(mut making) = self.making.take() else {
            return;
        };
        let (mut confirmed, mut cancelled) = (false, false);
        let shown = modal(context, "making").show(context, |ui| {
            let look = look::of(ui.ctx());
            ui.set_width(look.sizes.question * 1.4);
            ui.strong("New Project");
            ui.add_space(6.0);
            ui.label("Name");
            let field = TextEdit::singleline(&mut making.name).desired_width(f32::INFINITY);
            let field = ui.add(field);
            icons::name(ui, &field, "Name of the project");
            if std::mem::take(&mut making.fresh) {
                field.request_focus();
            }
            if field.changed() {
                making.refused = None;
            }
            confirmed = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let about = "Choose where the folder of the project goes";
                if ui.button("Folder...").on_hover_text(about).clicked() {
                    self.folder_for = Some(FolderFor::NewProject);
                }
                ui.add(Label::new(making.folder.display().to_string()).truncate());
            });
            ui.add_space(6.0);
            ui.label("Start with");
            for start in Start::ALL {
                ui.radio_value(&mut making.start, start, start.name());
                ui.indent(start.name(), |ui| ui.weak(start.about()));
            }
            ui.add_space(6.0);
            let checked = making.check();
            match (&making.refused, &checked) {
                (Some(reason), _) | (None, Err(reason)) => {
                    ui.colored_label(look.colors.warning, reason);
                }
                (None, Ok(root)) => {
                    ui.weak(format!("Makes {}", root.display()));
                }
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let create = ui.add_enabled(checked.is_ok(), egui::Button::new("Create"));
                confirmed |= create.on_hover_text("Create (Enter)").clicked();
                let cancel = ui.button("Cancel").on_hover_text("Cancel (Esc)");
                cancelled = cancel.clicked();
            });
        });
        if confirmed {
            match making.make() {
                Ok(root) => {
                    self.wish_project(root);
                    return;
                }
                Err(reason) => making.refused = Some(reason),
            }
        } else if cancelled || shown.should_close() {
            return;
        }
        self.making = Some(making);
    }
}
