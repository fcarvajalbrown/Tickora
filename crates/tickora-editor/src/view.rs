use std::collections::BTreeMap;
use std::sync::Arc;

use egui::viewport::CursorGrab;
use egui::{
    Align2, Color32, Context, CursorIcon, Id, Key, Mesh, PointerButton, Pos2, Rect, Response, Role,
    Sense, Shape, TextStyle, Ui, Vec2, ViewportCommand, WidgetInfo, pos2,
};
use tickora_core::path::AssetPath;
use tickora_level::{Lens, LevelView, Source, Surface, along, corners, start_camera};
use tickora_project::{Edit, Object, ObjectId, Warning};
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::math::Vec3;
use tickora_render::{Ground, PerspectiveCamera, Rotator};

use crate::canvas::{Canvas, Graphics, Shot, Version};
use crate::deeds::{self, Deed};
use crate::fields::{Target, shown_name};
use crate::flight::{FlyCamera, Push};
use crate::handles::{Grip, Handle, Motion, can_be_sized};
use crate::legend;
use crate::links::{self, Links};
use crate::look;
use crate::marks::{Drawings, Marks};
use crate::moves::{Buttons, Way};
use crate::open::OpenProject;
use crate::overlay::{self, Icon};
use crate::picking;
use crate::placing::{Carried, Placing, open_air};
use crate::selection::Selection;
use crate::shades::{self, Shade};
use crate::sight::Sight;
use crate::tools::{Tool, Tools};

pub const NAME: &str = "3D view";
pub const MORE: [(&str, &str); 9] = [
    ("Click", "Select; Ctrl and Shift select more"),
    ("Right click", "Menu of what is there"),
    ("Wheel", "Go forward and back"),
    ("Wheel, right button held", "Fly faster or slower"),
    ("Drag a handle", "Move, turn or size what is selected"),
    ("Alt + drag a handle", "Move a copy"),
    ("Drag a mesh file", "Add it to the level"),
    ("Double click in the Outliner", "Go to that object"),
    ("Escape", "Give up a drag"),
];
const FROM_A_CORNER: Rotator = Rotator {
    pitch: -45.0,
    yaw: 45.0,
    roll: 0.0,
};
const TREMOR_POINTS: f32 = 4.0;
const USUAL_DISTANCE_CM: f64 = 500.0;
const NEAREST_CM: f64 = 50.0;
const FARTHEST_CM: f64 = 10_000.0;
const NEAREST_FOR_THE_WHEEL_CM: f64 = 150.0;
const WALK_FASTER_THAN_THE_PICTURE: f64 = 2.0;
const CLOSEST_TO_A_SHAPE_CM: f64 = 60.0;
const CLOSEST_TO_A_PLACE_CM: f64 = 200.0;
const CLOSEST_TO_A_LEVEL_CM: f64 = 300.0;
const LONGEST_STEP_SECONDS: f32 = 0.1;
const FIRST_LAMP_BOX: &str = "Getting the first lamp box ready. This takes a few seconds, once.";
pub(crate) const WHOLE_PICTURE: Rect = Rect {
    min: pos2(0.0, 0.0),
    max: pos2(1.0, 1.0),
};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Looked {
    revision: u64,
    previews: u64,
    camera: PerspectiveCamera,
    pixels: (u32, u32),
    shade: Shade,
    marks: Marks,
    grid: bool,
}

struct Drag {
    sight: Sight,
    handle: Handle,
    grip: Grip,
    from: Pos2,
    objects: Vec<Object>,
    copying: bool,
    motion: Motion,
    edits: Vec<Edit>,
    revision: u64,
    before: Selection,
}

struct Hold {
    way: Way,
    buttons: Buttons,
    ever: Buttons,
    from: Pos2,
    moved: Vec2,
    started: bool,
    pivot: Vec3,
    centimetres_a_point: f64,
}

pub(crate) struct Asked {
    pub at: Pos2,
    pub surface: Surface,
    pub on: Option<ObjectId>,
}

