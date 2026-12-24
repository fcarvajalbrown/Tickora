use serde::{Deserialize, Serialize};

pub(crate) const NOT_BUILT: &str = "Not built yet";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Panel {
    Viewport,
    Outliner,
    Details,
    ContentBrowser,
    Terminal,
}

impl Panel {
    pub const ALL: [Panel; 5] = [
        Panel::Viewport,
        Panel::Outliner,
        Panel::Details,
        Panel::ContentBrowser,
        Panel::Terminal,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Panel::Viewport => "Viewport",
            Panel::Outliner => "Outliner",
            Panel::Details => "Details",
            Panel::ContentBrowser => "Content Browser",
            Panel::Terminal => "Terminal",
        }
    }

    pub fn empty_text(self) -> &'static str {
        match self {
            Panel::Viewport => "No level is open",
            Panel::Outliner => "There are no objects to list",
            Panel::Details => "Nothing is selected",
            Panel::ContentBrowser => "No project is open",
            Panel::Terminal => "No terminal is running",
        }
    }

    pub(crate) fn neighbour(self) -> Option<Panel> {
        match self {
            Panel::Viewport => None,
            Panel::Outliner => Some(Panel::Details),
            Panel::Details => Some(Panel::Outliner),
            Panel::ContentBrowser => Some(Panel::Terminal),
            Panel::Terminal => Some(Panel::ContentBrowser),
        }
    }
}
