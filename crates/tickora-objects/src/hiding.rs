use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::{Location, Noise};
use tickora_physics::{CharacterInput, CharacterMovement};
use tickora_play::stalker::{Heard, Quarry};
use tickora_play::{Mode, Mover, MoverTuning, Place, Prompt, StalkerTuning};
use tickora_project::{Hundredths, Object};
use tickora_script::Thing;

use crate::creature::CreatureState;
use crate::events::hash_text;
use crate::hand::Offer;
use crate::plan::{Body, Plan, Row};
use crate::stages::Objects;
use crate::volume::Volume;
use crate::waiting::ticks;
use crate::way::Around;

pub(crate) const HIDES: &str = "hides";
const COME_OUT: &str = "come out";
const TICKS_TO_GET_IN: u32 = 24;
const TICKS_OF_A_BREATH: u32 = 180;
const TURNS_IN_A_TICK: i32 = 1_000;
const HALF_TURN: i32 = 18_000;
const FRONT_CM: i32 = 60;
const REACHES_IN_CM: i32 = 60;
const TICKS_OF_A_LOOK: u32 = 45;
const TICKS_ON_THE_WAY: u32 = 1_200;
const WHOLE: u32 = 10_000;
const NOTHING_CM: i32 = -1;

#[derive(Clone, Debug)]
pub(crate) struct SpotPlan {
    volume: Volume,
    eyes: Location,
    facing: i32,
    looks_around: i32,
    looks_up: i32,
    lets_out: Fx,
    breath: Fx,
    looked_into: u32,
    looked_into_within: Fx,
    seen_within: u32,
    prompt: String,
    enter_sound: String,
    leave_sound: String,
    loudness: Fx,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Hidden {
    spot: String,
    ticks: u32,
    share_in: u32,
    comes_out: bool,
    has_let_go_of_the_keys: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeekerState {
    pub ticks_since_he_was_seen: u32,
    pub knows_where_he_hides: bool,
    pub looks_into: Option<String>,
    pub ticks_on_the_way: u32,
    pub ticks_looked: u32,
}

pub(crate) struct Sought<'a> {
    hides_in: Option<(&'a Row, &'a SpotPlan)>,
    looks_into: Option<(&'a Row, &'a SpotPlan)>,
    pub tuning: StalkerTuning,
    pub quarry: Quarry,
    pub noises: Cow<'a, [Noise]>,
}

pub(crate) struct Moment<'a> {
    pub row: &'a Row,
    pub before: Mode,
    pub creature: &'a mut CreatureState,
}

impl Default for SeekerState {
    fn default() -> SeekerState {
        SeekerState {
            ticks_since_he_was_seen: u32::MAX,
            knows_where_he_hides: false,
            looks_into: None,
            ticks_on_the_way: 0,
            ticks_looked: 0,
        }
    }
}

impl Component for SeekerState {
    const NAME: &'static str = "seeks_who_hides";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.ticks_since_he_was_seen);
        hasher.write_bool(self.knows_where_he_hides);
        hasher.write_bool(self.looks_into.is_some());
        if let Some(spot) = &self.looks_into {
            hash_text(hasher, spot);
        }
        hasher.write_u32(self.ticks_on_the_way);
        hasher.write_u32(self.ticks_looked);
    }

    fn fields(&self) -> Fields {
        let looks_into = self.looks_into.clone().unwrap_or_default();
        vec![
            (
                "ticks_since_he_was_seen",
                FieldValue::Int(self.ticks_since_he_was_seen.into()),
            ),
            (
                "knows_where_he_hides",
                FieldValue::Bool(self.knows_where_he_hides),
            ),
            ("looks_into", FieldValue::Text(looks_into)),
        ]
    }
}

impl Hidden {
    fn new(row: &Row) -> Hidden {
        Hidden {
            spot: row.id.clone(),
            ticks: 0,
            share_in: 0,
            comes_out: false,
            has_let_go_of_the_keys: false,
        }
    }

    fn is_out_of_sight(&self) -> bool {
        self.share_in == TICKS_TO_GET_IN && !self.comes_out
    }

    pub fn hash_into(&self, hasher: &mut StateHasher) {
        hash_text(hasher, HIDES);
        hash_text(hasher, &self.spot);
        hasher.write_u32(self.ticks);
        hasher.write_u32(self.share_in);
        hasher.write_bool(self.comes_out);
        hasher.write_bool(self.has_let_go_of_the_keys);
    }
}