pub(crate) struct Desk<'a> {
    pub project: &'a OpenProject,
    pub selection: &'a mut Selection,
    pub tools: &'a Tools,
    pub invites: Option<&'a str>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum LampBoxes {
    #[default]
    Unmet,
    Announced,
    Ready,
}

#[derive(Default)]
pub struct View {
    graphics: Option<Graphics>,
    canvas: Option<Canvas>,
    fly: Option<FlyCamera>,
    left_at: BTreeMap<AssetPath, FlyCamera>,
    hold: Option<Hold>,
    strayed: bool,
    asked: Option<Asked>,
    asked_at: Option<Pos2>,
    surface_of: Option<String>,
    looked: Option<Looked>,
    seen_from: Option<PerspectiveCamera>,
    drawings: Drawings,
    problem: Option<String>,
    lamp_boxes: LampBoxes,
    level: Option<LevelView>,
    icons: Vec<Icon>,
    links: Links,
    drag: Option<Drag>,
    placing: Option<Placing>,
    deed: Option<Deed>,
    says: Option<String>,
    refused: Option<String>,
    pictures: u64,
    place: Option<Rect>,
}

impl Drag {
    fn pull(&mut self, sight: &Sight, to: Pos2, desk: &Desk) {
        let kinds = desk.project.project().kinds();
        let motion = self
            .handle
            .motion(sight, self.grip, self.from, to, desk.tools);
        let Some(motion) = motion.filter(|motion| *motion != self.motion) else {
            return;
        };
        self.motion = motion;
        self.edits = self.handle.edits(motion, &self.objects, desk.tools, kinds);
        if self.copying {
            let made = self.objects.iter().cloned().map(Edit::Create);
            self.edits = made.chain(std::mem::take(&mut self.edits)).collect();
        }
    }

    fn deed(self) -> Deed {
        let does = match (self.copying, self.motion) {
            (true, _) => "Copy",
            (false, Motion::Spin { .. }) => "Turn",
            (false, Motion::Grow(_) | Motion::Stretch { .. }) => "Size",
            (false, Motion::Still | Motion::Slide(_)) => "Move",
        };
        Deed {
            name: deeds::named(does, &self.objects),
            edits: self.edits,
        }
    }
}

impl View {
    pub fn with_graphics(graphics: Graphics) -> View {
        View {
            graphics: Some(graphics),
            ..View::default()
        }
    }

    pub fn camera(&self) -> Option<PerspectiveCamera> {
        self.fly.map(|fly| fly.camera)
    }

    pub fn stand_at(&mut self, camera: PerspectiveCamera) {
        self.fly = Some(FlyCamera::new(camera));
    }

    pub fn flying_speed(&self) -> Option<f64> {
        let looks = self.hold.as_ref().filter(|hold| hold.way == Way::Look);
        looks.and(self.fly).map(|fly| fly.speed)
    }

    pub fn is_steering(&self) -> bool {
        self.hold.is_some()
    }

    fn is_moving(&self) -> bool {
        self.hold.as_ref().is_some_and(|hold| hold.started)
    }

    pub(crate) fn surface_ahead(&self) -> Option<Surface> {
        let sight = self.sight()?;
        let pixel = sight.pixel(sight.place.center());
        let surface = self.level.as_ref()?.surface_under(pixel, None);
        Some(surface.unwrap_or_else(|| open_air(&sight, pixel)))
    }

    pub(crate) fn take_surface(&mut self) -> Option<String> {
        self.surface_of.take()
    }

    pub(crate) fn take_question(&mut self) -> Option<Asked> {
        self.asked.take()
    }

