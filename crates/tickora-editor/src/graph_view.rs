use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use egui::epaint::Shadow;
use egui::{
    Align2, Color32, FontId, Frame, Id, LayerId, Painter, Pos2, Rect, Response, Sense, Stroke,
    Style, Ui, UiBuilder, Vec2, emath::TSTransform, pos2, vec2,
};
use egui_snarl::ui::{
    BackgroundPattern, Grid, NodeLayout, PinPlacement, PinWireInfo, SelectionStyle, SnarlPin,
    SnarlStyle, SnarlViewer, WireStyle,
};
use egui_snarl::{InPin, InPinId, NodeId, OutPin, OutPinId, Snarl};
use tickora_project::graph::{Function, Step};

use crate::graph_edits;
use crate::graph_fields::{Changed, Pen};
use crate::look::Look;

pub(crate) const WIDE: f32 = 180.0;
pub(crate) const LINE: f32 = 24.0;
const WIDE_START: f32 = 110.0;
const TITLE_HIGH: f32 = 18.0;
const EDGE: f32 = 2.0;
const INSIDE: f32 = 4.0;
const AROUND: f32 = EDGE + INSIDE;
const BETWEEN: f32 = 4.0;
const ROWS_FROM: f32 = AROUND + TITLE_HIGH + INSIDE + BETWEEN;
const EXIT_WORD: f32 = 24.0;
const EXIT_HIGH: f32 = 12.0;
const PIN: f32 = 5.0;
const PIN_REACH: f32 = 18.0;
const TITLE_SIZE: f32 = 13.0;
const SMALL_SIZE: f32 = 11.0;
const SMALLEST_LETTERS: f32 = 4.0;
const WIRE_WIDE: f32 = 1.8;
const WIRE_REACH: f32 = 40.0;
const GLOW: u8 = 5;
const PALE: f32 = 0.45;
const FAR_APART: f32 = 100.0;
const LETTERS_OF_TROUBLE: f32 = 320.0;
const MARK: f32 = 6.0;
const STANDS_HERE: &str = "The game stands here";

pub const HEAD: f32 = AROUND + TITLE_HIGH + INSIDE;
pub const ENTRY: f32 = ROWS_FROM + LINE / 2.0;
pub const FIELDS_FROM: f32 = 0.5;

pub(crate) struct Shown {
    pub id: String,
    pub title: String,
    pub step: Option<Step>,
    pub told: String,
    pub is_reached: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    Entry(InPinId),
    Exit(OutPinId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Deed {
    Copy,
    Cut,
    Double,
    Delete,
    ShowTheObject,
    OpenTheFunction,
    MakeAFunction,
    Mark,
}

pub(crate) struct Stopping<'a> {
    pub marked: BTreeSet<String>,
    pub stands_at: Option<&'a str>,
}

type Spots = Rc<RefCell<Vec<(End, Rect)>>>;

struct Dot {
    end: End,
    spots: Spots,
    line: Color32,
    fill: Color32,
}

#[derive(Default)]
pub(crate) struct Drawing {
    pub snarl: Snarl<Shown>,
    pub nodes: BTreeMap<String, NodeId>,
}

pub(crate) struct Viewer<'a> {
    pub lens: TSTransform,
    pub ground: Rect,
    pub look: &'a Look,
    pub chosen: &'a BTreeSet<String>,
    pub lit: &'a BTreeSet<String>,
    pub left: &'a BTreeMap<String, String>,
    pub stopping: &'a Stopping<'a>,
    pub pen: Pen<'a>,
    pub is_stopped: bool,
    pub is_connected: bool,
    pub spots: Spots,
    pub rects: Vec<(NodeId, Rect)>,
    pub scope: Option<Id>,
    pub changed: Option<(String, Changed)>,
    pub deed: Option<(String, Deed)>,
}

impl SnarlPin for Dot {
    fn pin_rect(&self, x: f32, y0: f32, y1: f32, _size: f32) -> Rect {
        Rect::from_center_size(pos2(x, f32::midpoint(y0, y1)), Vec2::splat(PIN_REACH))
    }

