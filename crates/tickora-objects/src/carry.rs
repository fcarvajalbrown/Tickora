use serde::{Deserialize, Serialize};
use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_project::{Items, Kinds, Level, Meters, Value};
use tickora_script::Thing;

use crate::item::pack;
use crate::journal::Journal;
use crate::key::KeyState;
use crate::meter::MeterStates;
use crate::note;
use crate::pack::{MOST_PLACES, NotMade, Pack};
use crate::plan::Body;
use crate::stages::Objects;

const ON_SCREEN: &str = "on_screen";
const OF_NO_USE: &str = "That is of no use by itself.";
const NOT_NOW: &str = "That would change nothing now.";
const HAS_TO_STAY: &str = "You should keep this.";
const NO_ROOM_ON_THE_FLOOR: &str = "Too much lies here already.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnScreen {
    Pack,
    Journal,
    Page(u32),
}

impl OnScreen {
    pub(crate) fn hash_into(self, hasher: &mut StateHasher) {
        hasher.write_len_prefixed(ON_SCREEN.as_bytes());
        hasher.write_u32(match self {
            OnScreen::Pack => 0,
            OnScreen::Journal => 1,
            OnScreen::Page(page) => page.saturating_add(2),
        });
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    pub title: String,
    pub text: Vec<String>,
}

pub fn words_of_a_note(level: &Level, kinds: &Kinds, note: &str) -> Option<Words> {
    let mut objects = level.objects();
    let object = objects.find(|object| object.id().to_string() == note)?;
    let title = match object.get(kinds, "title") {
        Some(Value::Text(title)) if !title.is_empty() => title.clone(),
        _ if object.name.is_empty() => note.to_string(),
        _ => object.name.clone(),
    };
    let text = match object.get(kinds, "text") {
        Some(Value::Lines(lines)) => lines.clone(),
        _ => Vec::new(),
    };
    Some(Words { title, text })
}

pub(crate) fn carried(world: &World) -> Option<&Pack> {
    let packs = world.query::<Pack>().into_iter();
    packs.map(|(_, pack)| pack).next()
}

fn in_row(world: &World, row: usize) -> Option<String> {
    Some(carried(world)?.rows().get(row)?.item.clone())
}

impl Objects {
    pub fn on_screen(&self) -> Option<OnScreen> {
        self.shown()
    }

    pub fn put_on_screen(&mut self, world: &World, wanted: OnScreen) -> bool {
        if self.has_ended() || self.crossing().is_some() {
            return false;
        }
        let pages = || {
            let journals = world.query::<Journal>().into_iter();
            journals.map(|(_, journal)| journal.pages().len()).next()
        };
        let is_there = match wanted {
            OnScreen::Pack => carried(world).is_some(),
            OnScreen::Journal => pages().is_some(),
            OnScreen::Page(page) => pages().is_some_and(|count| (page as usize) < count),
        };
        if is_there {
            note::close(self, world, Some(Thing::Player));
            self.show(Some(wanted));
        }
        is_there
    }

    pub fn close_the_screen(&mut self) -> bool {
        let was_open = self.shown().is_some();
        self.show(None);
        was_open
    }

    pub fn keys_in_hand(&self, world: &World) -> Vec<String> {
        let plan = self.plan();
        let keys = plan.rows.iter().filter_map(|row| {
            let state = world.get::<KeyState>(row.entity?)?;
            let is_key = matches!(row.body, Body::Key(_)) && *state == KeyState::Carried;
            let label = row.text("label");
            is_key.then(|| {
                if label.is_empty() {
                    row.name.clone()
                } else {
                    label
                }
            })
        });
        keys.collect()
    }

