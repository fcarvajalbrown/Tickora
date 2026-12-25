use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use tickora_core::path::AssetPath;
use tickora_project::{Project, SCRIPT_FOLDER};
use tickora_script::rhai::Dynamic;
use tickora_script::{Language, Thing, add_words, scripts_of};

use crate::stages::{Functions, Room};

pub struct Scripts {
    language: Language,
    room: Rc<RefCell<Room>>,
    shared: BTreeSet<String>,
}

impl Scripts {
    pub fn read(project: &Project, level: &AssetPath) -> Scripts {
        let room = Rc::new(RefCell::new(Room::default()));
        let mut language = Language::new(|engine| add_words(engine, project.kinds(), &room));
        let mut known = BTreeSet::new();
        let mut twice = BTreeSet::new();
        let mut shared = BTreeSet::new();
        for (file, text) in scripts_of(project, level) {
            for name in language.read(file, text).unwrap_or_default() {
                if file.starts_with(SCRIPT_FOLDER) {
                    shared.insert(name.clone());
                }
                if !known.insert(name.clone()) {
                    twice.insert(name);
                }
            }
        }
        for name in twice {
            language.forget(&name);
        }
        Scripts {
            language,
            room,
            shared,
        }
    }
}

impl Functions for Scripts {
    fn begin_tick(&mut self) {
        self.language.begin_tick();
    }

    fn has_room_in_tick(&self) -> bool {
        self.language.has_room_in_tick()
    }

    fn knows(&self, name: &str, for_a_kind: bool) -> bool {
        self.language.knows(name) && (!for_a_kind || self.shared.contains(name))
    }

    fn run(
        &mut self,
        name: &str,
        room: &mut Room,
        me: &Thing,
        who: Option<&Thing>,
    ) -> Result<(), String> {
        let who = who.map_or(Dynamic::UNIT, |who| Dynamic::from(who.clone()));
        std::mem::swap(room, &mut *self.room.borrow_mut());
        let result = self.language.run(name, Dynamic::from(me.clone()), who);
        std::mem::swap(room, &mut *self.room.borrow_mut());
        result.map(drop).map_err(|mistake| mistake.to_string())
    }
}
