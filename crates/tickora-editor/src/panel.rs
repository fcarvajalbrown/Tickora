use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Panel {
    Viewport,
    Outliner,
    Details,
    ContentBrowser,
    Terminal,
    Script,
    Material,
    Item,
    Meter,
}

impl Panel {
    pub const ALL: [Panel; 5] = [
        Panel::Viewport,
        Panel::Outliner,
        Panel::Details,
        Panel::ContentBrowser,
        Panel::Terminal,
    ];

    pub const ON_REQUEST: [Panel; 4] = [Panel::Script, Panel::Material, Panel::Item, Panel::Meter];

    pub fn name(self) -> &'static str {
        match self {
            Panel::Viewport => "Viewport",
            Panel::Outliner => "Outliner",
            Panel::Details => "Details",
            Panel::ContentBrowser => "Content Browser",
            Panel::Terminal => "Terminal",
            Panel::Script => "Script",
            Panel::Material => "Material",
            Panel::Item => "Item",
            Panel::Meter => "Meter",
        }
    }

    pub fn empty_text(self) -> &'static str {
        match self {
            Panel::Viewport => "No level is open",
            Panel::Outliner => "There are no objects to list",
            Panel::Details => "Nothing is selected",
            Panel::ContentBrowser => "No project is open",
            Panel::Terminal => "No terminal is running",
            Panel::Script => "No level is open",
            Panel::Material | Panel::Item | Panel::Meter => "No project is open",
        }
    }

    pub(crate) fn neighbour(self) -> Option<Panel> {
        match self {
            Panel::Viewport | Panel::ContentBrowser | Panel::Terminal => None,
            Panel::Outliner => Some(Panel::Details),
            Panel::Details => Some(Panel::Outliner),
            Panel::Material | Panel::Item | Panel::Meter => Some(Panel::Details),
            Panel::Script => Some(Panel::Terminal),
        }
    }
}