impl SpotPlan {
    pub fn new(object: &Object, row: &Row) -> SpotPlan {
        let [ahead, aside, up] = row.vector("eyes").map(Hundredths::to_fx);
        let hundredths = |name: &str| row.number(name).count() as i32;
        SpotPlan {
            volume: Volume::new(object, row.size()),
            eyes: Location::new(ahead, aside, up),
            facing: object.turn[1].count() as i32,
            looks_around: hundredths("looks_around"),
            looks_up: hundredths("looks_up"),
            lets_out: row.share("lets_out"),
            breath: row.share("breath"),
            looked_into: hundredths("looked_into").unsigned_abs(),
            looked_into_within: row.number("looked_into_within").to_fx(),
            seen_within: ticks(row.number("seen_within")),
            prompt: row.text("prompt"),
            enter_sound: row.text("enter_sound"),
            leave_sound: row.text("leave_sound"),
            loudness: row.share("loudness"),
        }
    }

    fn front(&self) -> Location {
        self.volume.before_its_foot(Fx::from_int(FRONT_CM))
    }
}

fn spot<'a>(plan: &'a Plan, id: &str) -> Option<(&'a Row, &'a SpotPlan)> {
    let row = plan.row(id)?;
    match &row.body {
        Body::Spot(spot) => Some((row, spot)),
        _ => None,
    }
}

pub(crate) fn has_spots(rows: &[Row]) -> bool {
    rows.iter().any(|row| matches!(row.body, Body::Spot(_)))
}

pub(crate) fn is_a_spot(plan: &Plan, hidden: &Hidden) -> bool {
    spot(plan, &hidden.spot).is_some()
}

pub(crate) fn offer(plan: &SpotPlan) -> Option<Offer> {
    Some(Offer {
        prompt: Prompt::offer(plan.prompt.clone()),
        volumes: vec![plan.volume.clone()],
    })
}

pub(crate) fn act_used(objects: &mut Objects, row: &Row, plan: &SpotPlan) {
    if objects.hidden().is_some() {
        come_out(objects);
        return;
    }
    *objects.hidden_mut() = Some(Hidden::new(row));
    objects.raise(row, "entered", Some(Thing::Player));
    make_a_noise(objects, plan, &plan.enter_sound);
}

pub(crate) fn act(objects: &mut Objects, row: &Row) -> bool {
    objects.hides_in() == Some(row.id.as_str()) && come_out(objects)
}

fn make_a_noise(objects: &mut Objects, plan: &SpotPlan, sound: &str) {
    let front = plan.front();
    objects.noise_by(Some(&Thing::Player), front, plan.loudness);
    objects.sound(sound, front);
}

fn come_out(objects: &mut Objects) -> bool {
    let plan = objects.plan();
    let Some(hidden) = objects.hidden_mut().as_mut().filter(|it| !it.comes_out) else {
        return false;
    };
    hidden.comes_out = true;
    if let Some((row, spot)) = spot(&plan, &hidden.spot) {
        objects.raise(row, "left", Some(Thing::Player));
        make_a_noise(objects, spot, &spot.leave_sound);
    }
    true
}

fn pull_out(objects: &mut Objects, (row, spot): (&Row, &SpotPlan), creature: &Row) {
    *objects.hidden_mut() = None;
    let creature = Thing::Object(creature.id.clone());
    objects.raise(row, "pulled_out", Some(creature));
    objects.sound(&spot.leave_sound, spot.front());
}

fn nearer(turn: i32, most: i32) -> i32 {
    let beyond = turn - turn.clamp(-most, most);
    (-beyond).clamp(-TURNS_IN_A_TICK, TURNS_IN_A_TICK)
}

impl Objects {
    pub fn hides_in(&self) -> Option<&str> {
        self.hidden().map(|hidden| hidden.spot.as_str())
    }

    pub fn is_out_of_sight(&self) -> bool {
        self.hidden().is_some_and(Hidden::is_out_of_sight)
    }

    pub fn eye_of_the_player(&self, standing: Location) -> Location {
        if let Some(near) = self.eye_near(standing) {
            return near;
        }
        let plan = self.plan();
        let hidden = self.hidden();
        let spot = hidden.and_then(|hidden| Some((hidden, spot(&plan, &hidden.spot)?.1)));
        let Some((hidden, spot)) = spot else {
            return standing;
        };
        let inside = spot.volume.point(spot.eyes);
        let share = Fx::from_ratio(hidden.share_in.into(), TICKS_TO_GET_IN.into());
        let between = |from: Fx, to: Fx| from + (to - from) * share;
        Location::new(
            between(standing.x, inside.x),
            between(standing.y, inside.y),
            between(standing.z, inside.z),
        )
    }