    pub(crate) fn frame(&mut self, project: &OpenProject, ids: &[ObjectId]) {
        let (Some(source), Some(fly)) = (project.source(), &mut self.fly) else {
            return;
        };
        let size = match &self.level {
            Some(level) => [level.lens().width, level.lens().height],
            None => return,
        };
        let others = source.level.objects().map(Object::id);
        let others = others.filter(|id| !ids.contains(id)).cloned().collect();
        let mut wanted = source;
        let mut closest = CLOSEST_TO_A_LEVEL_CM;
        if !ids.is_empty() {
            wanted.hidden = &others;
            let mut objects = ids.iter().filter_map(|id| source.level.object(id));
            closest = if objects.any(|object| corners(object, source).is_some()) {
                CLOSEST_TO_A_SHAPE_CM
            } else {
                CLOSEST_TO_A_PLACE_CM
            };
        }
        let camera = fly.camera;
        if let Ok(lens) = Lens::framing(wanted, camera.rotation, camera.fov, size, closest) {
            fly.camera = lens.camera;
        }
    }

    pub fn pictures(&self) -> u64 {
        self.pictures
    }

    pub fn pictures_sent(&self) -> u32 {
        self.canvas.as_ref().map_or(0, Canvas::pictures_sent)
    }

    pub fn place(&self) -> Option<Rect> {
        self.place
    }

    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    pub fn warnings(&self) -> &[Warning] {
        self.level.as_ref().map_or(&[], LevelView::warnings)
    }

    pub fn sight(&self) -> Option<Sight> {
        let lens = *self.level.as_ref()?.lens();
        self.place.map(|place| Sight { lens, place })
    }

    pub fn icons(&self) -> impl Iterator<Item = &ObjectId> {
        self.icons.iter().map(|icon| &icon.id)
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some() || self.placing.is_some()
    }

    pub fn is_placing(&self) -> bool {
        self.placing.is_some()
    }

    pub fn says(&self) -> Option<&str> {
        self.says.as_deref()
    }

    pub(crate) fn dragged(&self) -> Option<Vec<Edit>> {
        let placing = self.placing.as_ref().map(Placing::edits);
        placing.or_else(|| self.drag.as_ref().map(|drag| drag.edits.clone()))
    }

    pub(crate) fn take_deed(&mut self) -> Option<Deed> {
        self.deed.take()
    }

    pub(crate) fn look_again(&mut self) {
        self.looked = None;
    }

    pub(crate) fn forget_project(&mut self) {
        self.forget_level();
        self.fly = None;
        self.left_at.clear();
    }

    pub(crate) fn change_level(&mut self, from: AssetPath, to: &AssetPath) {
        self.forget_level();
        if let Some(fly) = self.fly.take() {
            self.left_at.insert(from, fly);
        }
        self.fly = self.left_at.get(to).copied();
    }

    fn forget_level(&mut self) {
        self.looked = None;
        self.seen_from = None;
        self.drawings = Drawings::default();
        self.problem = None;
        self.level = None;
        self.icons.clear();
        self.drag = None;
        self.placing = None;
        self.deed = None;
        self.asked = None;
    }

    pub(crate) fn begin(&mut self) {
        self.place = None;
        self.says = None;
    }

