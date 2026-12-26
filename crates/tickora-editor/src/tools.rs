use egui::{Button, Checkbox, ComboBox, RadioButton, Response, Ui};
use serde::{Deserialize, Serialize};

use crate::acts::Act;
use crate::marks::Marks;
use crate::moves::MouseStyle;
use crate::shades::Shade;
use crate::{icons, look};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Move,
    Turn,
    Size,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axes {
    World,
    Object,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snap {
    pub on: bool,
    pub step: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tools {
    pub tool: Tool,
    pub axes: Axes,
    pub place: Snap,
    pub angle: Snap,
    pub scale: Snap,
    pub icons: bool,
    pub shade: Shade,
    pub marks: Marks,
    pub grid: bool,
    pub mouse: MouseStyle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    Handles,
    Axes,
    Steps,
    Shown,
}

const PLACE_STEPS: [f64; 7] = [1.0, 5.0, 10.0, 25.0, 50.0, 100.0, 200.0];
const ANGLE_STEPS: [f64; 7] = [1.0, 5.0, 10.0, 15.0, 30.0, 45.0, 90.0];
const NEARLY_A_STEP: f64 = 1e-6;
const SCALE_STEPS: [f64; 5] = [0.05, 0.1, 0.25, 0.5, 1.0];

impl Default for Tools {
    fn default() -> Tools {
        let snap = |step| Snap { on: true, step };
        Tools {
            tool: Tool::Move,
            axes: Axes::World,
            place: snap(10.0),
            angle: snap(10.0),
            scale: snap(0.25),
            icons: true,
            shade: Shade::Lit,
            marks: Marks::default(),
            grid: true,
            mouse: MouseStyle::default(),
        }
    }
}

impl Snap {
    pub fn round(self, value: f64) -> f64 {
        if self.on {
            (value / self.step).round() * self.step
        } else {
            value
        }
    }

    pub fn resize(self, size: f64, wanted: f64) -> f64 {
        if !self.on {
            return wanted.max(0.0);
        }
        let steps_left = (size / self.step - NEARLY_A_STEP).ceil() - 1.0;
        let steps = ((wanted - size) / self.step).round();
        size + steps.max(-steps_left.max(0.0)) * self.step
    }
}

impl Tool {
    pub const ALL: [Tool; 3] = [Tool::Move, Tool::Turn, Tool::Size];

    pub fn name(self) -> &'static str {
        match self {
            Tool::Move => "Move",
            Tool::Turn => "Turn",
            Tool::Size => "Size",
        }
    }

    pub(crate) fn icon(self) -> &'static str {
        match self {
            Tool::Move => icons::MOVE,
            Tool::Turn => icons::TURN,
            Tool::Size => icons::SIZE,
        }
    }

    pub fn act(self) -> Act {
        match self {
            Tool::Move => Act::MoveTool,
            Tool::Turn => Act::TurnTool,
            Tool::Size => Act::SizeTool,
        }
    }
}

impl Tools {
    pub(crate) fn show(&mut self, ui: &mut Ui, group: Group) {
        match group {
            Group::Handles => self.handles(ui),
            Group::Axes => self.axes(ui),
            Group::Steps => {
                steps(
                    ui,
                    (icons::PLACE_STEPS, "Move in steps"),
                    " cm",
                    &PLACE_STEPS,
                    &mut self.place,
                );
                steps(
                    ui,
                    (icons::ANGLE_STEPS, "Turn in steps"),
                    "\u{b0}",
                    &ANGLE_STEPS,
                    &mut self.angle,
                );
                steps(
                    ui,
                    (icons::SCALE_STEPS, "Size in steps"),
                    "\u{d7}",
                    &SCALE_STEPS,
                    &mut self.scale,
                );
            }
            Group::Shown => self.shown(ui),
        }
    }

    fn shown(&mut self, ui: &mut Ui) {
        self.views(ui);
        toggle(ui, &mut self.grid, icons::GRID, "Grid")
            .on_hover_text("Show the ground at height 0 with a line for each metre");
        toggle(ui, &mut self.icons, icons::MARKS, "Icons")
            .on_hover_text("Show lights, areas and other objects without a model (G)");
    }

