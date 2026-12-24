use egui::{Context, Id, Pos2, Rect, Ui, Vec2, WidgetText};
use egui_dock::{
    DockState, LeafNode, Node, NodeIndex, Surface, SurfaceIndex, TabIndex, TabViewer, Tree,
};

use crate::layout::{Area, Floating, Layout, Split, WindowPlace};
use crate::panel::Panel;

const UNPLACED: Rect = Rect {
    min: Pos2::new(200.0, 200.0),
    max: Pos2::new(700.0, 600.0),
};

pub struct Panels;

impl TabViewer for Panels {
    type Tab = Panel;

    fn id(&mut self, panel: &mut Panel) -> Id {
        Id::unique(panel.name())
    }

    fn title(&mut self, panel: &mut Panel) -> WidgetText {
        panel.name().into()
    }

    fn ui(&mut self, ui: &mut Ui, panel: &mut Panel) {
        ui.centered_and_justified(|ui| ui.weak(panel.empty_text()));
    }

    fn scroll_bars(&self, _panel: &Panel) -> [bool; 2] {
        [false, false]
    }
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