    fn draw(self, _: &SnarlStyle, _: &Style, rect: Rect, painter: &Painter) -> PinWireInfo {
        self.spots.borrow_mut().push((self.end, rect));
        let size = PIN * rect.width() / PIN_REACH;
        let line = Stroke::new(1.5, self.line);
        painter.circle(rect.center(), size, self.fill, line);
        PinWireInfo {
            color: self.line,
            style: WireStyle::Bezier3,
        }
    }
}

fn wide(step: Option<&Step>) -> f32 {
    if step.is_some() { WIDE } else { WIDE_START }
}

fn rows(step: Option<&Step>) -> usize {
    step.map_or(1, |step| graph_edits::slots(step).len().max(1))
}

fn room_of_exits(step: Option<&Step>) -> f32 {
    if step.is_some_and(Step::has_two_exits) {
        EXIT_WORD + BETWEEN
    } else {
        0.0
    }
}

pub(crate) fn size_of(step: Option<&Step>) -> Vec2 {
    let rows = LINE * rows(step) as f32;
    let exits = graph_edits::exits(step).len() as f32;
    let exits = LINE * exits + BETWEEN * (exits - 1.0);
    vec2(wide(step), ROWS_FROM + rows.max(exits) + AROUND)
}

pub(crate) fn style(look: &Look) -> SnarlStyle {
    let colors = &look.colors;
    let head = Frame::NONE.inner_margin(INSIDE).corner_radius(look.round());
    let mut style = SnarlStyle::new();
    style.node_layout = Some(NodeLayout::coil().with_min_pin_row_height(LINE));
    style.node_frame = Some(
        head.stroke(Stroke::new(EDGE, colors.line))
            .fill(colors.raised),
    );
    style.header_frame = Some(head.fill(colors.bar));
    style.header_drag_space = Some(Vec2::ZERO);
    style.collapsible = Some(false);
    style.pin_size = Some(INSIDE * 2.0);
    style.pin_placement = Some(PinPlacement::Edge);
    style.wire_width = Some(WIRE_WIDE);
    style.wire_frame_size = Some(WIRE_REACH);
    style.bg_frame = Some(Frame::NONE.fill(colors.field));
    let far = Vec2::splat(FAR_APART);
    style.bg_pattern = Some(BackgroundPattern::Grid(Grid::new(far, 0.0)));
    style.bg_pattern_stroke = Some(Stroke::new(1.0, colors.line.gamma_multiply(0.4)));
    style.min_scale = Some(crate::graph::SMALLEST);
    style.max_scale = Some(crate::graph::LARGEST);
    style.centering = Some(false);
    style.select_stoke = Some(Stroke::NONE);
    style.select_fill = Some(Color32::TRANSPARENT);
    style.select_style = Some(SelectionStyle::default());
    style
}

impl Drawing {
    pub fn take(&mut self, boxes: Vec<Shown>, function: &Function) {
        let mut gone = std::mem::take(&mut self.nodes);
        for shown in boxes {
            let id = shown.id.clone();
            let node = match gone.remove(&id) {
                Some(node) => {
                    self.snarl[node] = shown;
                    node
                }
                None => self.snarl.insert_node(Pos2::ZERO, shown),
            };
            self.nodes.insert(id, node);
        }
        for node in gone.into_values() {
            self.snarl.remove_node(node);
        }
        let wanted: BTreeSet<(OutPinId, InPinId)> = function
            .wires
            .iter()
            .filter_map(|(from, to)| Some((self.exit(from)?, self.entry(to)?)))
            .collect();
        let known: BTreeSet<(OutPinId, InPinId)> = self.snarl.wires().collect();
        for (from, to) in known.difference(&wanted) {
            self.snarl.disconnect(*from, *to);
        }
        for (from, to) in wanted.difference(&known) {
            self.snarl.connect(*from, *to);
        }
    }

    pub fn place(&mut self, places: impl Fn(&str) -> Vec2) {
        for node in self.snarl.nodes_info_mut() {
            node.pos = (places(&node.value.id) + Vec2::splat(AROUND)).to_pos2();
        }
    }

    pub fn id(&self, node: NodeId) -> &str {
        self.snarl
            .get_node(node)
            .map_or("", |shown| shown.id.as_str())
    }