    pub fn use_carried(&mut self, world: &mut World, meters: &Meters, row: usize, at: Location) {
        let items = self.items();
        let Some(name) = in_row(world, row).filter(|_| !self.has_ended()) else {
            return;
        };
        let Some(item) = items.get(&name) else {
            return;
        };
        if let Some((area, takes_it)) = self.item_wanted_near(&name) {
            self.about_an_item(&name, "is used on what is near");
            self.sound_an_item(&items, &name, at);
            if takes_it {
                self.take_away_carried(world, &name, 1);
            }
            self.close_the_screen();
            if let Some(row) = self.plan().row(&area) {
                self.raise(row, "item_used", Some(Thing::Player));
            }
            return;
        }
        if item.gives.is_empty() && item.run.is_empty() {
            self.say(OF_NO_USE);
            return;
        }
        let mut reached = Vec::new();
        let mut helps = false;
        for (_, states) in world.query_mut::<MeterStates>() {
            let known = |meter: &str| meters.iter().find(|(name, _)| *name == meter);
            helps = item.gives.iter().any(|given| {
                let state = states.get(&given.meter).zip(known(&given.meter));
                state.is_some_and(|(state, (_, meter))| state.would_change(meter, given.by))
            });
            for given in item.gives.iter().filter(|_| helps) {
                let state = states.get_mut(&given.meter).zip(known(&given.meter));
                if let Some((state, (_, meter))) = state {
                    reached.extend(state.give(meter, given.by));
                }
            }
        }
        if !helps && item.run.is_empty() {
            self.say(NOT_NOW);
            return;
        }
        self.about_an_item(&name, "is used");
        self.sound_an_item(&items, &name, at);
        if helps {
            self.take_away_carried(world, &name, 1);
        }
        if !item.run.is_empty() {
            self.close_the_screen();
            self.run_next_tick(&item.run);
        }
        self.follow_the_marks(reached);
    }

    pub fn combine_carried(
        &mut self,
        world: &mut World,
        (row, other): (usize, usize),
        at: Location,
    ) -> Option<NotMade> {
        let items = self.items();
        if self.has_ended() {
            return None;
        }
        let (one, two) = in_row(world, row).zip(in_row(world, other))?;
        let made = pack(world)?.combine(&items, &one, &two, MOST_PLACES);
        let made = match made {
            Ok(made) => made,
            Err(why) => {
                self.say(why.text());
                return Some(why);
            }
        };
        self.about_an_item(&made, "is made");
        self.sound_an_item(&items, &made, at);
        if let Some(item) = items.get(&made) {
            self.say(&format!("You have the {}", item.label));
            if !item.on_made.is_empty() {
                self.run_next_tick(&item.on_made);
            }
        }
        None
    }

    pub fn drop_carried(&mut self, world: &mut World, row: usize, at: Location) {
        let items = self.items();
        let Some(name) = in_row(world, row).filter(|_| !self.has_ended()) else {
            return;
        };
        if items.get(&name).is_some_and(|item| !item.can_drop) {
            self.say(HAS_TO_STAY);
            return;
        }
        if !self.lay_down(&name, at) {
            self.say(NO_ROOM_ON_THE_FLOOR);
            return;
        }
        self.take_away_carried(world, &name, 1);
        self.about_an_item(&name, "is dropped");
        self.sound_an_item(&items, &name, at);
    }

    pub(crate) fn sound_an_item(&mut self, items: &Items, name: &str, at: Location) {
        if let Some(item) = items.get(name) {
            self.sound(&item.sound, at);
            self.noise(at, item.loudness.to_fx() / Fx::from_int(100));
        }
    }

    pub(crate) fn count_carried(&self, world: &World, item: &str) -> Result<u32, String> {
        self.known_item(item)?;
        Ok(carried(world).map_or(0, |pack| pack.count_of(item)))
    }

    pub(crate) fn give_carried(
        &mut self,
        world: &mut World,
        item: &str,
        count: u32,
    ) -> Result<u32, String> {
        self.known_item(item)?;
        let items = self.items();
        Ok(pack(world).map_or(0, |pack| pack.take(&items, item, count, MOST_PLACES)))
    }

    pub(crate) fn take_away_carried(&self, world: &mut World, item: &str, count: u32) -> u32 {
        pack(world).map_or(0, |pack| pack.take_away(item, count))
    }

    pub(crate) fn known_item(&self, item: &str) -> Result<(), String> {
        let known = self.items().get(item).is_some();
        known
            .then_some(())
            .ok_or_else(|| format!("{item:?} is no item of this project"))
    }
}
