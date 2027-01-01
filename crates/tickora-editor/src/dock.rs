use std::path::PathBuf;

use egui::{Context, Id, Margin, Pos2, Rect, Ui, Vec2, WidgetText};
use egui_dock::{
    DockState, LeafNode, Node, NodeIndex, Surface, SurfaceIndex, TabIndex, TabStyle, TabViewer,
    Tree,
};

use crate::browser::Browser;
use crate::carried::Carried;
use crate::debugger::DebuggerPanel;
use crate::details::Details;
use crate::graph::GraphPanel;
use crate::greeting;
use crate::layout::{Area, Floating, Layout, Split, WindowPlace};
use crate::material::MaterialPanel;
use crate::minds::MindsPanel;
use crate::open::OpenProject;
use crate::orders::Order;
use crate::outliner::Outliner;
use crate::panel::Panel;
use crate::picking::Picking;
use crate::play::Play;
use crate::selection::Selection;
use crate::stops::Stops;
use crate::terminal::Terminals;
use crate::tools::Tools;
use crate::view::{Desk, View};

const UNPLACED: Rect = Rect {
    min: Pos2::new(200.0, 200.0),
    max: Pos2::new(700.0, 600.0),
};

pub struct Panels<'a> {
    pub view: &'a mut View,
    pub outliner: &'a mut Outliner,
    pub details: &'a mut Details,
    pub material: &'a mut MaterialPanel,
    pub carried: &'a mut Carried,
    pub graph: &'a mut GraphPanel,
    pub minds: &'a mut MindsPanel,
    pub debugger: &'a mut DebuggerPanel,
    pub stops: &'a Stops,
    pub browser: &'a mut Browser,
    pub selection: &'a mut Selection,
    pub tools: &'a Tools,
    pub terminals: &'a mut Terminals,
    pub project: Option<&'a OpenProject>,
    pub recent: &'a [PathBuf],
    pub order: Option<Order>,
    pub play: Option<&'a mut Play>,
}

impl TabViewer for Panels<'_> {
    type Tab = Panel;

    fn id(&mut self, panel: &mut Panel) -> Id {
        Id::unique(panel.name())
    }

    fn title(&mut self, panel: &mut Panel) -> WidgetText {
        panel.name().into()
    }

    fn ui(&mut self, ui: &mut Ui, panel: &mut Panel) {
        match (panel, self.project) {
            (Panel::Viewport, Some(_)) if self.play.is_some() => {
                if let Some(play) = &mut self.play {
                    play.show(ui);
                }
            }
            (Panel::Viewport, Some(project)) => self.view.show(
                ui,
                &mut Desk {
                    project,
                    selection: self.selection,
                    tools: self.tools,
                    invites: self.details.picking.as_ref().map(Picking::says),
                },
            ),
            (Panel::Outliner, Some(project)) => self.outliner.show(ui, project, self.selection),
            (Panel::Details, Some(project)) => {
                let shown = self.details.show(ui, project, self.selection);
                if !shown {
                    words(ui, Panel::Details.empty_text());
                }
            }
            (Panel::ContentBrowser, Some(project)) => self.browser.show(ui, project),
            (Panel::Material, Some(project)) => self.material.show(ui, project, self.selection),
            (Panel::Item, Some(project)) => self.carried.items.show(ui, project),
            (Panel::Meter, Some(project)) => self.carried.meters.show(ui, project),
            (Panel::Graph, Some(project)) => {
                let stands = self.play.as_ref().and_then(|play| play.stands_at());
                let selection = &*self.selection;
                self.graph
                    .show(ui, project, selection, self.stops, stands.as_ref());
            }
            (Panel::Minds, Some(_)) => {
                let watcher = self.play.as_ref().and_then(|play| play.watcher());
                self.minds.show(ui, watcher);
            }
            (Panel::Debugger, Some(project)) => {
                let play = self.play.as_deref_mut();
                self.debugger
                    .show(ui, project, self.selection, self.stops, play);
            }
            (Panel::Terminal, project) => {
                let folder = project.map(|project| project.folder().root());
                self.terminals.show(ui, folder);
            }
            (Panel::Script, Some(project)) => {
                let stands = self.play.as_ref().and_then(|play| play.stands_at());
                let script = &mut self.details.script;
                script.show(ui, project, self.stops, stands.as_ref());
            }
            (Panel::Viewport, None) => self.order = greeting::show(ui, self.recent),
            (panel, _) => words(ui, panel.empty_text()),
        }
    }

    fn tab_style_override(&self, panel: &Panel, style: &TabStyle) -> Option<TabStyle> {
        let bare = [
            Panel::Viewport,
            Panel::Terminal,
            Panel::Script,
            Panel::Graph,
        ];
        bare.contains(panel).then(|| {
            let mut style = style.clone();
            style.tab_body.inner_margin = Margin::ZERO;
            style
        })
    }

    fn scroll_bars(&self, _panel: &Panel) -> [bool; 2] {
        [false, false]
    }
}