    fn views(&mut self, ui: &mut Ui) {
        let icon = if self.shade == Shade::Unlit {
            icons::UNLIT
        } else {
            icons::LIT
        };
        let now = self.shade.act().known().name;
        let sign = icons::text(icon, look::of(ui.ctx()).sizes.icon);
        let menu = ui.menu_button((sign, now), |ui| {
            for shade in Shade::ALL.into_iter().filter(|shade| shade.is_offered()) {
                let known = shade.act().known();
                let button = ui.add(RadioButton::new(self.shade == shade, known.name));
                if button.on_hover_text(known.about).clicked() {
                    self.shade = shade;
                    ui.close();
                }
            }
            ui.separator();
            for act in [Act::Collision, Act::Triggers, Act::Senses] {
                if let Some(on) = self.marks.switch(act).filter(|_| act.is_offered()) {
                    let known = act.known();
                    ui.add(Checkbox::new(on, known.name))
                        .on_hover_text(known.about);
                }
            }
        });
        icons::name(ui, &menu.response, now);
        menu.response
            .on_hover_text("How the level is drawn, and what is marked in it");
    }

    fn handles(&mut self, ui: &mut Ui) {
        for tool in Tool::ALL {
            let button = icons::button(ui, tool.icon()).selected(self.tool == tool);
            let button = ui.add(button.frame_when_inactive(self.tool == tool));
            icons::name(ui, &button, tool.name());
            let known = tool.act().known();
            let about = format!("{} ({})", known.about, known.keys_text(ui.ctx()));
            if button.on_hover_text(about).clicked() {
                self.tool = tool;
            }
        }
    }

    fn axes(&mut self, ui: &mut Ui) {
        let axes = if self.tool == Tool::Size {
            Axes::Object
        } else {
            self.axes
        };
        let (icon, now, other, about) = match axes {
            Axes::World => (
                icons::WORLD,
                "World",
                Axes::Object,
                "The handles follow the axes of the world. Click for those of the object",
            ),
            Axes::Object => (
                icons::OBJECT,
                "Object",
                Axes::World,
                "The handles follow the axes of the object. Click for those of the world",
            ),
        };
        let button = ui.add_enabled(self.tool != Tool::Size, icons::button(ui, icon));
        icons::name(ui, &button, now);
        let button = button.on_disabled_hover_text("The size always follows the object");
        if button.on_hover_text(about).clicked() {
            self.axes = other;
        }
    }
}

fn toggle(ui: &mut Ui, on: &mut bool, icon: &str, name: &str) -> Response {
    let look = look::of(ui.ctx());
    let mut sign = icons::text(icon, look.sizes.icon);
    if *on {
        sign = sign.color(look.colors.switched_on);
    }
    let button = ui.add(Button::new(sign).frame_when_inactive(*on));
    ui.ctx()
        .accesskit_node_builder(button.id, |node| node.set_toggled((*on).into()));
    icons::name(ui, &button, name);
    if button.clicked() {
        *on = !*on;
    }
    button
}

fn steps(ui: &mut Ui, (icon, name): (&str, &str), unit: &str, choices: &[f64], snap: &mut Snap) {
    let switch = format!("{name}: switch the steps on or off");
    toggle(ui, &mut snap.on, icon, name).on_hover_text(switch);
    let text = |step: f64| {
        if unit == "\u{d7}" {
            format!("{unit}{step}")
        } else {
            format!("{step}{unit}")
        }
    };
    let list = ComboBox::from_id_salt(name)
        .width(look::of(ui.ctx()).sizes.step_width)
        .selected_text(text(snap.step));
    let shown = list.show_ui(ui, |ui| {
        for step in choices {
            ui.selectable_value(&mut snap.step, *step, text(*step));
        }
    });
    shown
        .response
        .on_hover_text(format!("{name}: how long a step is"));
}
