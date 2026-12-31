use egui::Color32;
use serde::{Deserialize, Serialize};
use tickora_assets::Folder;
use tickora_collision::{Outline, SOLID, outline};
use tickora_level::outlines::{CATCHES, HEARS, SEES_DARK, SEES_LIT, TRIGGER, senses, volumes};
use tickora_project::folder::ASSET_FOLDER;
use tickora_render::Lines;

use crate::acts::Act;
use crate::legend::Row;
use crate::open::OpenProject;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marks {
    pub collision: bool,
    pub triggers: bool,
    pub senses: bool,
    pub minds: bool,
    pub one_mind: bool,
}

impl Marks {
    pub fn switch(&mut self, act: Act) -> Option<&mut bool> {
        match act {
            Act::Collision => Some(&mut self.collision),
            Act::Triggers => Some(&mut self.triggers),
            Act::Senses => Some(&mut self.senses),
            Act::Minds => Some(&mut self.minds),
            Act::OneMind => Some(&mut self.one_mind),
            _ => None,
        }
    }
}

#[derive(Default)]
pub(crate) struct Drawings {
    solids_at: Option<u64>,
    solids: Outline,
}

fn opaque([red, green, blue, _]: [u8; 4]) -> Color32 {
    Color32::from_rgb(red, green, blue)
}

impl Drawings {
    fn read_the_solids(&mut self, project: &OpenProject) {
        if self.solids_at == Some(project.revision()) {
            return;
        }
        *self = Drawings {
            solids_at: Some(project.revision()),
            ..Drawings::default()
        };
        let Some(level) = project.level() else {
            return;
        };
        match Folder::open(project.folder().root().join(ASSET_FOLDER)) {
            Ok(folder) => self.solids = outline(level, project.project().kinds(), &folder),
            Err(error) => self.solids.left_out.push(error.to_string()),
        }
    }

    pub fn lines(&mut self, project: &OpenProject, marks: Marks) -> Vec<Lines> {
        let Some(source) = project.source() else {
            return Vec::new();
        };
        let mut lines = Vec::new();
        if marks.collision {
            self.read_the_solids(project);
            lines.push(self.solids.lines.clone());
        }
        if marks.triggers {
            lines.push(volumes(source));
        }
        if marks.senses {
            lines.extend(senses(source));
        }
        lines
    }

    pub fn legend(&self, marks: Marks) -> Vec<Row> {
        let mut rows = Vec::new();
        if marks.collision {
            rows.push(Row::sign(opaque(SOLID), "Solid"));
            let left_out = &self.solids.left_out;
            if let Some(first) = left_out.first() {
                let more = match left_out.len() {
                    1 => String::new(),
                    count => format!(" and {} more", count - 1),
                };
                rows.push(Row::words(format!("Not shown: {first}{more}")));
            }
        }
        if marks.triggers {
            rows.push(Row::sign(opaque(TRIGGER), "Areas and triggers"));
        }
        if marks.senses {
            rows.extend([
                Row::sign(opaque(SEES_LIT), "Sees a player in the light"),
                Row::sign(opaque(SEES_DARK), "Sees a player in the dark"),
                Row::sign(opaque(HEARS), "Hears the loudest noise"),
                Row::sign(opaque(CATCHES), "Catches"),
                Row::words("At its start, as if there were no walls; faint while it sleeps"),
            ]);
        }
        if marks.minds {
            rows.push(Row::words(
                "What creatures sense and plan is drawn while the game plays here",
            ));
        }
        rows
    }
}