fn words(ui: &mut Ui, text: &str) {
    ui.centered_and_justified(|ui| ui.weak(text));
}

pub fn from_layout(layout: &Layout) -> DockState<Panel> {
    let mut dock = DockState::new(Vec::new());
    if let Some(area) = &layout.docked {
        *dock.main_surface_mut() = tree(area);
    }
    for window in &layout.floating {
        let surface = dock.add_window(Vec::new());
        dock[surface] = tree(&window.area);
        if let Some(state) = dock.get_window_state_mut(surface) {
            state.set_position(Pos2::from(window.at));
            state.set_size(Vec2::from(window.size));
        }
    }
    dock
}

fn floating_place(context: &Context, surface: SurfaceIndex) -> Option<Rect> {
    let id = Id::unique(format!("window {surface:?}"));
    context.memory(|memory| memory.area_rect(id))
}

pub fn to_layout(context: &Context, dock: &DockState<Panel>, window: WindowPlace) -> Layout {
    let mut docked = None;
    let mut floating = Vec::new();
    for (index, surface) in dock.iter_surfaces_indexed() {
        match surface {
            Surface::Empty => {}
            Surface::Main(tree) => docked = area(tree, NodeIndex::root()),
            Surface::Window(tree, _) => {
                if let Some(area) = area(tree, NodeIndex::root()) {
                    let place = floating_place(context, index).unwrap_or(UNPLACED);
                    floating.push(Floating {
                        at: place.min.round().into(),
                        size: place.size().round().into(),
                        area,
                    });
                }
            }
        }
    }
    Layout::new(window, docked, floating)
}

fn tree(area: &Area) -> Tree<Panel> {
    let mut tree = Tree::new(area.first_panel().into_iter().collect());
    fill(&mut tree, NodeIndex::root(), area);
    tree
}

fn fill(tree: &mut Tree<Panel>, node: NodeIndex, area: &Area) {
    match area {
        Area::Tabs { panels, shown } => {
            let mut leaf = LeafNode::new(panels.clone());
            let active = panels.iter().position(|panel| Some(*panel) == *shown);
            leaf.active = TabIndex(active.unwrap_or(0));
            tree[node] = Node::Leaf(leaf);
        }
        Area::Split {
            split,
            share,
            first,
            second,
        } => {
            let Some(panel) = second.first_panel() else {
                return fill(tree, node, first);
            };
            let direction = match split {
                Split::SideBySide => egui_dock::Split::Right,
                Split::Stacked => egui_dock::Split::Below,
            };
            let [one, other] = tree.split(node, direction, *share, Node::leaf(panel));
            fill(tree, one, first);
            fill(tree, other, second);
        }
    }
}

fn area(tree: &Tree<Panel>, node: NodeIndex) -> Option<Area> {
    if node.0 >= tree.len() {
        return None;
    }
    let (split, inner) = match &tree[node] {
        Node::Empty => return None,
        Node::Leaf(leaf) => {
            let first = leaf.tabs.first()?;
            return Some(Area::Tabs {
                panels: leaf.tabs.clone(),
                shown: Some(*leaf.tabs.get(leaf.active.0).unwrap_or(first)),
            });
        }
        Node::Horizontal(inner) => (Split::SideBySide, inner),
        Node::Vertical(inner) => (Split::Stacked, inner),
    };
    match (area(tree, node.left()), area(tree, node.right())) {
        (Some(first), Some(second)) => Some(Area::split(split, inner.fraction, first, second)),
        (one, other) => one.or(other),
    }
}
