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
    Graph,
    Minds,
    Debugger,
}

impl Panel {
    pub const ALL: [Panel; 5] = [
        Panel::Viewport,
        Panel::Outliner,
        Panel::Details,
        Panel::ContentBrowser,
        Panel::Terminal,
    ];

    pub const ON_REQUEST: [Panel; 7] = [
        Panel::Script,
        Panel::Material,
        Panel::Item,
        Panel::Meter,
        Panel::Graph,
        Panel::Minds,
        Panel::Debugger,
    ];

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
            Panel::Graph => "Graph",
            Panel::Minds => "Creature Minds",
            Panel::Debugger => "Debugger",
        }
    }

    pub fn empty_text(self) -> &'static str {
        match self {
            Panel::Viewport => "No level is open",
            Panel::Outliner => "There are no objects to list",
            Panel::Details => "Nothing is selected",
            Panel::ContentBrowser => "No project is open",
            Panel::Terminal => "No terminal is running",
            Panel::Script | Panel::Graph => "No level is open",
            Panel::Material | Panel::Item | Panel::Meter | Panel::Minds | Panel::Debugger => {
                "No project is open"
            }
        }
    }

    pub(crate) fn neighbour(self) -> Option<Panel> {
        match self {
            Panel::Viewport | Panel::ContentBrowser | Panel::Terminal | Panel::Graph => None,
            Panel::Outliner => Some(Panel::Details),
            Panel::Details => Some(Panel::Outliner),
            Panel::Material | Panel::Item | Panel::Meter | Panel::Minds => Some(Panel::Details),
            Panel::Script => Some(Panel::Terminal),
            Panel::Debugger => Some(Panel::ContentBrowser),
        }
    }
}
