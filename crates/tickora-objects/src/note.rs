use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::hash::StateHasher;
use tickora_play::Prompt;
use tickora_project::{Hundredths, Object};
use tickora_script::Thing;

use crate::hand::Offer;
use crate::journal;
use crate::plan::Row;
use crate::progress::ObjectProgress;
use crate::stages::Objects;
use crate::volume::Volume;

const SIDE_CM: i16 = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteState {
    pub read: bool,
    pub gone: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct NotePlan {
    volume: Volume,
    title: String,
    text: Vec<String>,
    voice: String,
    sound: String,
    stays: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub text: &'a [String],
    pub voice: &'a str,
}

impl Component for NoteState {
    const NAME: &'static str = "note";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.read);
        hasher.write_bool(self.gone);
    }

    fn fields(&self) -> Fields {
        vec![
            ("read", FieldValue::Bool(self.read)),
            ("gone", FieldValue::Bool(self.gone)),
        ]
    }
}

impl NotePlan {
    pub fn new(object: &Object, row: &Row) -> NotePlan {
        let title = row.text("title");
        NotePlan {
            volume: Volume::new(object, [Hundredths::whole(SIDE_CM); 3]),
            title: if title.is_empty() {
                row.name.clone()
            } else {
                title
            },
            text: row.texts("text"),
            voice: row.text("voice"),
            sound: row.text("sound"),
            stays: row.flag("stays"),
        }
    }

    pub fn page<'a>(&'a self, row: &'a Row) -> Page<'a> {
        Page {
            id: &row.id,
            title: &self.title,
            text: &self.text,
            voice: &self.voice,
        }
    }
}

fn is_there(world: &World, row: &Row) -> bool {
    let state = row.entity.and_then(|it| world.get::<NoteState>(it));
    state.is_some_and(|state| !state.gone)
}

pub(crate) fn offer(world: &World, row: &Row, plan: &NotePlan) -> Option<Offer> {
    is_there(world, row).then(|| Offer {
        prompt: Prompt::offer("read the letter"),
        volumes: vec![plan.volume.clone()],
    })
}

pub(crate) fn act_used(objects: &mut Objects, world: &mut World, row: &Row, plan: &NotePlan) {
    if is_there(world, row) {
        open(objects, world, row, plan, Some(Thing::Player));
    } else {
        objects.note(row, None, "cannot be used: it is gone");
    }
}

pub(crate) fn open(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    plan: &NotePlan,
    who: Option<Thing>,
) -> bool {
    if objects.has_open(&row.id) {
        return false;
    }
    close(objects, world, who.clone());
    let state = row.entity.and_then(|it| world.get_mut::<NoteState>(it));
    let Some(state) = state else {
        return false;
    };
    state.read = true;
    state.gone |= !plan.stays;
    objects.open_note(&row.id);
    journal::keep(world, &objects.file(), &row.id);
    objects.raise(row, "read", who);
    objects.sound(&plan.sound, plan.volume.middle());
    true
}

pub(crate) fn close(objects: &mut Objects, world: &World, who: Option<Thing>) -> bool {
    let Some(id) = objects.close_note() else {
        return false;
    };
    let plan = objects.plan();
    if let Some(row) = plan.row(&id).filter(|row| row.is_on(world)) {
        objects.raise(row, "closed", who);
    }
    true
}

pub(crate) fn keep(world: &World, row: &Row, done: &mut ObjectProgress) {
    let state = row.entity.and_then(|it| world.get::<NoteState>(it));
    let state = state.copied().unwrap_or_default();
    (done.read, done.gone) = (state.read, state.gone);
}

pub(crate) fn lay(world: &mut World, row: &Row, done: &ObjectProgress) {
    let state = row.entity.and_then(|it| world.get_mut::<NoteState>(it));
    if let Some(state) = state {
        (state.read, state.gone) = (done.read, done.gone);
    }
}