    pub fn turn_to_where_he_looks_out(&self, tuning: &MoverTuning, mover: &mut Mover) {
        if self.turn_to_what_is_near(tuning, mover) {
            return;
        }
        let plan = self.plan();
        let hidden = self.hidden().filter(|hidden| !hidden.comes_out);
        let Some((_, spot)) = hidden.and_then(|hidden| spot(&plan, &hidden.spot)) else {
            return;
        };
        let aside = (mover.yaw - spot.facing + HALF_TURN).rem_euclid(HALF_TURN * 2) - HALF_TURN;
        let yaw = nearer(aside, spot.looks_around);
        let pitch = nearer(mover.pitch, spot.looks_up);
        mover.turn(tuning, yaw, pitch);
    }

    pub(crate) fn come_out_prompt(&self) -> Option<(String, Prompt)> {
        let hidden = self.hidden().filter(|hidden| !hidden.comes_out)?;
        Some((hidden.spot.clone(), Prompt::offer(COME_OUT)))
    }

    pub(crate) fn stays_hidden(
        &mut self,
        world: &World,
        movement: &mut CharacterMovement,
        input: &CharacterInput,
    ) -> bool {
        let plan = self.plan();
        let Some(hidden) = self.hidden_mut() else {
            return false;
        };
        movement.velocity = Location::default();
        hidden.ticks = hidden.ticks.saturating_add(1);
        if hidden.comes_out {
            hidden.share_in = hidden.share_in.saturating_sub(1);
            if hidden.share_in == 0 {
                *self.hidden_mut() = None;
            }
            return true;
        }
        hidden.share_in = (hidden.share_in + 1).min(TICKS_TO_GET_IN);
        let wants_to_walk = input.forward != 0 || input.right != 0 || input.lean.is_some();
        let walks_out = wants_to_walk && hidden.has_let_go_of_the_keys;
        hidden.has_let_go_of_the_keys |= !wants_to_walk;
        let is_on = plan.row(&hidden.spot).is_some_and(|row| row.is_on(world));
        if walks_out || !is_on {
            come_out(self);
        }
        true
    }

    fn let_out(&self, spot: &SpotPlan, noises: &[Noise]) -> Vec<Noise> {
        let front = spot.front();
        let muffled = noises.iter().map(|noise| Noise {
            location: front,
            loudness: noise.loudness * spot.lets_out,
            ..*noise
        });
        let breath = self.breathes().then(|| Noise::new(front, spot.breath));
        muffled.chain(breath).collect()
    }

    pub(crate) fn noises_of_the_player<'a>(
        &self,
        plan: &Plan,
        noises: &'a [Noise],
    ) -> Cow<'a, [Noise]> {
        let hides_in = self.hides_in().filter(|_| self.is_out_of_sight());
        match hides_in.and_then(|id| spot(plan, id)) {
            Some((_, spot)) => Cow::Owned(self.let_out(spot, noises)),
            None => Cow::Borrowed(noises),
        }
    }

    fn breathes(&self) -> bool {
        self.hidden()
            .is_some_and(|hidden| hidden.ticks.is_multiple_of(TICKS_OF_A_BREATH))
    }
}