    pub(crate) fn end(&mut self, context: &Context, selection: &mut Selection) {
        if self.place.is_none() {
            self.land(context, false);
            self.placing = None;
            self.let_go(selection);
        }
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let project = desk.project;
        let scale = ui.pixels_per_point();
        let place = whole_pixels(ui.max_rect().intersect(ui.clip_rect()), scale);
        let pixels = (place.size() * scale).round();
        let pixels = (pixels.x as u32, pixels.y as u32);
        if !place.is_positive() {
            return;
        }
        self.place = Some(place);
        let response = ui.interact(place, Id::unique(NAME), Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, NAME));
        if self.fly.is_none() {
            self.fly = first_camera(project, pixels).map(FlyCamera::new);
        }
        self.steer(ui, &response, desk);
        let ground = desk.tools.grid.then(|| look::of(ui.ctx()).ground());
        self.look(project, desk.tools, pixels, ground);
        match (&self.problem, &self.canvas) {
            (Some(problem), _) => {
                let text = format!("The level cannot be drawn: {problem}");
                ui.centered_and_justified(|ui| ui.colored_label(ui.visuals().warn_fg_color, text));
                self.placing = None;
                self.let_go(desk.selection);
            }
            (None, Some(canvas)) => {
                let mut picture = Mesh::with_texture(canvas.texture());
                picture.add_rect_with_uv(place, WHOLE_PICTURE, Color32::WHITE);
                ui.painter().add(Shape::mesh(picture));
                self.handle(ui, &response, desk);
            }
            (None, None) => {}
        }
        if self.lamp_boxes == LampBoxes::Announced {
            ui.painter()
                .rect_filled(place, 0.0, ui.visuals().panel_fill);
            ui.centered_and_justified(|ui| ui.label(FIRST_LAMP_BOX));
            ui.ctx().request_repaint();
        }
    }

    fn look(
        &mut self,
        project: &OpenProject,
        tools: &Tools,
        pixels: (u32, u32),
        ground: Option<Ground>,
    ) {
        let Some(camera) = self.camera() else {
            return;
        };
        let wanted = Looked {
            revision: project.revision(),
            previews: project.previews(),
            camera,
            pixels,
            shade: tools.shade,
            marks: tools.marks,
            grid: tools.grid,
        };
        if self.looked == Some(wanted) {
            return;
        }
        let has_boxes = || project.source().is_some_and(Source::has_lamp_boxes);
        if self.lamp_boxes == LampBoxes::Unmet && has_boxes() {
            self.lamp_boxes = LampBoxes::Announced;
            return;
        }
        if self.lamp_boxes == LampBoxes::Announced {
            self.lamp_boxes = LampBoxes::Ready;
        }
        self.looked = Some(wanted);
        self.seen_from = match (tools.shade, self.seen_from) {
            (Shade::Culling, None) => Some(camera),
            (Shade::Culling, chosen) => chosen,
            _ => None,
        };
        self.level = None;
        self.icons.clear();
        self.problem = self.draw(project, wanted, ground).err();
    }

    fn draw(
        &mut self,
        project: &OpenProject,
        wanted: Looked,
        ground: Option<Ground>,
    ) -> Result<(), String> {
        let source = project.source().ok_or("it is no longer in the project")?;
        if self.canvas.is_none() {
            let graphics = self.graphics.as_ref().ok_or("there is no graphics card")?;
            self.canvas = Some(Canvas::new(graphics, wanted.pixels)?);
        }
        if let Some(canvas) = &mut self.canvas {
            canvas.resize(wanted.pixels)?;
            let lines = self.drawings.lines(project, wanted.marks);
            let shot = Shot {
                version: Version {
                    revision: wanted.revision,
                    previews: wanted.previews,
                    assets_read: project.assets_read(),
                },
                camera: wanted.camera,
                seen_from: self.seen_from.unwrap_or(wanted.camera),
                shade: wanted.shade,
                ground: ground.as_ref(),
                lines: &lines,
            };
            let level = canvas.draw(source, &shot)?;
            self.icons = overlay::icons(&level);
            self.level = Some(level);
            self.pictures += 1;
        }
        Ok(())
    }

    fn looked_at(&self, desk: &Desk, at: Pos2) -> Option<(Vec3, f64)> {
        let (sight, camera) = (self.sight()?, self.camera()?);
        let level = self.level.as_ref()?;
        let depth_of = |pixel| {
            level
                .surface_under(pixel, None)
                .map(|surface| surface.depth)
        };
        let middle = sight.pixel(sight.place.center());
        let in_front = depth_of(middle);
        let [forward, _, _] = camera.rotation.axes();
        let away = in_front.unwrap_or(USUAL_DISTANCE_CM);
        let away = away.clamp(NEAREST_CM, FARTHEST_CM);
        let chosen = middle_of(desk.project.source()?, desk.selection);
        let pivot = chosen.unwrap_or_else(|| along(camera.location, forward, away));
        let depth = depth_of(sight.pixel(at)).or(in_front);
        let depth = depth.unwrap_or(USUAL_DISTANCE_CM);
        Some((pivot, depth.clamp(NEAREST_CM, FARTHEST_CM)))
    }

    fn take_hold(&self, desk: &Desk, way: Way, buttons: Buttons, from: Pos2) -> Option<Hold> {
        let (pivot, depth) = self.looked_at(desk, from)?;
        let sight = self.sight()?;
        let points_a_pixel = f64::from(sight.place.width()) / f64::from(sight.lens.width);
        Some(Hold {
            way,
            buttons,
            ever: buttons,
            from,
            moved: Vec2::ZERO,
            started: false,
            pivot,
            centimetres_a_point: sight.lens.centimetres_per_pixel(depth) / points_a_pixel,
        })
    }

    fn is_on_a_handle(&self, ui: &Ui, desk: &Desk, at: Pos2) -> bool {
        let (Some(sight), Some(level)) = (self.sight(), desk.project.level()) else {
            return false;
        };
        let kinds = desk.project.project().kinds();
        let objects: Vec<&Object> = desk.selection.objects(level).collect();
        Handle::of(&objects, desk.tools, kinds, look::of(ui.ctx()).handles)
            .is_some_and(|handle| handle.grip_at(&sight, at).is_some())
    }

    fn steer(&mut self, ui: &Ui, response: &Response, desk: &mut Desk) {
        let context = ui.ctx();
        self.strayed = false;
        let style = desk.tools.mouse;
        let (pressed, down, modifiers, at, focused) = context.input(|input| {
            let pointer = &input.pointer;
            (
                Buttons::pressed(pointer),
                Buttons::down(pointer),
                input.modifiers,
                pointer.latest_pos(),
                input.focused,
            )
        });
        let down = if focused { down } else { Buttons::default() };
        let can_begin = self.hold.is_none() && !self.is_dragging() && self.problem.is_none();
        if can_begin && response.is_pointer_button_down_on() && pressed.any() {
            response.request_focus();
            let from = at.filter(|at| !pressed.left || !self.is_on_a_handle(ui, desk, *at));
            if let (Some(from), Some(way)) = (from, style.way(down, modifiers)) {
                self.hold = self.take_hold(desk, way, down, from);
            }
        }
        if let Some(hold) = &self.hold
            && hold.buttons != down
            && let Some(way) = style.way(down, modifiers)
        {
            let next = self.take_hold(desk, way, down, hold.from);
            if let (Some(hold), Some(next)) = (&mut self.hold, next) {
                *hold = Hold {
                    ever: hold.ever.and(down),
                    started: hold.started,
                    moved: hold.moved,
                    ..next
                };
            }
        }
        let wheel = context.input(|input| f64::from(input.smooth_scroll_delta().y));
        if self.hold.is_none() && wheel != 0.0 && !self.is_dragging() && response.contains_pointer()
        {
            let depth = at.and_then(|at| self.looked_at(desk, at));
            let depth = depth.map_or(USUAL_DISTANCE_CM, |(_, depth)| depth);
            if let Some(fly) = &mut self.fly {
                fly.roll_wheel(wheel, depth.max(NEAREST_FOR_THE_WHEEL_CM));
            }
        }
        self.keep_steering(context, wheel, style.camera_goes_with_the_mouse());
        if self.hold.is_some() && !down.any() {
            self.land(context, focused);
        } else if self.hold.is_none() && !self.strayed && response.secondary_clicked() {
            self.asked_at = response.interact_pointer_pos();
        }
    }

    fn keep_steering(&mut self, context: &Context, wheel: f64, with_the_mouse: bool) {
        let (Some(hold), Some(fly)) = (&mut self.hold, &mut self.fly) else {
            return;
        };
        let (mut moved, push, seconds) = context.input(|input| {
            let pointer = &input.pointer;
            let push = Push::held(|key| input.key_down(key));
            let moved = pointer.motion().unwrap_or_else(|| pointer.delta());
            (moved, push, input.stable_dt.min(LONGEST_STEP_SECONDS))
        });
        let looks = hold.way == Way::Look;
        let flies = looks && push != Push::default();
        if !hold.started {
            hold.moved += moved;
            let turned_the_wheel = looks && wheel != 0.0;
            if hold.moved.length() <= TREMOR_POINTS && !flies && !turned_the_wheel {
                return;
            }
            moved = hold.moved;
            hold.started = true;
            for grab in [CursorGrab::Confined, CursorGrab::Locked] {
                context.send_viewport_cmd(ViewportCommand::CursorGrab(grab));
            }
        }
        context.set_cursor_icon(CursorIcon::None);
        let across = [f64::from(moved.x), f64::from(moved.y)];
        let centimetres = hold.centimetres_a_point;
        match hold.way {
            Way::Look => {
                fly.change_speed(wheel);
                fly.turn(across);
                if flies {
                    fly.fly(push, f64::from(seconds));
                    context.request_repaint();
                }
            }
            Way::Walk => fly.walk(across, centimetres * WALK_FASTER_THAN_THE_PICTURE),
            Way::Pan if with_the_mouse => fly.pan(across, centimetres),
            Way::Pan => fly.pan(across.map(|part| -part), centimetres),
            Way::Orbit => fly.orbit(across, hold.pivot),
            Way::Dolly => fly.dolly(across, hold.pivot),
        }
    }

    fn answer(&mut self, desk: &mut Desk) {
        let (Some(at), Some(sight)) = (self.asked_at.take(), self.sight()) else {
            return;
        };
        let Some(level) = &self.level else {
            return;
        };
        let pixel = sight.pixel(at);
        let surface = level.surface_under(pixel, None);
        let on = self.shown_at(pixel, desk.tools);
        if let Some(target) = on.clone().map(Target::Object)
            && !desk.selection.contains(&target)
        {
            *desk.selection = Selection::only(Some(target));
        }
        self.asked = Some(Asked {
            at,
            surface: surface.unwrap_or_else(|| open_air(&sight, pixel)),
            on,
        });
    }

    fn handle(&mut self, ui: &Ui, response: &Response, desk: &mut Desk) {
        let project = desk.project;
        let (Some(sight), Some(source)) = (self.sight(), project.source()) else {
            return;
        };
        let look = look::of(ui.ctx());
        let kinds = project.project().kinds();
        self.answer(desk);
        self.keep_dragging(ui, &sight, desk);
        self.carry(ui, response, &sight, desk);
        let mut hot = self.drag.as_ref().map(|drag| drag.grip);
        if !self.is_dragging() && !self.is_moving() {
            hot = self.press(ui, response, &sight, desk);
        }
        let objects: Vec<&Object> = desk.selection.objects(source.level).collect();
        let handle = match &self.drag {
            Some(drag) => Some(drag.handle.moved(drag.motion)),
            None if desk.invites.is_some() => None,
            None => Handle::of(&objects, desk.tools, kinds, look.handles),
        };
        let painter = ui.painter().with_clip_rect(sight.place);
        if desk.tools.grid {
            overlay::draw_axes(&painter, &sight);
        }
        if source.level.objects().next().is_none() {
            let text = "This level is empty";
            let font = TextStyle::Body.resolve(ui.style());
            let at = sight.place.center();
            painter.text(
                at,
                Align2::CENTER_CENTER,
                text,
                font,
                look.colors.quiet_text,
            );
        }
        if desk.tools.icons {
            overlay::draw_icons(&painter, &sight, &self.icons, desk.selection);
        }
        let labels = self
            .links
            .draw(&painter, &sight, project, source, desk.selection);
        let measured = self.canvas.as_ref().and_then(Canvas::measured);
        let mut rows = shades::legend(desk.tools.shade, measured);
        rows.extend(self.drawings.legend(desk.tools.marks));
        legend::draw(ui, &painter, sight.place, &rows);
        overlay::draw_boxes(&painter, &sight, source, objects.iter().copied());
        let placed = self.placing.iter();
        let placed = placed.filter_map(|placing| source.level.object(&placing.id));
        overlay::draw_boxes(&painter, &sight, source, placed);
        if let Some(handle) = &handle {
            handle.draw(&sight, &painter, hot, self.drag.is_some());
        }
        let covered = handle.map(|handle| handle.covers(&sight));
        links::write(&painter, &labels, covered, sight.place);
        if let Some(says) = desk.invites {
            picking::invite(&painter, says, sight.place);
        }
        self.says = match (&self.drag, objects.last()) {
            (Some(drag), main) => Some(drag.handle.says(drag.motion, main.copied(), kinds)),
            (None, Some(main))
                if desk.tools.tool == Tool::Size
                    && !objects.iter().any(|object| can_be_sized(object, kinds)) =>
            {
                Some(format!("{} has no size to change", shown_name(main)))
            }
            _ => None,
        }
        .filter(|says| !says.is_empty());
        if let Some(placing) = &self.placing {
            self.says = Some(placing.says());
        }
    }

    fn carry(&mut self, ui: &Ui, response: &Response, sight: &Sight, desk: &mut Desk) {
        let carried = response.dnd_hover_payload::<Carried>();
        let at = ui.input(|input| input.pointer.latest_pos().filter(|_| input.focused));
        let (Some(carried), Some(at), Some(level)) = (carried, at, &self.level) else {
            self.placing = None;
            return;
        };
        let same = |placing: &Placing| Arc::ptr_eq(&placing.carried, &carried);
        if !self.placing.as_ref().is_some_and(same) {
            self.placing = Placing::new(carried, desk.project);
        }
        let Some(placing) = &mut self.placing else {
            return;
        };
        placing.follow(
            desk.project,
            level,
            sight,
            sight.pixel(at),
            desk.tools.place,
        );
        if placing.placed.is_err() {
            ui.ctx().set_cursor_icon(CursorIcon::NotAllowed);
        }
        if response.dnd_release_payload::<Carried>().is_some() {
            response.request_focus();
            if let Some(deed) = placing.deed() {
                *desk.selection = Selection::of([placing.id.clone()]);
                self.deed = Some(deed);
            }
            self.refused = placing.placed.as_ref().err().cloned();
            self.placing = None;
        }
    }

    pub(crate) fn take_refusal(&mut self) -> Option<String> {
        self.refused.take()
    }

    fn keep_dragging(&mut self, ui: &Ui, sight: &Sight, desk: &mut Desk) {
        let Some(drag) = &mut self.drag else {
            return;
        };
        let (down, at, escaped) = ui.input(|input| {
            (
                input.pointer.primary_down() && input.focused,
                input.pointer.latest_pos(),
                input.key_pressed(Key::Escape),
            )
        });
        if escaped || drag.sight != *sight || drag.revision != desk.project.revision() {
            self.let_go(desk.selection);
            return;
        }
        if let Some(at) = at {
            drag.pull(sight, at, desk);
        }
        if !down && let Some(drag) = self.drag.take() {
            if drag.motion == Motion::Still {
                *desk.selection = drag.before;
            } else {
                self.deed = Some(drag.deed());
            }
        }
    }

    fn press(
        &mut self,
        ui: &Ui,
        response: &Response,
        sight: &Sight,
        desk: &mut Desk,
    ) -> Option<Grip> {
        let project = desk.project;
        let level = project.level()?;
        let kinds = project.project().kinds();
        let objects = deeds::chosen(desk.selection, level);
        let borrowed: Vec<&Object> = objects.iter().collect();
        let handle = Handle::of(&borrowed, desk.tools, kinds, look::of(ui.ctx()).handles);
        let handle = handle.filter(|_| desk.invites.is_none());
        let grip_at = |at: Pos2| {
            let handle = handle.as_ref()?;
            Some((*handle, handle.grip_at(sight, at)?))
        };
        let (pressed, origin, modifiers) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.press_origin(),
                input.modifiers,
            )
        });
        if pressed && response.is_pointer_button_down_on() {
            response.request_focus();
        }
        if response.drag_started_by(PointerButton::Primary)
            && let Some(from) = origin
            && let Some((handle, grip)) = grip_at(from)
        {
            let before = desk.selection.clone();
            let copying = modifiers.alt;
            let objects = if copying {
                deeds::copies(&objects, level, kinds)
            } else {
                objects
            };
            if copying {
                *desk.selection = Selection::of(objects.iter().map(|copy| copy.id().clone()));
            }
            self.drag = Some(Drag {
                sight: *sight,
                handle,
                grip,
                from,
                objects,
                copying,
                motion: Motion::Still,
                edits: Vec::new(),
                revision: desk.project.revision(),
                before,
            });
            self.keep_dragging(ui, sight, desk);
            return Some(grip);
        }
        let at = response.interact_pointer_pos().or(response.hover_pos())?;
        let hot = grip_at(at).map(|(_, grip)| grip);
        if hot.is_none() && !self.strayed && response.clicked_by(PointerButton::Primary) {
            let target = self
                .shown_at(sight.pixel(at), desk.tools)
                .map(Target::Object);
            if let Some(Target::Object(id)) = &target
                && desk.invites.is_none()
                && modifiers.is_none()
                && desk.selection.is_only(id)
            {
                let level = self.level.as_ref();
                self.surface_of = level.and_then(|level| level.material_under(sight.pixel(at), id));
            }
            match target {
                Some(target) if modifiers.command => desk.selection.toggle(target),
                Some(target) if modifiers.shift => desk.selection.add(target),
                None if modifiers.command || modifiers.shift => {}
                target => *desk.selection = Selection::only(target),
            }
        }
        hot
    }

    fn shown_at(&self, pixel: [f64; 2], tools: &Tools) -> Option<ObjectId> {
        let level = self.level.as_ref()?;
        let hits = level.under(pixel).into_iter().map(|hit| hit.id);
        hits.into_iter().find(|id| {
            let mut marks = level.marks().iter();
            let is_mark = marks.any(|mark| mark.id == *id);
            !is_mark || tools.icons && self.icons.iter().any(|icon| icon.id == *id)
        })
    }

    fn let_go(&mut self, selection: &mut Selection) {
        if let Some(drag) = self.drag.take() {
            *selection = drag.before;
        }
    }

    fn land(&mut self, context: &Context, may_ask: bool) {
        let Some(hold) = self.hold.take() else {
            return;
        };
        self.strayed = hold.started;
        if hold.started {
            context.send_viewport_cmd(ViewportCommand::CursorGrab(CursorGrab::None));
            context.send_viewport_cmd(ViewportCommand::CursorPosition(hold.from));
        } else if may_ask && hold.ever.is_only_right() {
            self.asked_at = Some(hold.from);
        }
    }
}

