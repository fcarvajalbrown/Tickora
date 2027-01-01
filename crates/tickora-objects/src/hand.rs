use tickora_core::ecs::World;
use tickora_physics::Way;
use tickora_play::interact::{Prompt, View, looked_at};

use crate::plan::{Body, Plan, Row};
use crate::stages::{Objects, Seen};
use crate::volume::Volume;
use crate::{
    cart, climb, crank, door, exit, hiding, hung, item, key, lamp, lift, loose, note, oil, rope,
    saving, trigger, zoom,
};

pub(crate) struct Offer {
    pub prompt: Prompt,
    pub volumes: Vec<Volume>,
}

fn offer(objects: &Objects, world: &World, plan: &Plan, row: &Row) -> Option<Offer> {
    if !row.is_on(world) {
        return None;
    }
    match &row.body {
        Body::Trigger(trigger) => trigger::offer(trigger),
        Body::Exit(exit) => exit::offer(exit),
        Body::Door(door) => door::offer(world, plan, row, door),
        Body::Key(key) => key::offer(world, row, key),
        Body::Lamp(lamp) if objects.is_drowned(world, lamp) => None,
        Body::Lamp(lamp) => lamp::offer(world, row, lamp),
        Body::Note(note) => note::offer(world, row, note),
        Body::Item(item) => item::offer(objects, world, row, item),
        Body::Oil(oil) => oil::offer(world, row, oil),
        Body::SavePlace(place) => saving::offer(world, row, place),
        Body::Hung(hung) => hung::offer(world, row, hung),
        Body::Climb(it) => climb::offer(it),
        Body::Crank(crank) => crank::offer(world, row, crank),
        Body::Lift(lift) => lift::offer(world, row, lift),
        Body::Spot(spot) => hiding::offer(spot),
        Body::Rope(it) => rope::offer(world, row, it),
        Body::Cart(it) => cart::offer(world, row, it),
        Body::Loose(_) if objects.is_broken(&row.id) => None,
        Body::Loose(_) if !objects.may_be_taken_out(world, &row.id) => None,
        Body::Zoom(it) => zoom::offer(it),
        Body::Loose(it) => {
            let is_heavy = it.grab_tuning().way_to_move(it.weight) == Way::Drag;
            loose::offer(world, row, it, is_heavy)
        }
        Body::Sound(_)
        | Body::Animated(_)
        | Body::Creature(_)
        | Body::Checkpoint(_)
        | Body::NoGo(_)
        | Body::Node(_)
        | Body::Water(_)
        | Body::Rail
        | Body::Stick(_)
        | Body::Particles
        | Body::Other => None,
    }
}

impl Objects {
    pub fn in_hand(&self, world: &World, seen: &Seen) -> Option<(String, Prompt)> {
        if self.zooms_in_on().is_some() && !self.has_ended() && !self.is_reading() {
            return self.step_back_prompt();
        }
        let is_busy = self.in_his_hand().is_some() || self.is_climbing();
        if self.has_ended() || self.is_reading() || is_busy {
            return None;
        }
        if self.hides_in().is_some() {
            return self.come_out_prompt();
        }
        let plan = self.plan();
        let placed = plan.rows.iter();
        let placed =
            placed.filter_map(|row| Some((row.id.clone(), offer(self, world, &plan, row)?)));
        let offers: Vec<(String, Offer)> = placed.chain(self.offers_of_dropped()).collect();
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
        let (id, offer) = &offers[looked_at(&view, points)?];
        Some((id.clone(), offer.prompt.clone()))
    }

    pub fn use_looked_at(&mut self, world: &mut World, seen: &Seen) -> Option<String> {
        if self.close_the_screen() {
            return None;
        }
        let open = self.page().map(|page| page.id.to_string());
        let id = match open {
            Some(id) => id,
            None => self.in_hand(world, seen)?.0,
        };
        self.use_object(world, &id);
        Some(id)
    }
}