impl<'a> Sought<'a> {
    pub fn new(
        objects: &Objects,
        plan: &'a Plan,
        seeker: Option<&SeekerState>,
        tuning: StalkerTuning,
        quarry: Quarry,
        noises: &'a [Noise],
    ) -> Sought<'a> {
        let hides_in = objects.hides_in().filter(|_| objects.is_out_of_sight());
        let looks_into = seeker.and_then(|seeker| seeker.looks_into.as_deref());
        let mut sought = Sought {
            hides_in: hides_in.and_then(|id| spot(plan, id)),
            looks_into: looks_into.and_then(|id| spot(plan, id)),
            tuning,
            quarry,
            noises: Cow::Borrowed(noises),
        };
        let Some((_, spot)) = sought.hides_in else {
            return sought;
        };
        let front = spot.front();
        sought.quarry.at = front;
        sought.tuning.catch_cm = NOTHING_CM;
        if !quarry.lit {
            sought.tuning.sight_lit_cm = NOTHING_CM;
            sought.tuning.sight_dark_cm = NOTHING_CM;
        }
        sought.noises = Cow::Owned(objects.let_out(spot, noises));
        sought
    }

    pub fn is_hidden(&self) -> bool {
        self.hides_in.is_some()
    }

    fn goal(&self, seeker: &SeekerState) -> Option<(&'a Row, &'a SpotPlan)> {
        let hides_in = self.hides_in.filter(|_| seeker.knows_where_he_hides);
        hides_in.or(self.looks_into)
    }

    fn is_before(around: &Around, at: Location, front: Location) -> bool {
        around.away(at, front) <= Fx::from_int(REACHES_IN_CM)
            || around.tile_of(at) == around.tile_of(front)
    }

    pub fn what_calls_it(
        &self,
        seeker: &mut SeekerState,
        creature: &CreatureState,
        around: &Around,
        heard: Option<Heard>,
    ) -> Option<Heard> {
        if let Some((_, spot)) = self.hides_in {
            let is_heard = heard.is_some_and(|heard| heard.at == spot.front());
            let was_seen = creature.stalker.mode == Mode::Hunt
                && seeker.ticks_since_he_was_seen <= spot.seen_within;
            seeker.knows_where_he_hides |= is_heard || was_seen;
        } else {
            seeker.knows_where_he_hides = false;
        }
        let Some((_, goal)) = self.goal(seeker) else {
            return heard;
        };
        let front = goal.front();
        let calls = !Self::is_before(around, creature.at, front);
        let called = calls.then_some(Heard {
            at: front,
            loudness: Fx::ONE,
        });
        if seeker.knows_where_he_hides {
            called
        } else {
            heard.or(called)
        }
    }

    pub fn looks(
        &self,
        objects: &mut Objects,
        (plan, world): (&Plan, &World),
        seeker: &mut SeekerState,
        around: &Around,
        moment: Moment,
    ) -> bool {
        let Moment {
            row,
            before,
            creature,
        } = moment;
        let mode = creature.stalker.mode;
        let sees_him = creature.stalker.sees_quarry;
        if sees_him && self.hides_in.is_some() {
            seeker.knows_where_he_hides = true;
        }
        seeker.ticks_since_he_was_seen = if sees_him && self.hides_in.is_none() {
            0
        } else {
            seeker.ticks_since_he_was_seen.saturating_add(1)
        };
        let Some((spot_row, spot)) = self.goal(seeker) else {
            if before == Mode::Hunt && mode != Mode::Hunt {
                seeker.looks_into = chosen(plan, world, around, creature);
                (seeker.ticks_on_the_way, seeker.ticks_looked) = (0, 0);
            }
            return false;
        };
        if sees_him && self.hides_in.is_none() {
            seeker.looks_into = None;
            return false;
        }
        if !Self::is_before(around, creature.at, spot.front()) {
            seeker.ticks_on_the_way += 1;
            let is_reached = around.reached_from(around.tile_of(creature.at));
            let is_shut_off = !is_reached(around.tile_of(spot.front()));
            if is_shut_off || seeker.ticks_on_the_way > TICKS_ON_THE_WAY {
                seeker.looks_into = None;
                seeker.ticks_on_the_way = 0;
            }
            return false;
        }
        seeker.ticks_looked += 1;
        if !seeker.knows_where_he_hides && seeker.ticks_looked < TICKS_OF_A_LOOK {
            return false;
        }
        (seeker.ticks_on_the_way, seeker.ticks_looked) = (0, 0);
        seeker.looks_into = None;
        let creature = Some(Thing::Object(row.id.clone()));
        objects.raise(spot_row, "looked_into", creature);
        let is_here = self.hides_in.is_some_and(|(it, _)| it.id == spot_row.id);
        if is_here {
            pull_out(objects, (spot_row, spot), row);
        }
        is_here
    }
}

fn chosen(
    plan: &Plan,
    world: &World,
    around: &Around,
    creature: &mut CreatureState,
) -> Option<String> {
    let is_reached = around.reached_from(around.tile_of(creature.at));
    let spots = plan.rows.iter().filter_map(|row| match &row.body {
        Body::Spot(spot) if row.is_on(world) => Some((row, spot)),
        _ => None,
    });
    let near = spots.filter_map(|(row, spot)| {
        let away = around.away(creature.at, spot.front());
        let is_near = away <= spot.looked_into_within;
        let is_near = is_near && is_reached(around.tile_of(spot.front()));
        is_near.then_some((away, row.id.as_str(), spot.looked_into))
    });
    let mut near: Vec<(Fx, &str, u32)> = near.collect();
    near.sort_unstable();
    let rng = &mut creature.rng;
    let found = near.into_iter().find(|(_, _, chance)| {
        let dice = rng.below(WHOLE);
        dice < *chance
    });
    found.map(|(_, id, _)| id.to_string())
}