    fn exit(&self, key: &str) -> Option<OutPinId> {
        let node = *self.nodes.get(graph_edits::source(key))?;
        let exit = key.split_once('.').map(|(_, exit)| exit);
        let exits = graph_edits::exits(self.snarl.get_node(node)?.step.as_ref());
        let output = exits.iter().position(|it| *it == exit)?;
        Some(OutPinId { node, output })
    }

    fn entry(&self, id: &str) -> Option<InPinId> {
        let node = *self.nodes.get(id)?;
        self.snarl.get_node(node)?.step.as_ref()?;
        Some(InPinId { node, input: 0 })
    }

    pub fn key(&self, exit: OutPinId) -> String {
        let shown = self.snarl.get_node(exit.node);
        let exits = graph_edits::exits(shown.and_then(|shown| shown.step.as_ref()));
        let exit_name = exits.get(exit.output).copied().flatten();
        graph_edits::key(self.id(exit.node), exit_name)
    }

    pub fn keys_into(&self, id: &str, function: &Function) -> Vec<String> {
        let wires = function.wires.iter().filter(|(_, to)| *to == id);
        wires.map(|(from, _)| from.clone()).collect()
    }

    pub fn rewired(&self, function: &Function) -> BTreeMap<String, Option<String>> {
        let is_drawn = |from: &str, to: &str| self.exit(from).is_some() && self.entry(to).is_some();
        let now: BTreeMap<String, String> = self
            .snarl
            .wires()
            .map(|(from, to)| (self.key(from), self.id(to.node).to_string()))
            .collect();
        let mut changes = BTreeMap::new();
        for (from, to) in function
            .wires
            .iter()
            .filter(|(from, to)| is_drawn(from, to))
        {
            if !now.contains_key(from) {
                changes.insert(from.clone(), None);
            } else if now.get(from) != Some(to) {
                changes.insert(from.clone(), now.get(from).cloned());
            }
        }
        for (from, to) in now {
            if !function.wires.contains_key(&from) {
                changes.insert(from, Some(to));
            }
        }
        changes
    }
}

impl Viewer<'_> {
    fn letters(&self, size: f32) -> Option<FontId> {
        (size * self.lens.scaling >= SMALLEST_LETTERS).then(|| FontId::proportional(size))
    }

    fn is_seen(&self, node: NodeId, snarl: &Snarl<Shown>) -> bool {
        snarl.get_node_info(node).is_some_and(|node| {
            let size = size_of(node.value.step.as_ref());
            Rect::from_min_size(node.pos, size).intersects(self.ground)
        })
    }

    fn color(&self, shown: &Shown, color: Color32) -> Color32 {
        if shown.is_reached {
            color
        } else {
            color.gamma_multiply(PALE)
        }
    }

    fn dot(&self, end: End, shown: &Shown, is_full: bool) -> Dot {
        let colors = &self.look.colors;
        Dot {
            end,
            spots: Rc::clone(&self.spots),
            line: self.color(shown, colors.text),
            fill: if is_full { colors.text } else { colors.field },
        }
    }
}

