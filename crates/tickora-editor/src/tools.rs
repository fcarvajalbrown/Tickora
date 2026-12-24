use egui::{Button, ComboBox, Key, Ui};

use crate::look;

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

#[derive(Clone, Copy, Debug, PartialEq)]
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
}

const PLACE_STEPS: [f64; 7] = [1.0, 5.0, 10.0, 25.0, 50.0, 100.0, 200.0];
const ANGLE_STEPS: [f64; 7] = [1.0, 5.0, 10.0, 15.0, 30.0, 45.0, 90.0];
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

    pub fn at_least_one(self, value: f64) -> f64 {
        let least = if self.on { self.step } else { 0.0 };
        self.round(value).max(least)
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

    pub fn key(self) -> Key {
        match self {
            Tool::Move => Key::W,
            Tool::Turn => Key::E,
            Tool::Size => Key::R,
        }
    }
}

impl Tools {
    pub(crate) fn show(&mut self, ui: &mut Ui) {
        for tool in Tool::ALL {
            let button = Button::selectable(self.tool == tool, tool.name());
            let about = format!("{} ({})", tool.name(), tool.key().name());
            if ui.add(button).on_hover_text(about).clicked() {
                self.tool = tool;
            }
        }
        ui.separator();
        let axes = if self.tool == Tool::Size {
            Axes::Object
        } else {
            self.axes
        };
        let (now, other, about) = match axes {
            Axes::World => (
                "World",
                Axes::Object,
                "The handles follow the axes of the world",
            ),
            Axes::Object => (
                "Object",
                Axes::World,
                "The handles follow the axes of the object",
            ),
        };
        let button = ui.add_enabled(self.tool != Tool::Size, Button::new(now));
        let button = button.on_disabled_hover_text("The size always follows the object");
        if button.on_hover_text(about).clicked() {
            self.axes = other;
        }
        ui.separator();
        steps(ui, "Move in steps", " cm", &PLACE_STEPS, &mut self.place);
        steps(ui, "Turn in steps", "\u{b0}", &ANGLE_STEPS, &mut self.angle);
        steps(ui, "Size in steps", "\u{d7}", &SCALE_STEPS, &mut self.scale);
        ui.separator();
        ui.toggle_value(&mut self.icons, "Icons")
            .on_hover_text("Show lights, areas and other objects without a model (G)");
    }
}

fn steps(ui: &mut Ui, name: &str, unit: &str, choices: &[f64], snap: &mut Snap) {
    ui.checkbox(&mut snap.on, "").on_hover_text(name);
    let text = |step: f64| {
        if unit == "\u{d7}" {
            format!("{unit}{step}")
        } else {
            format!("{step}{unit}")
        }
    };
    let list = ComboBox::from_id_salt(name)
        .width(look::STEP_WIDTH)
        .selected_text(text(snap.step));
    let shown = list.show_ui(ui, |ui| {
        for step in choices {
            ui.selectable_value(&mut snap.step, *step, text(*step));
        }
    });
    shown.response.on_hover_text(name);
}
