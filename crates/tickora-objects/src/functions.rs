use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use tickora_core::debugging::Watched;
use tickora_core::path::AssetPath;
use tickora_project::{Project, is_shared};
use tickora_script::rhai::Dynamic;
use tickora_script::{Handed, Hands, Language, Thing, add_words, scripts_of};

use crate::stages::{Functions, Room};
use crate::waiting::Call;

pub struct Scripts {
    language: Language,
    room: Rc<RefCell<Room>>,
    shared: BTreeSet<String>,
}

impl Scripts {
    pub fn be_watched(&mut self, by: Option<&Watched>) {
        self.language.be_watched(by);
    }

    pub fn names(&self) -> Vec<String> {
        self.language.names()
    }

    pub fn read(project: &Project, level: &AssetPath) -> Scripts {
        let room = Rc::new(RefCell::new(Room::default()));
        let mut language = Language::new(|engine| add_words(engine, project.kinds(), &room));
        let hands: Rc<RefCell<dyn Hands>> = room.clone();
        language.give_hands(hands);
        let mut known = BTreeSet::new();
        let mut twice = BTreeSet::new();
        let mut shared = BTreeSet::new();
        for (file, text) in scripts_of(project, level) {
            for name in language.read(file, text).unwrap_or_default() {
                if is_shared(file) {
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

impl Scripts {
    fn run_with(
        &mut self,
        (name, at): (&str, Option<&str>),
        values: Handed,
        room: &mut Room,
        (me, who): (&Thing, Option<&Thing>),
    ) -> Result<(), String> {
        let who = who.map_or(Dynamic::UNIT, |who| Dynamic::from(who.clone()));
        let me = Dynamic::from(me.clone());
        std::mem::swap(room, &mut *self.room.borrow_mut());
        let result = self.language.go_on(name, at, values, (me, who));
        std::mem::swap(room, &mut *self.room.borrow_mut());
        result.map(drop).map_err(|mistake| mistake.to_string())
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
        self.run_from(name, None, room, me, who)
    }

    fn run_from(
        &mut self,
        name: &str,
        at: Option<&str>,
        room: &mut Room,
        me: &Thing,
        who: Option<&Thing>,
    ) -> Result<(), String> {
        self.run_with((name, at), Handed::new(), room, (me, who))
    }

    fn go_on(&mut self, call: &Call, room: &mut Room) -> Result<(), String> {
        let place = (call.function.as_str(), call.at.as_deref());
        let whom = (&call.me, call.who.as_ref());
        self.run_with(place, call.values.clone(), room, whom)
    }
}