impl SnarlViewer<Shown> for Viewer<'_> {
    fn title(&mut self, shown: &Shown) -> String {
        shown.title.clone()
    }

    fn inputs(&mut self, shown: &Shown) -> usize {
        usize::from(shown.step.is_some())
    }

    fn outputs(&mut self, shown: &Shown) -> usize {
        graph_edits::exits(shown.step.as_ref()).len()
    }

    fn has_body(&mut self, _: &Shown) -> bool {
        true
    }

    fn has_node_menu(&mut self, shown: &Shown) -> bool {
        shown.step.is_some()
    }

    fn has_on_hover_popup(&mut self, shown: &Shown) -> bool {
        !shown.told.is_empty()
    }

    fn current_transform(&mut self, to_global: &mut TSTransform, _: &mut Snarl<Shown>) {
        *to_global = self.lens;
    }

    fn node_frame(
        &mut self,
        default: Frame,
        node: NodeId,
        _: &[InPin],
        _: &[OutPin],
        snarl: &Snarl<Shown>,
    ) -> Frame {
        let shown = &snarl[node];
        let colors = &self.look.colors;
        let line = if !shown.told.is_empty() {
            colors.warning
        } else if self.chosen.contains(&shown.id) {
            colors.accent
        } else {
            colors.line
        };
        let glow = Shadow {
            offset: [0, 0],
            blur: GLOW,
            spread: GLOW,
            color: colors.bright_text,
        };
        let is_lit = self.lit.contains(&shown.id);
        let fill = if self.stopping.stands_at == Some(shown.id.as_str()) {
            default.fill.blend(colors.accent.gamma_multiply(0.35))
        } else {
            default.fill
        };
        default
            .fill(self.color(shown, fill))
            .stroke(Stroke::new(EDGE, line))
            .shadow(if is_lit { glow } else { Shadow::NONE })
    }

    fn header_frame(
        &mut self,
        default: Frame,
        node: NodeId,
        _: &[InPin],
        _: &[OutPin],
        snarl: &Snarl<Shown>,
    ) -> Frame {
        let shown = &snarl[node];
        let fill = match shown.step {
            None => self.look.colors.accent,
            Some(_) => default.fill,
        };
        default.fill(self.color(shown, fill))
    }

    fn show_header(
        &mut self,
        node: NodeId,
        _: &[InPin],
        _: &[OutPin],
        ui: &mut Ui,
        snarl: &mut Snarl<Shown>,
    ) {
        let shown = &snarl[node];
        let size = vec2(
            wide(shown.step.as_ref()) - 2.0 * AROUND - BETWEEN,
            TITLE_HIGH,
        );
        let (place, _) = ui.allocate_exact_size(size, Sense::hover());
        let Some(font) = self.letters(TITLE_SIZE) else {
            return;
        };
        if !self.is_seen(node, snarl) {
            return;
        }
        let color = match shown.step {
            None => self.look.colors.on_accent,
            Some(_) => self.look.colors.bright_text,
        };
        let color = self.color(shown, color);
        let painter = ui.painter().with_clip_rect(place.intersect(ui.clip_rect()));
        let at = place.left_center();
        painter.text(at, Align2::LEFT_CENTER, &shown.title, font, color);
    }

    fn show_input(
        &mut self,
        pin: &InPin,
        _: &mut Ui,
        snarl: &mut Snarl<Shown>,
    ) -> impl SnarlPin + 'static {
        let is_full = !pin.remotes.is_empty();
        self.dot(End::Entry(pin.id), &snarl[pin.id.node], is_full)
    }

    fn show_output(
        &mut self,
        pin: &OutPin,
        ui: &mut Ui,
        snarl: &mut Snarl<Shown>,
    ) -> impl SnarlPin + 'static {
        let shown = &snarl[pin.id.node];
        let exits = graph_edits::exits(shown.step.as_ref());
        if let Some(name) = exits.get(pin.id.output).copied().flatten() {
            let size = vec2(EXIT_WORD, EXIT_HIGH);
            let (place, _) = ui.allocate_exact_size(size, Sense::hover());
            if let Some(font) = self.letters(SMALL_SIZE) {
                let color = self.color(shown, self.look.colors.quiet_text);
                let at = place.right_center() - vec2(PIN, 0.0);
                ui.painter()
                    .text(at, Align2::RIGHT_CENTER, name, font, color);
            }
        }
        self.dot(End::Exit(pin.id), shown, !pin.remotes.is_empty())
    }

    fn show_body(
        &mut self,
        node: NodeId,
        _: &[InPin],
        _: &[OutPin],
        ui: &mut Ui,
        snarl: &mut Snarl<Shown>,
    ) {
        let shown = &snarl[node];
        let step = shown.step.as_ref();
        let across = wide(step) - 2.0 * AROUND - 3.0 * BETWEEN - room_of_exits(step);
        let size = vec2(across, LINE * rows(step) as f32);
        let (place, _) = ui.allocate_exact_size(size, Sense::hover());
        let (Some(step), true) = (step, self.lens.scaling >= FIELDS_FROM) else {
            return;
        };
        if self.is_seen(node, snarl)
            && let Some(changed) = self.pen.fields(ui, place, &shown.id, &shown.title, step)
        {
            self.changed = Some((shown.id.clone(), changed));
        }
    }

    fn final_node_rect(&mut self, node: NodeId, rect: Rect, ui: &mut Ui, snarl: &mut Snarl<Shown>) {
        self.rects.push((node, rect));
        self.scope = Some(ui.scope_id());
        let shown = &snarl[node];
        let colors = &self.look.colors;
        if self.stopping.marked.contains(&shown.id) {
            let painter = ui.painter();
            painter.circle_filled(rect.left_top(), MARK, colors.warning);
        }
        let Some(font) = self.letters(SMALL_SIZE) else {
            return;
        };
        if self.stopping.stands_at == Some(shown.id.as_str()) {
            let at = rect.left_top() + vec2(MARK + BETWEEN, -3.0);
            let (words, color) = (STANDS_HERE, colors.bright_text);
            ui.painter()
                .text(at, Align2::LEFT_BOTTOM, words, font.clone(), color);
        }
        if let Some(left) = self.left.get(&shown.id) {
            let at = rect.right_top() - vec2(0.0, 3.0);
            let color = colors.bright_text;
            ui.painter()
                .text(at, Align2::RIGHT_BOTTOM, left, font.clone(), color);
        }
        if !shown.told.is_empty() {
            let told = shown.told.clone();
            let words = ui
                .painter()
                .layout(told, font, colors.warning, LETTERS_OF_TROUBLE);
            let at = rect.left_bottom() + vec2(0.0, 3.0);
            ui.painter().galley(at, words, colors.warning);
        }
    }

    fn show_on_hover_popup(
        &mut self,
        node: NodeId,
        _: &[InPin],
        _: &[OutPin],
        ui: &mut Ui,
        snarl: &mut Snarl<Shown>,
    ) {
        ui.label(&snarl[node].told);
    }

    fn show_node_menu(
        &mut self,
        node: NodeId,
        _: &[InPin],
        _: &[OutPin],
        ui: &mut Ui,
        snarl: &mut Snarl<Shown>,
    ) {
        let shown = &snarl[node];
        let mut offer = |ui: &mut Ui, words: &str, deed: Deed| {
            if ui.button(words).clicked() {
                self.deed = Some((shown.id.clone(), deed));
                ui.close();
            }
        };
        offer(ui, "Copy", Deed::Copy);
        offer(ui, "Cut", Deed::Cut);
        offer(ui, "Double", Deed::Double);
        offer(ui, "Delete", Deed::Delete);
        offer(ui, "Make a Function", Deed::MakeAFunction);
        if matches!(shown.step, Some(Step::Run(_))) {
            offer(ui, "Open the Function", Deed::OpenTheFunction);
        }
        if self.stopping.marked.contains(&shown.id) {
            offer(ui, "Take Its Mark Away", Deed::Mark);
        } else {
            offer(ui, "Mark This Box", Deed::Mark);
        }
        let object = shown.step.as_ref().and_then(crate::graph_menu::object_of);
        if object.is_some_and(crate::graph_menu::is_an_object) {
            offer(ui, "Show the Object", Deed::ShowTheObject);
        }
    }

    fn connect(&mut self, from: &OutPin, to: &InPin, snarl: &mut Snarl<Shown>) {
        self.is_connected = true;
        if !self.is_stopped {
            snarl.drop_outputs(from.id);
            snarl.connect(from.id, to.id);
        }
    }
}

pub(crate) fn frame_of(context: &egui::Context, graph: Id, node: NodeId) -> Option<Response> {
    context.read_response(graph.with(("snarl-node", node)).with("frame"))
}

pub(crate) fn drag_with_shift(context: &egui::Context, graph: Id) -> Option<Response> {
    context.read_response(graph.with("select"))
}

pub(crate) fn leave_the_pointer_to_the_box(
    ui: &mut Ui,
    layer: LayerId,
    scope: Id,
    snarl: &Snarl<Shown>,
) {
    let builder = UiBuilder::new().layer_id(layer).max_rect(Rect::ZERO);
    let above = ui.new_child(builder);
    for wire in snarl.wires() {
        let id = scope.with(wire);
        if above.ctx().read_response(id).is_some() {
            above.interact(Rect::NOTHING, id, Sense::hover());
        }
    }
}
