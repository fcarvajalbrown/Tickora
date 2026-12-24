use egui::viewport::CursorGrab;
use egui::{
    Color32, Context, CursorIcon, Id, Key, Mesh, PointerButton, Pos2, Rect, Response, Role, Sense,
    Shape, Ui, ViewportCommand, WidgetInfo, pos2,
};
use tickora_level::{Lens, start_camera};
use tickora_project::Warning;
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::{PerspectiveCamera, Rotator};

use crate::canvas::{Canvas, Graphics};
use crate::flight::{FlyCamera, Push};
use crate::open::OpenProject;

pub const NAME: &str = "3D view";
const FROM_A_CORNER: Rotator = Rotator {
    pitch: -45.0,
    yaw: 45.0,
    roll: 0.0,
};
const LONGEST_STEP_SECONDS: f32 = 0.1;
const WHOLE_PICTURE: Rect = Rect {
    min: pos2(0.0, 0.0),
    max: pos2(1.0, 1.0),
};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Looked {
    revision: u64,
    previews: u64,
    camera: PerspectiveCamera,
    pixels: (u32, u32),
}

#[derive(Default)]
pub struct View {
    graphics: Option<Graphics>,
    canvas: Option<Canvas>,
    fly: Option<FlyCamera>,
    flying_from: Option<Pos2>,
    looked: Option<Looked>,
    problem: Option<String>,
    warnings: Vec<Warning>,
    pictures: u64,
    place: Option<Rect>,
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
        self.flying_from.and(self.fly).map(|fly| fly.speed)
    }

    pub fn pictures(&self) -> u64 {
        self.pictures
    }

    pub fn place(&self) -> Option<Rect> {
        self.place
    }

    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }

    pub(crate) fn forget_level(&mut self) {
        self.fly = None;
        self.looked = None;
        self.problem = None;
        self.warnings.clear();
    }

    pub(crate) fn begin(&mut self) {
        self.place = None;
    }

    pub(crate) fn end(&mut self, context: &Context) {
        if self.place.is_none() {
            self.land(context);
        }
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, project: &OpenProject) {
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
        self.steer(ui, &response);
        self.look(project, pixels);
        match (&self.problem, &self.canvas) {
            (Some(problem), _) => {
                let text = format!("The level cannot be drawn: {problem}");
                ui.centered_and_justified(|ui| ui.colored_label(ui.visuals().warn_fg_color, text));
            }
            (None, Some(canvas)) => {
                let mut picture = Mesh::with_texture(canvas.texture());
                picture.add_rect_with_uv(place, WHOLE_PICTURE, Color32::WHITE);
                ui.painter().add(Shape::mesh(picture));
            }
            (None, None) => {}
        }
    }

    fn look(&mut self, project: &OpenProject, pixels: (u32, u32)) {
        let Some(camera) = self.camera() else {
            return;
        };
        let wanted = Looked {
            revision: project.revision(),
            previews: project.previews(),
            camera,
            pixels,
        };
        if self.looked == Some(wanted) {
            return;
        }
        self.looked = Some(wanted);
        self.problem = self.draw(project, wanted).err();
    }

    fn draw(&mut self, project: &OpenProject, wanted: Looked) -> Result<(), String> {
        let source = project.source().ok_or("it is no longer in the project")?;
        if self.canvas.is_none() {
            let graphics = self.graphics.as_ref().ok_or("there is no graphics card")?;
            self.canvas = Some(Canvas::new(graphics, wanted.pixels)?);
        }
        if let Some(canvas) = &mut self.canvas {
            canvas.resize(wanted.pixels)?;
            self.warnings = canvas.draw(source, wanted.camera)?.warnings().to_vec();
            self.pictures += 1;
        }
        Ok(())
    }

    fn steer(&mut self, ui: &Ui, response: &Response) {
        let context = ui.ctx();
        let (pressed, held) = context.input(|input| {
            let pointer = &input.pointer;
            (
                pointer.button_pressed(PointerButton::Secondary),
                pointer.button_down(PointerButton::Secondary) && input.focused,
            )
        });
        if self.flying_from.is_some() && !held {
            self.land(context);
        } else if self.flying_from.is_none()
            && held
            && pressed
            && response.is_pointer_button_down_on()
        {
            self.take_off(context);
            response.request_focus();
        }
        let Some(fly) = &mut self.fly else {
            return;
        };
        let wheel = context.input(|input| f64::from(input.smooth_scroll_delta().y));
        if self.flying_from.is_none() {
            if wheel != 0.0 && response.contains_pointer() {
                fly.roll_wheel(wheel);
            }
            return;
        }
        context.set_cursor_icon(CursorIcon::None);
        let (moved, push, seconds) = context.input(|input| {
            let pointer = &input.pointer;
            let key = |key| f64::from(u8::from(input.key_down(key)));
            let push = Push {
                forward: key(Key::W) - key(Key::S),
                right: key(Key::D) - key(Key::A),
                up: key(Key::E) - key(Key::Q),
            };
            let moved = pointer.motion().unwrap_or_else(|| pointer.delta());
            (moved, push, input.stable_dt.min(LONGEST_STEP_SECONDS))
        });
        fly.change_speed(wheel);
        fly.turn([f64::from(moved.x), f64::from(moved.y)]);
        if push != Push::default() {
            fly.fly(push, f64::from(seconds));
            context.request_repaint();
        }
    }

    fn take_off(&mut self, context: &Context) {
        self.flying_from = context.input(|input| input.pointer.latest_pos());
        for grab in [CursorGrab::Confined, CursorGrab::Locked] {
            context.send_viewport_cmd(ViewportCommand::CursorGrab(grab));
        }
    }

    fn land(&mut self, context: &Context) {
        if let Some(from) = self.flying_from.take() {
            context.send_viewport_cmd(ViewportCommand::CursorGrab(CursorGrab::None));
            context.send_viewport_cmd(ViewportCommand::CursorPosition(from));
        }
    }
}

fn whole_pixels(place: Rect, scale: f32) -> Rect {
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
    start_camera(source.level).or_else(|| {
        Lens::from_outside(source, FROM_A_CORNER, DEFAULT_FOV, [width, height])
            .ok()
            .map(|lens| lens.camera)
    })
}