fn middle_of(source: Source, selection: &Selection) -> Option<Vec3> {
    let mut extents = selection
        .objects(source.level)
        .filter_map(|object| source.extent(object.id()));
    let first = extents.next()?;
    let (low, high) = extents.fold(first, |(low, high), (lower, higher)| {
        let part = [0, 1, 2];
        (
            part.map(|axis| low[axis].min(lower[axis])),
            part.map(|axis| high[axis].max(higher[axis])),
        )
    });
    Some([0, 1, 2].map(|axis| f64::midpoint(low[axis], high[axis])))
}

pub(crate) fn whole_pixels(place: Rect, scale: f32) -> Rect {
    let nearly = 1.0 / 64.0;
    let up = |side: f32| (side * scale - nearly).ceil() / scale;
    let down = |side: f32| (side * scale + nearly).floor() / scale;
    Rect {
        min: pos2(up(place.min.x), up(place.min.y)),
        max: pos2(down(place.max.x), down(place.max.y)),
    }
}

fn first_camera(project: &OpenProject, (width, height): (u32, u32)) -> Option<PerspectiveCamera> {
    let source = project.source()?;
    start_camera(source.level, source.kinds).or_else(|| {
        Lens::from_outside(source, FROM_A_CORNER, DEFAULT_FOV, [width, height])
            .ok()
            .map(|lens| lens.camera)
    })
}
