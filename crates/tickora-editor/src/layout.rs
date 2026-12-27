use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::panel::Panel;

const FORMAT: &str = "tickora-layout 0";
const SMALLEST_SHARE: f32 = 0.05;
const SMALLEST_FLOATING: f32 = 100.0;
const LARGEST_SIDE: f32 = 16384.0;
const SMALLEST_WINDOW_SIDE: f32 = 200.0;
const RIGHT_COLUMN_FROM: f32 = 0.8;
const TERMINAL_FROM: f32 = 0.57;
const LOWER_ROW_FROM: f32 = 0.77;
const GRAPH_FROM: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Split {
    SideBySide,
    Stacked,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Area {
    Split {
        split: Split,
        share: f32,
        first: Box<Area>,
        second: Box<Area>,
    },
    Tabs {
        #[serde(deserialize_with = "known_panels")]
        panels: Vec<Panel>,
        #[serde(default, deserialize_with = "known_panel")]
        shown: Option<Panel>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Floating {
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub area: Area,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowPlace {
    pub size: [f32; 2],
    pub maximized: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    format: String,
    #[serde(default)]
    pub window: WindowPlace,
    pub docked: Option<Area>,
    #[serde(default)]
    pub floating: Vec<Floating>,
}

#[derive(Clone, Debug)]
pub struct LayoutFile {
    path: Option<PathBuf>,
    kept: Layout,
    problem: Option<String>,
}

fn known_panels<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Panel>, D::Error> {
    let names = Vec::<Value>::deserialize(from)?;
    Ok(names
        .into_iter()
        .filter_map(|name| serde_json::from_value(name).ok())
        .collect())
}

fn known_panel<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Panel>, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(from)?).ok())
}

impl Default for WindowPlace {
    fn default() -> Self {
        WindowPlace {
            size: [1600.0, 900.0],
            maximized: true,
        }
    }
}

impl Area {
    pub fn tabs(panels: &[Panel]) -> Area {
        Area::Tabs {
            panels: panels.to_vec(),
            shown: panels.first().copied(),
        }
    }

    pub fn split(split: Split, share: f32, first: Area, second: Area) -> Area {
        Area::Split {
            split,
            share,
            first: Box::new(first),
            second: Box::new(second),
        }
    }

    pub fn first_panel(&self) -> Option<Panel> {
        match self {
            Area::Split { first, second, .. } => {
                first.first_panel().or_else(|| second.first_panel())
            }
            Area::Tabs { panels, .. } => panels.first().copied(),
        }
    }

    fn holds(&self, panel: Panel) -> bool {
        match self {
            Area::Split { first, second, .. } => first.holds(panel) || second.holds(panel),
            Area::Tabs { panels, .. } => panels.contains(&panel),
        }
    }

    fn cleaned(self, met: &mut BTreeSet<Panel>) -> Option<Area> {
        match self {
            Area::Split {
                split,
                share,
                first,
                second,
            } => match (first.cleaned(met), second.cleaned(met)) {
                (Some(first), Some(second)) => {
                    let share = share.clamp(SMALLEST_SHARE, 1.0 - SMALLEST_SHARE);
                    Some(Area::split(split, share, first, second))
                }
                (one, other) => one.or(other),
            },
            Area::Tabs { mut panels, shown } => {
                panels.retain(|panel| met.insert(*panel));
                let shown = shown
                    .filter(|panel| panels.contains(panel))
                    .or(panels.first().copied());
                shown.map(|_| Area::Tabs { panels, shown })
            }
        }
    }

    fn add_beside(&mut self, neighbour: Panel, panel: Panel) -> bool {
        match self {
            Area::Split { first, second, .. } => {
                first.add_beside(neighbour, panel) || second.add_beside(neighbour, panel)
            }
            Area::Tabs { panels, shown } => {
                let here = panels.contains(&neighbour);
                if here {
                    panels.push(panel);
                    *shown = Some(panel);
                }
                here
            }
        }
    }
}

impl Area {
    fn contains(&self, panel: Panel) -> bool {
        match self {
            Area::Split { first, second, .. } => first.contains(panel) || second.contains(panel),
            Area::Tabs { panels, .. } => panels.contains(&panel),
        }
    }

    fn add_after_the_view(&mut self, split: Split, share: f32, panel: Panel) -> bool {
        if !self.contains(Panel::Viewport) {
            return false;
        }
        if let Area::Split {
            split: here,
            first,
            second,
            ..
        } = self
            && (split == Split::Stacked || *here == Split::SideBySide)
        {
            return first.add_after_the_view(split, share, panel)
                || second.add_after_the_view(split, share, panel);
        }
        let before = std::mem::replace(self, Area::tabs(&[]));
        *self = Area::split(split, share, before, Area::tabs(&[panel]));
        true
    }
}

impl Default for Layout {
    fn default() -> Self {
        let view = Area::split(
            Split::Stacked,
            LOWER_ROW_FROM,
            Area::tabs(&[Panel::Viewport]),
            Area::tabs(&[Panel::ContentBrowser]),
        );
        let left = Area::split(
            Split::SideBySide,
            TERMINAL_FROM,
            view,
            Area::tabs(&[Panel::Terminal]),
        );
        let right = Area::split(
            Split::Stacked,
            0.45,
            Area::tabs(&[Panel::Outliner]),
            Area::tabs(&[Panel::Details]),
        );
        Layout::new(
            WindowPlace::default(),
            Some(Area::split(
                Split::SideBySide,
                RIGHT_COLUMN_FROM,
                left,
                right,
            )),
            Vec::new(),
        )
    }
}

impl Layout {
    pub fn new(window: WindowPlace, docked: Option<Area>, floating: Vec<Floating>) -> Layout {
        Layout {
            format: FORMAT.to_string(),
            window,
            docked,
            floating,
        }
    }

    pub fn read(text: &str) -> Result<Layout, String> {
        let json: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
        match json.get("format").and_then(Value::as_str) {
            Some(FORMAT) => {}
            Some(other) => return Err(format!("it is {other:?}, not {FORMAT:?}")),
            None => return Err("it does not say its format".to_string()),
        }
        let layout: Layout = serde_json::from_value(json).map_err(|error| error.to_string())?;
        layout.cleaned()
    }

    pub fn write(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("a layout is plain data");
        text.push('\n');
        text
    }

    fn holds(&self, panel: Panel) -> bool {
        let windows = self.floating.iter().map(|window| &window.area);
        self.docked.iter().chain(windows).any(|it| it.holds(panel))
    }

    pub fn with(mut self, panel: Panel) -> Layout {
        let after_the_view = match panel {
            Panel::Terminal => Some((Split::SideBySide, TERMINAL_FROM)),
            Panel::Script if !self.holds(Panel::Terminal) => {
                Some((Split::SideBySide, TERMINAL_FROM))
            }
            Panel::ContentBrowser => Some((Split::Stacked, LOWER_ROW_FROM)),
            Panel::Graph => Some((Split::Stacked, GRAPH_FROM)),
            _ => None,
        };
        if let (Some((split, share)), Some(docked)) = (after_the_view, &mut self.docked)
            && docked.add_after_the_view(split, share, panel)
        {
            return self;
        }
        let added = panel.neighbour().is_some_and(|neighbour| {
            self.docked
                .iter_mut()
                .chain(self.floating.iter_mut().map(|window| &mut window.area))
                .any(|area| area.add_beside(neighbour, panel))
        });
        if !added {
            let new = Area::tabs(&[panel]);
            self.docked = Some(match (self.docked.take(), panel) {
                (None, _) => new,
                (Some(rest), Panel::Viewport) => Area::split(Split::Stacked, 0.6, new, rest),
                (Some(rest), Panel::Outliner | Panel::Details | Panel::Material) => {
                    Area::split(Split::SideBySide, RIGHT_COLUMN_FROM, rest, new)
                }
                (Some(rest), Panel::Terminal | Panel::Script) => {
                    Area::split(Split::SideBySide, TERMINAL_FROM, rest, new)
                }
                (Some(rest), Panel::ContentBrowser | Panel::Graph) => {
                    Area::split(Split::Stacked, LOWER_ROW_FROM, rest, new)
                }
            });
        }
        self
    }

    fn cleaned(self) -> Result<Layout, String> {
        let numbers = self
            .floating
            .iter()
            .flat_map(|window| window.at.into_iter().chain(window.size))
            .chain(self.window.size);
        if !numbers.into_iter().all(f32::is_finite) {
            return Err("a place or size in it is too large".to_string());
        }
        let mut met = BTreeSet::new();
        let docked = self.docked.and_then(|area| area.cleaned(&mut met));
        let floating = self
            .floating
            .into_iter()
            .filter_map(|window| {
                Some(Floating {
                    at: window.at,
                    size: window
                        .size
                        .map(|side| side.clamp(SMALLEST_FLOATING, LARGEST_SIDE)),
                    area: window.area.cleaned(&mut met)?,
                })
            })
            .collect();
        let window = WindowPlace {
            size: self
                .window
                .size
                .map(|side| side.clamp(SMALLEST_WINDOW_SIDE, LARGEST_SIDE)),
            ..self.window
        };
        Ok(Layout::new(window, docked, floating))
    }
}

impl LayoutFile {
    pub fn none() -> LayoutFile {
        LayoutFile::of(Layout::default())
    }

    pub fn of(layout: Layout) -> LayoutFile {
        LayoutFile {
            path: None,
            kept: layout,
            problem: None,
        }
    }

    pub fn open(path: &Path) -> LayoutFile {
        let read = match fs::read_to_string(path) {
            Ok(text) => Layout::read(&text),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Layout::default()),
            Err(error) => Err(error.to_string()),
        };
        let (kept, problem) = match read {
            Ok(layout) => (layout, None),
            Err(reason) => (
                Layout::default(),
                Some(format!(
                    "The saved layout in {} was not used: {reason}",
                    path.display()
                )),
            ),
        };
        LayoutFile {
            path: Some(path.to_path_buf()),
            kept,
            problem,
        }
    }

    pub fn read_only(self) -> LayoutFile {
        LayoutFile { path: None, ..self }
    }

    pub fn window(&self) -> WindowPlace {
        self.kept.window
    }

    pub fn kept(&self) -> &Layout {
        &self.kept
    }

    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    pub fn keep(&mut self, layout: &Layout) {
        if *layout == self.kept {
            return;
        }
        self.kept = layout.clone();
        if let Some(path) = &self.path {
            self.problem = replace(path, &layout.write())
                .err()
                .map(|error| format!("The layout is not saved in {}: {error}", path.display()));
        }
    }
}

pub(crate) fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = path.with_extension(format!("{}.saving", std::process::id()));
    fs::write(&new, text)?;
    fs::rename(&new, path).inspect_err(|_| {
        let _ = fs::remove_file(&new);
    })
}
