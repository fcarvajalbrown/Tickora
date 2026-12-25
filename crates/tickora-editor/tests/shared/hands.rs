use std::path::Path;
use std::sync::LazyLock;

use egui::{
    Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, Rect, TouchPhase, Vec2,
    ViewportCommand, ViewportOutput, vec2,
};
use tickora_editor::app::EditorApp;
use tickora_editor::fields::Target;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::picture::Screenless;
use tickora_editor::settings::SettingsFile;
use tickora_editor::sight::Sight;
use tickora_project::{Object, ObjectId};
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::{AdapterChoice, GraphicsDevice, PerspectiveCamera, Rotator};

pub static GRAPHICS: LazyLock<GraphicsDevice> =
    LazyLock::new(|| GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap());

pub struct Hands {
    pub editor: Screenless,
    pub last: ViewportOutput,
    pub held: Modifiers,
}

pub fn target(id: &str) -> Target {
    Target::Object(ObjectId::new(id).unwrap())
}

impl Hands {
    pub fn with(project: Option<&Path>, settings: SettingsFile, size: (u32, u32)) -> Hands {
        let project = project.map(|folder| OpenProject::open(folder).unwrap());
        let editor = Screenless::new(&GRAPHICS, LayoutFile::none(), project, size).unwrap();
        let mut editor = editor.with_settings(settings);
        let turn = Rotator::new(-16.0, -39.0, 0.0);
        let camera = PerspectiveCamera::new([-420.0, 330.0, 230.0], turn, DEFAULT_FOV).unwrap();
        editor.app_mut().view_mut().stand_at(camera);
        let last = editor.frame(Vec::new());
        let mut hands = Hands {
            editor,
            last,
            held: Modifiers::NONE,
        };
        hands.idle(4);
        hands
    }

    pub fn app(&self) -> &EditorApp {
        self.editor.app()
    }

    pub fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.does(Vec::new());
        }
    }

    pub fn does(&mut self, mut events: Vec<Event>) -> Vec<ViewportCommand> {
        events.insert(0, Event::ModifiersChanged(self.held));
        self.last = self.editor.frame(events);
        self.last.commands.clone()
    }

    pub fn moves(&mut self, to: Pos2) {
        self.does(vec![Event::PointerMoved(to)]);
    }

    pub fn button(&mut self, pos: Pos2, button: PointerButton, pressed: bool) {
        self.does(vec![Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: self.held,
        }]);
    }

    pub fn click_with(&mut self, at: Pos2, button: PointerButton) {
        self.moves(at);
        self.button(at, button, true);
        self.button(at, button, false);
        self.idle(4);
    }

    pub fn click(&mut self, at: Pos2) {
        self.click_with(at, PointerButton::Primary);
    }

    pub fn right_click(&mut self, at: Pos2) {
        self.click_with(at, PointerButton::Secondary);
    }

    pub fn double_click(&mut self, at: Pos2) {
        self.moves(at);
        let press = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.does(vec![press(true), press(false)]);
        self.does(vec![press(true), press(false)]);
        self.idle(4);
    }

    pub fn drag(&mut self, buttons: &[PointerButton], from: Pos2, by: Vec2) {
        self.moves(from);
        for button in buttons {
            self.button(from, *button, true);
        }
        for part in 1..=4 {
            self.moves(from + by * (part as f32 / 4.0));
        }
        for button in buttons {
            self.button(from + by, *button, false);
        }
        self.idle(4);
    }

    pub fn wheel(&mut self, notches: f32) {
        self.does(vec![Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(0.0, notches),
            phase: TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: self.held,
        }]);
        self.idle(20);
    }

    pub fn key(&mut self, modifiers: Modifiers, key: Key) {
        self.held = modifiers;
        for pressed in [true, false] {
            self.does(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
        self.held = Modifiers::NONE;
        self.idle(4);
    }

    pub fn writes(&mut self, text: &str) {
        self.does(vec![Event::Text(text.to_string())]);
        self.idle(1);
    }

    pub fn camera(&self) -> PerspectiveCamera {
        self.app().view().camera().unwrap()
    }

    pub fn sight(&self) -> Sight {
        self.app().view().sight().unwrap()
    }

    pub fn at(&self, place: [f64; 3]) -> Pos2 {
        self.sight().point(place).unwrap()
    }

    pub fn selected(&self) -> Option<Target> {
        self.app().selected().cloned()
    }

    pub fn objects(&self) -> Vec<Object> {
        let level = self.app().project().unwrap().level().unwrap();
        level.objects().cloned().collect()
    }

    pub fn object(&self, id: &str) -> Object {
        let mut objects = self.objects().into_iter();
        objects.find(|object| object.id().as_str() == id).unwrap()
    }

    pub fn steps(&self) -> Vec<String> {
        let done = self.app().project().unwrap().project().done();
        done.map(|step| step.name().to_string()).collect()
    }

    pub fn all_texts(&self) -> Vec<String> {
        let texts = self.editor.texts().into_iter();
        texts.map(|shown| shown.text).collect()
    }

    pub fn shows(&self, text: &str) -> bool {
        self.all_texts().iter().any(|shown| shown == text)
    }

    pub fn find(&self, text: &str) -> Rect {
        let texts = self.editor.texts();
        let found = texts.iter().rev().find(|shown| shown.text == text);
        found
            .unwrap_or_else(|| panic!("no {text:?} in {:?}", self.all_texts()))
            .place
    }

    pub fn row(&self, text: &str) -> Rect {
        let side = self.app().view().place().map_or(0.0, |view| view.right());
        let texts = self.editor.texts().into_iter();
        let rows = texts.filter(|shown| shown.text == text && shown.place.left() > side);
        let rows = rows.map(|shown| shown.place);
        rows.min_by(|one, other| one.top().total_cmp(&other.top()))
            .unwrap_or_else(|| panic!("no line {text:?} in {:?}", self.all_texts()))
    }

    pub fn keep_picture(&self, name: &str) {
        if let Some(folder) = std::env::var_os("TICKORA_EDITOR_PICTURES") {
            let picture = self.editor.picture().unwrap();
            let file = Path::new(&folder).join(name).with_extension("png");
            std::fs::write(file, picture.to_png().unwrap()).unwrap();
        }
    }

    pub fn choose(&mut self, words: &[&str]) {
        for word in words {
            let at = self.find(word).center();
            self.click(at);
        }
    }
}
