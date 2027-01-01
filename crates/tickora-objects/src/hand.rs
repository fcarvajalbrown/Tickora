use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_physics::Way;
use tickora_play::interact::{Prompt, TANGENT_OF_THIRTY_DEGREES, USE_REACH_CM, View, looked_at};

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

fn pick(view: &View, offers: Vec<(String, Offer)>) -> Option<(String, Prompt)> {
    let points = offers.iter().enumerate().flat_map(|(index, (_, offer))| {
        let volumes = offer.volumes.iter();
        volumes
            .flat_map(|volume| volume.points_in_view(view.eye, view.gaze))
            .map(move |at| (index, at))
    });
    let points: Vec<(usize, Location)> = points.collect();
    let (id, offer) = offers.into_iter().nth(looked_at(view, points)?)?;
    Some((id, offer.prompt))
}

fn is_used_from_near(row: &Row) -> bool {
    match &row.body {
        Body::Climb(_) | Body::Spot(_) | Body::Cart(_) | Body::Zoom(_) => false,
        Body::Loose(it) => it.grab_tuning().way_to_move(it.weight) == Way::Lift,
        _ => true,
    }
}

impl Objects {
    fn offers(
        &self,
        world: &World,
        plan: &Plan,
        counts: impl Fn(&Row) -> bool,
    ) -> Vec<(String, Offer)> {
        let placed = plan.rows.iter().filter(|row| counts(row));
        let placed =
            placed.filter_map(|row| Some((row.id.clone(), offer(self, world, plan, row)?)));
        placed.chain(self.offers_of_dropped()).collect()
    }

    fn offers_near(&self, world: &World) -> Option<(Fx, Vec<(String, Offer)>)> {
        let (shown, reach) = self.what_he_may_use_near()?;
        let plan = self.plan();
        let mut offers = self.offers(world, &plan, is_used_from_near);
        offers.retain(|(_, offer)| offer.volumes.iter().any(|it| shown.meets(it)));
        Some((reach, offers))
    }

    pub(crate) fn shows_something_to_use(&self, world: &World) -> bool {
        self.offers_near(world)
            .is_some_and(|(_, offers)| !offers.is_empty())
    }

    fn in_hand_near(&self, world: &World, seen: &Seen) -> Option<(String, Prompt)> {
        let (reach, offers) = self.offers_near(world)?;
        let view = View {
            feet: seen.eye,
            eye: seen.eye,
            gaze: seen.gaze,
            is_clear: seen.is_clear,
            reach,
            most_aside: zoom::POINTS_BESIDE_IT,
        };
        pick(&view, offers)
    }

    pub fn in_hand(&self, world: &World, seen: &Seen) -> Option<(String, Prompt)> {
        if self.zooms_in_on().is_some() && !self.has_ended() && !self.is_reading() {
            if self.in_his_hand().is_some() {
                return None;
            }
            let used = self.in_hand_near(world, seen);
            return used.or_else(|| self.step_back_prompt());
        }
        let is_busy = self.in_his_hand().is_some() || self.is_climbing();
        if self.has_ended() || self.is_reading() || is_busy {
            return None;
        }
        if self.hides_in().is_some() {
            return self.come_out_prompt();
        }
        let plan = self.plan();
        let view = View {
            feet: seen.feet,
            eye: seen.eye,
            gaze: seen.gaze,
            is_clear: seen.is_clear,
            reach: Fx::from_int(USE_REACH_CM),
            most_aside: TANGENT_OF_THIRTY_DEGREES,
        };
        pick(&view, self.offers(world, &plan, |_| true))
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
