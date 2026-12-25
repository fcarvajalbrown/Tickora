use tickora_core::ecs::World;
use tickora_play::interact::{Prompt, View, looked_at};

use crate::plan::{Body, Plan, Row};
use crate::stages::{Objects, Seen};
use crate::volume::Volume;
use crate::{door, exit, key, trigger};

pub(crate) struct Offer {
    pub prompt: Prompt,
    pub volumes: Vec<Volume>,
}

fn offer(world: &World, plan: &Plan, row: &Row) -> Option<Offer> {
    if !row.is_on(world) {
        return None;
    }
    match &row.body {
        Body::Trigger(trigger) => trigger::offer(trigger),
        Body::Exit(exit) => exit::offer(exit),
        Body::Door(door) => door::offer(world, plan, row, door),
        Body::Key(key) => key::offer(world, row, key),
        Body::Lamp | Body::Other => None,
    }
}

impl Objects {
    pub fn in_hand(&self, world: &World, seen: &Seen) -> Option<(String, Prompt)> {
        if self.has_ended() {
            return None;
        }
        let plan = self.plan();
        let offers: Vec<(&Row, Offer)> = plan
            .rows
            .iter()
            .filter_map(|row| Some((row, offer(world, &plan, row)?)))
            .collect();
        let (eye, gaze) = (seen.eye, seen.gaze);
        let points = offers.iter().enumerate().flat_map(|(index, (_, offer))| {
            let volumes = offer.volumes.iter();
            volumes
                .flat_map(move |volume| volume.points_in_view(eye, gaze))
                .map(move |at| (index, at))
        });
        let view = View {
            feet: seen.feet,
            eye,
            gaze,
            is_clear: seen.is_clear,
        };
        let (row, offer) = &offers[looked_at(&view, points)?];
        Some((row.id.clone(), offer.prompt.clone()))
    }

    pub fn use_looked_at(&mut self, world: &mut World, seen: &Seen) -> Option<String> {
        let (id, _) = self.in_hand(world, seen)?;
        self.use_object(world, &id);
        Some(id)
    }
}
