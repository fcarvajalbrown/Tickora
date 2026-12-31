use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, Entity, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::{
    Axes, BodySetup, Channel, Mobility, PhysicsError, PhysicsWorld, Placed, Placement, QueryParams,
    Rotation, Shape, Struck,
};
use tickora_play::Prompt;
use tickora_play::mover::distance;
use tickora_project::Object;
use tickora_script::Thing;

use crate::events::{hash_thing, name_of};
use crate::hand::Offer;
use crate::hung::{self, HungPlan, HungState};
use crate::key::KeyPlan;
use crate::plan::{Body, Plan, Row};
use crate::progress::{ObjectProgress, changed};
use crate::stages::Objects;
use crate::volume::Volume;
use crate::waiting::ticks;
use crate::way::Person;
use crate::{carry, crank, key};

const THICKNESS_CM: i32 = 6;
const WIDE_ENOUGH: Fx = Fx::from_raw(Fx::ONE.raw() / 20 * 17);
const DEGREES_IN_A_RADIAN: Fx = Fx::from_int(57);
const LARGEST_TURN_AT_ONCE: Fx = Fx::from_int(2);
const TOUCHING: Fx = Fx::from_raw(Fx::ONE.raw() / 2);
const TICKS_BETWEEN_LOCKED_SOUNDS: u32 = 30;
const TICKS_BETWEEN_BLOWS: u32 = 60;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoorState {
    pub locked: bool,
    pub opening: bool,
    pub swing: u32,
    pub waits: bool,
    pub ticks_struck: u32,
    pub broken: bool,
    pub ticks_until_locked_sound: u32,
    pub shut_by: Option<Thing>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Passage {
    Free,
    Opens,
    Breaks,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ForCreatures {
    Opens,
    Breaks,
    Stops,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    pub feet: Location,
    pub radius: Fx,
    pub height: Fx,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DoorPlan {
    at: Location,
    yaw: Fx,
    half_width: Fx,
    leaf_half: Location,
    sides: &'static [i32],
    opens_to: Fx,
    swing_ticks: u32,
    by_hand: bool,
    for_creatures: ForCreatures,
    key: String,
    opens_with: String,
    takes_it: bool,
    locked_text: String,
    loudness: Fx,
    open_sound: String,
    shut_sound: String,
    locked_sound: String,
    unlock_sound: String,
    break_sound: String,
    holds_for: u32,
    pub hung: Option<Box<HungPlan>>,
    driven_by: Option<String>,
}

enum Unlocker<'a> {
    Key(&'a Row, &'a KeyPlan),
    CarriedItem,
}

struct Leaf {
    middle: Location,
    yaw: Fx,
    axes: Axes,
    half: Location,
}

impl Component for DoorState {
    const NAME: &'static str = "placed_door";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.locked);
        hasher.write_bool(self.opening);
        hasher.write_u32(self.swing);
        hasher.write_bool(self.waits);
        hasher.write_u32(self.ticks_struck);
        hasher.write_bool(self.broken);
        hasher.write_u32(self.ticks_until_locked_sound);
        hash_thing(hasher, self.shut_by.as_ref());
    }

    fn fields(&self) -> Fields {
        vec![
            ("locked", FieldValue::Bool(self.locked)),
            ("opening", FieldValue::Bool(self.opening)),
            ("swing", FieldValue::Int(self.swing.into())),
            ("waits", FieldValue::Bool(self.waits)),
            ("ticks_struck", FieldValue::Int(self.ticks_struck.into())),
            ("broken", FieldValue::Bool(self.broken)),
            (
                "ticks_until_locked_sound",
                FieldValue::Int(self.ticks_until_locked_sound.into()),
            ),
            (
                "shut_by",
                FieldValue::Text(self.shut_by.as_ref().map(name_of).unwrap_or_default()),
            ),
        ]
    }
}

impl DoorState {
    pub fn is_open(&self) -> bool {
        self.opening || self.swing > 0
    }

    fn is_locked_shut(&self) -> bool {
        self.locked && !self.is_open()
    }

    pub(crate) fn answer(&self, reading: &str) -> bool {
        match reading {
            "is_open" => self.is_open(),
            "is_locked" => self.locked,
            _ => self.broken,
        }
    }
}

impl Leaf {
    fn shape(&self, thinner_by: Fx) -> Shape {
        Shape::Box {
            half: Location::new(
                self.half.x - thinner_by,
                self.half.y - thinner_by,
                self.half.z - thinner_by,
            ),
        }
    }

    fn placement(&self, from: Location) -> Placement {
        Placement {
            at: Location::new(
                self.middle.x - from.x,
                self.middle.y - from.y,
                self.middle.z - from.z,
            ),
            turn: Rotation::from_degrees(Fx::ZERO, self.yaw, Fx::ZERO),
        }
    }

    fn squared_gap(&self, one: &Standing) -> Fx {
        let x = one.feet.x - self.middle.x;
        let y = one.feet.y - self.middle.y;
        let beyond = |axis: Location, half: Fx| {
            let along = x * axis.x + y * axis.y;
            (along.abs() - half).max(Fx::ZERO)
        };
        let across = beyond(self.axes.forward, self.half.x);
        let along = beyond(self.axes.right, self.half.y);
        across * across + along * along
    }

    fn meets(&self, one: &Standing) -> bool {
        let low = self.middle.z - self.half.z;
        let high = self.middle.z + self.half.z;
        if one.feet.z >= high || one.feet.z + one.height <= low {
            return false;
        }
        let radius = one.radius - TOUCHING;
        self.squared_gap(one) < radius * radius
    }

    fn turns_into(&self, before: &Leaf, one: &Standing) -> bool {
        let gap = self.squared_gap(one);
        self.meets(one) && (gap == Fx::ZERO || gap < before.squared_gap(one))
    }

    fn meets_a_loose_thing(
        &self,
        physics: &PhysicsWorld,
        door: Entity,
    ) -> Result<bool, PhysicsError> {
        let ignore = [door];
        let params = QueryParams {
            channel: Channel::Bodies,
            ignore: &ignore,
        };
        let place = self.placement(Location::default());
        let struck = physics.overlap(&self.shape(TOUCHING), place, &params)?;
        Ok(struck.iter().any(|it| match it {
            Struck::Level => false,
            Struck::Body(body) => physics
                .setup(*body)
                .is_some_and(|setup| setup.mobility == Mobility::Dynamic),
        }))
    }
}

impl DoorPlan {
    pub fn new(object: &Object, row: &Row) -> DoorPlan {
        let two = Fx::from_int(2);
        let sides: &[i32] = match row.text("leaves").as_str() {
            "right" => &[1],
            "both" => &[-1, 1],
            _ => &[-1],
        };
        let width = row.number("width").to_fx();
        let leaf_width = width / Fx::from_int(sides.len() as i32);
        let opens_by = row.text("opens_by");
        let leaf_half = Location::new(
            Fx::from_int(THICKNESS_CM) / two,
            leaf_width / two,
            row.number("height").to_fx() / two,
        );
        let hung = match sides {
            [side] if opens_by == "drag" => Some(Box::new(HungPlan::door(row, leaf_half, *side))),
            _ => None,
        };
        DoorPlan {
            hung,
            driven_by: None,
            at: Volume::place_of(object),
            yaw: object.turn[1].to_fx(),
            half_width: width / two,
            leaf_half,
            sides,
            opens_to: row.number("opens_to").to_fx(),
            swing_ticks: ticks(row.number("swing_time")).max(1),
            by_hand: opens_by != "events",
            for_creatures: match row.text("creature").as_str() {
                "breaks" => ForCreatures::Breaks,
                "stops" => ForCreatures::Stops,
                _ => ForCreatures::Opens,
            },
            key: row.text("key"),
            opens_with: row.text("opens_with"),
            takes_it: row.flag("takes_it"),
            locked_text: row.text("locked_text"),
            loudness: row.share("loudness"),
            open_sound: row.text("open_sound"),
            shut_sound: row.text("shut_sound"),
            locked_sound: row.text("locked_sound"),
            unlock_sound: row.text("unlock_sound"),
            break_sound: row.text("break_sound"),
            holds_for: ticks(row.number("holds_for")),
        }
    }

    fn swing_at(&self, share: Fx) -> u32 {
        (Fx::from_int(self.swing_ticks as i32) * share).floor_to_int() as u32
    }

    pub fn follow(&mut self, wheel: String) {
        self.driven_by = Some(wheel);
        self.hung = None;
        self.by_hand = false;
        self.for_creatures = ForCreatures::Stops;
    }

    pub fn at_start(&self, row: &Row) -> DoorState {
        let opening = row.flag("starts_open");
        DoorState {
            locked: row.flag("locked"),
            opening,
            swing: if opening { self.swing_ticks } else { 0 },
            ..DoorState::default()
        }
    }

    fn degrees(&self, swing: u32) -> Fx {
        let share = Fx::from_ratio(swing.into(), self.swing_ticks.into()).min(Fx::ONE);
        let slow_at_both_ends = share * share * (Fx::from_int(3) - share * Fx::from_int(2));
        self.opens_to * slow_at_both_ends
    }

    fn leaves(&self, degrees: Fx) -> impl Iterator<Item = Leaf> {
        let doorway = Axes::from_degrees(Fx::ZERO, self.yaw, Fx::ZERO).right;
        self.sides.iter().map(move |side| {
            let side = Fx::from_int(*side);
            let yaw = self.yaw + side * degrees;
            let axes = Axes::from_degrees(Fx::ZERO, yaw, Fx::ZERO);
            let to_hinge = -(side * self.half_width);
            let to_middle = side * self.leaf_half.y;
            Leaf {
                middle: Location::new(
                    self.at.x + doorway.x * to_hinge + axes.right.x * to_middle,
                    self.at.y + doorway.y * to_hinge + axes.right.y * to_middle,
                    self.at.z + self.leaf_half.z,
                ),
                yaw,
                axes,
                half: self.leaf_half,
            }
        })
    }

    pub fn holds_for(&self) -> u32 {
        self.holds_for
    }

    fn degrees_now(&self, state: &DoorState, hung: Option<&HungState>) -> Fx {
        match hung {
            Some(hung) if self.hung.is_some() => hung.at,
            _ => self.degrees(state.swing),
        }
    }

    pub fn leaves_to_draw(
        &self,
        state: &DoorState,
        hung: Option<&HungState>,
    ) -> impl Iterator<Item = (Location, Fx)> {
        let doorway = Axes::from_degrees(Fx::ZERO, self.yaw, Fx::ZERO).right;
        let degrees = self.degrees_now(state, hung);
        let sides = self.sides.iter().filter(|_| !state.broken);
        sides.map(move |side| {
            let to_hinge = -(Fx::from_int(*side) * self.half_width);
            let hinge = Location::new(
                self.at.x + doorway.x * to_hinge,
                self.at.y + doorway.y * to_hinge,
                self.at.z,
            );
            let half_a_turn = Fx::from_int(if *side > 0 { 180 } else { 0 });
            let yaw = self.yaw + Fx::from_int(*side) * degrees + half_a_turn;
            (hinge, yaw)
        })
    }

    fn is_free_between(
        &self,
        (from, to): (u32, u32),
        door: Entity,
        physics: &PhysicsWorld,
        standing: &[Standing],
    ) -> Result<bool, PhysicsError> {
        let (from, to) = (self.degrees(from), self.degrees(to));
        let turn = (to - from).abs();
        let thinnest = self.leaf_half.x * Fx::from_int(2) - TOUCHING * Fx::from_int(2);
        let leaf_width = self.leaf_half.y * Fx::from_int(2);
        let way_of_the_tip = turn * leaf_width / DEGREES_IN_A_RADIAN;
        let turns = (turn / LARGEST_TURN_AT_ONCE)
            .max(way_of_the_tip / thinnest)
            .floor_to_int()
            + 1;
        for turn in 1..=turns {
            let degrees_after = |turn| from + (to - from) * Fx::from_ratio(turn, turns);
            let before = self.leaves(degrees_after(turn - 1));
            for (leaf, before) in self.leaves(degrees_after(turn)).zip(before) {
                if standing.iter().any(|one| leaf.turns_into(&before, one))
                    || leaf.meets_a_loose_thing(physics, door)?
                {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    fn meets_at(&self, degrees: Fx, feet: Location, person: &Person) -> bool {
        let one = person.standing(feet);
        self.leaves(degrees).any(|leaf| leaf.meets(&one))
    }

    pub fn lets_creatures_open_it(&self) -> bool {
        self.for_creatures != ForCreatures::Stops
    }

    pub fn middle(&self) -> Location {
        self.at
    }

    pub fn closes(&self, feet: Location, person: &Person) -> bool {
        self.meets_at(Fx::ZERO, feet, person)
    }

    pub fn sweeps(&self, feet: Location, person: &Person) -> bool {
        let reach = self.half_width * Fx::from_int(3) + person.body.radius;
        if distance(self.at, feet) > reach {
            return false;
        }
        let turns = (self.opens_to / LARGEST_TURN_AT_ONCE).floor_to_int() + 1;
        (0..=turns).any(|turn| {
            let degrees = self.opens_to * Fx::from_ratio(turn, turns);
            self.meets_at(degrees, feet, person)
        })
    }

    fn solid(&self, state: &DoorState) -> Option<BodySetup> {
        let leaves = self.leaves(self.degrees(state.swing));
        let shapes = leaves.map(|leaf| Placed {
            shape: leaf.shape(Fx::ZERO),
            place: leaf.placement(self.at),
        });
        (!state.broken).then(|| BodySetup::fixed(shapes.collect()))
    }
}

pub(crate) fn passage(world: &World, row: &Row, door: &DoorPlan) -> Passage {
    let state = row.entity.and_then(|it| world.get::<DoorState>(it));
    let Some(state) = state else {
        return Passage::Closed;
    };
    if state.broken || state.opening && state.swing == door.swing_ticks {
        return Passage::Free;
    }
    if !row.is_on(world) {
        return Passage::Closed;
    }
    match door.for_creatures {
        ForCreatures::Stops if !state.opening => Passage::Closed,
        ForCreatures::Breaks if state.is_locked_shut() => Passage::Breaks,
        _ if state.is_locked_shut() => Passage::Closed,
        _ => Passage::Opens,
    }
}

pub(crate) fn stand_open(
    row: &Row,
    door: &DoorPlan,
    physics: &mut PhysicsWorld,
) -> Result<(), PhysicsError> {
    let open = DoorState {
        swing: door.swing_ticks,
        ..DoorState::default()
    };
    match row.entity.zip(door.solid(&open)) {
        Some((entity, solid)) => physics.spawn_body(entity, solid, Placement::at(door.at)),
        None => Ok(()),
    }
}

fn state<'a>(world: &'a mut World, row: &Row) -> Option<&'a mut DoorState> {
    world.get_mut(row.entity?)
}

fn unlocker<'a>(world: &World, plan: &'a Plan, door: &DoorPlan) -> Option<Unlocker<'a>> {
    let key = plan
        .row(&door.key)
        .filter(|key| key::is_carried(world, key));
    if let Some(key) = key
        && let Body::Key(key_plan) = &key.body
    {
        return Some(Unlocker::Key(key, key_plan));
    }
    let has_the_item =
        carry::carried(world).is_some_and(|pack| pack.count_of(&door.opens_with) > 0);
    has_the_item.then_some(Unlocker::CarriedItem)
}

pub(crate) fn offer(world: &World, plan: &Plan, row: &Row, door: &DoorPlan) -> Option<Offer> {
    let state = world.get::<DoorState>(row.entity?)?;
    if !door.by_hand || state.broken {
        return None;
    }
    let prompt = if state.is_locked_shut() && unlocker(world, plan, door).is_some() {
        Prompt::offer("unlock the door")
    } else if state.is_locked_shut() {
        Prompt::notice("locked")
    } else if state.opening {
        Prompt::offer("shut the door")
    } else {
        Prompt::offer("open the door")
    };
    let hung = world.get::<HungState>(row.entity?);
    let leaves = door.leaves(door.degrees_now(state, hung));
    let volumes = leaves.map(|leaf| Volume::around(leaf.middle, leaf.axes, leaf.half));
    Some(Offer {
        prompt,
        volumes: volumes.collect(),
    })
}

fn swing_to(
    objects: &mut Objects,
    row: &Row,
    door: &DoorPlan,
    state: &mut DoorState,
    opening: bool,
    who: Option<Thing>,
) {
    state.opening = opening;
    state.waits = false;
    if opening {
        state.shut_by = None;
        objects.noise_by(who.as_ref(), door.at, door.loudness);
        objects.raise(row, "opened", who);
        objects.sound(&door.open_sound, door.middle());
    } else if state.swing == 0 {
        is_shut_now(objects, row, door, who);
    } else {
        state.shut_by = who;
    }
}

fn is_shut_now(objects: &mut Objects, row: &Row, door: &DoorPlan, who: Option<Thing>) {
    objects.noise_by(who.as_ref(), door.at, door.loudness);
    objects.raise(row, "shut", who);
    objects.sound(&door.shut_sound, door.middle());
}

fn unlock(
    objects: &mut Objects,
    row: &Row,
    door: &DoorPlan,
    state: &mut DoorState,
    who: Option<Thing>,
) {
    state.locked = false;
    objects.raise(row, "unlocked", who);
    objects.sound(&door.unlock_sound, door.middle());
}

pub(crate) fn act_used(objects: &mut Objects, world: &mut World, row: &Row, door: &DoorPlan) {
    let Some(before) = state(world, row).map(|state| state.clone()) else {
        return;
    };
    let why_not = [
        (!door.by_hand, "cannot be used: only events move it"),
        (before.broken, "cannot be used: it is broken"),
    ];
    if let Some((_, why)) = why_not.iter().find(|(is_so, _)| *is_so) {
        objects.note(row, None, why);
        return;
    }
    let who = Some(Thing::Player);
    if before.is_locked_shut() {
        let plan = objects.plan();
        match unlocker(world, &plan, door) {
            Some(Unlocker::Key(key, key_plan)) => {
                key::unlocked_a_door(objects, world, key, key_plan, who.clone());
            }
            Some(Unlocker::CarriedItem) => {
                if door.takes_it {
                    objects.take_away_carried(world, &door.opens_with, 1);
                }
            }
            None => {
                objects.raise(row, "tried_locked", who);
                objects.say(&door.locked_text);
                if let Some(state) = state(world, row)
                    && state.ticks_until_locked_sound == 0
                {
                    state.ticks_until_locked_sound = TICKS_BETWEEN_LOCKED_SOUNDS;
                    objects.sound(&door.locked_sound, door.middle());
                }
                return;
            }
        }
    }
    let Some(state) = state(world, row) else {
        return;
    };
    if before.is_locked_shut() {
        unlock(objects, row, door, state, who.clone());
    }
    if door.hung.is_none() {
        swing_to(objects, row, door, state, !before.opening, who);
    }
}

pub(crate) fn may_be_pulled(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    door: &DoorPlan,
) -> bool {
    let is_locked = |world: &mut World| state(world, row).is_none_or(|it| it.is_locked_shut());
    if is_locked(world) {
        act_used(objects, world, row, door);
        return false;
    }
    true
}

pub(crate) fn step_hung(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    door: &DoorPlan,
    physics: &mut PhysicsWorld,
    standing: &[Standing],
) {
    let (Some(entity), Some(hung)) = (row.entity, &door.hung) else {
        return;
    };
    if state(world, row).is_none_or(|it| it.broken) {
        return;
    }
    let now = world.get::<HungState>(entity).cloned().unwrap_or_default();
    let next = hung.next(&now, physics, entity);
    let leaves = door.leaves(next).zip(door.leaves(now.at));
    let is_blocked = leaves.into_iter().any(|(leaf, before)| {
        let mut standing = standing.iter();
        next != now.at && standing.any(|one| leaf.turns_into(&before, one))
    });
    let moved = hung::Moved {
        speed: objects.pulls(row),
        is_blocked,
    };
    hung::step(objects, world, row, hung, physics, &moved);
    let now = world.get::<HungState>(entity).cloned().unwrap_or_default();
    let share = hung.share(&now);
    let Some(state) = state(world, row) else {
        return;
    };
    state.ticks_until_locked_sound = state.ticks_until_locked_sound.saturating_sub(1);
    state.waits = is_blocked;
    state.opening = now.open && now.goal != Some(false);
    state.swing = if !now.open {
        0
    } else if share >= WIDE_ENOUGH {
        door.swing_ticks
    } else {
        (Fx::from_int(door.swing_ticks as i32) * share)
            .floor_to_int()
            .max(1) as u32
    };
}

pub(crate) fn act(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    door: &DoorPlan,
    action: &str,
    who: Option<Thing>,
) -> Result<bool, &'static str> {
    let Some(state) = state(world, row) else {
        return Ok(false);
    };
    if state.broken {
        return Err("it is broken");
    }
    if door.driven_by.is_some() && !["lock", "unlock"].contains(&action) {
        return Err("a wheel moves it");
    }
    let opening = match action {
        "lock" => return Ok(!std::mem::replace(&mut state.locked, true)),
        "unlock" if !state.locked => return Ok(false),
        "unlock" => {
            unlock(objects, row, door, state, who);
            return Ok(true);
        }
        "open" => true,
        "shut" => false,
        _ => !state.opening,
    };
    if opening == state.opening {
        return Ok(false);
    }
    if state.is_locked_shut() {
        return Err("it is locked");
    }
    if door.hung.is_some() {
        return Ok(hung::go_to(world, row, opening, who));
    }
    swing_to(objects, row, door, state, opening, who);
    Ok(true)
}

pub(crate) fn open_for(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    door: &DoorPlan,
    creature: Thing,
) {
    let state = state(world, row);
    let state = state.filter(|state| !state.opening && !state.is_locked_shut());
    if state.is_some() && door.hung.is_some() {
        hung::go_to(world, row, true, Some(creature));
    } else if let Some(state) = state {
        swing_to(objects, row, door, state, true, Some(creature));
    }
}

pub(crate) fn strike(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    door: &DoorPlan,
    creature: Thing,
) {
    let Some(state) = state(world, row).filter(|state| !state.broken) else {
        return;
    };
    let is_a_blow = state.ticks_struck.is_multiple_of(TICKS_BETWEEN_BLOWS);
    state.ticks_struck += 1;
    state.broken = state.ticks_struck >= door.holds_for;
    if is_a_blow || state.broken {
        objects.noise_by(Some(&creature), door.at, Fx::ONE);
    }
    if state.broken {
        objects.raise(row, "broken", Some(creature));
        objects.sound(&door.break_sound, door.middle());
    }
}

pub(crate) fn step(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    door: &DoorPlan,
    physics: &PhysicsWorld,
    standing: &[Standing],
) -> Result<(), PhysicsError> {
    let wheel = door.driven_by.as_deref();
    let share = wheel.and_then(|wheel| crank::share_of(world, &objects.plan(), wheel));
    let (Some(entity), Some(state)) = (row.entity, state(world, row)) else {
        return Ok(());
    };
    state.ticks_until_locked_sound = state.ticks_until_locked_sound.saturating_sub(1);
    let swing = state.swing;
    let goal = match share {
        Some(_) if state.is_locked_shut() => 0,
        Some(share) => (Fx::from_int(door.swing_ticks as i32) * share).floor_to_int() as u32,
        None if state.opening => door.swing_ticks,
        None => 0,
    };
    if share.is_some() && !state.broken && state.opening != (goal > 0) {
        swing_to(objects, row, door, state, goal > 0, Some(Thing::Player));
    }
    if state.broken || swing == goal {
        state.waits = false;
        return Ok(());
    }
    let next = if swing < goal { swing + 1 } else { swing - 1 };
    state.waits = !door.is_free_between((swing, next), entity, physics, standing)?;
    if state.waits {
        return Ok(());
    }
    state.swing = next;
    if next == 0 {
        let who = state.shut_by.take();
        is_shut_now(objects, row, door, who);
    }
    Ok(())
}

pub(crate) fn stand(
    world: &World,
    row: &Row,
    door: &DoorPlan,
    physics: &mut PhysicsWorld,
) -> Result<(), PhysicsError> {
    let Some(entity) = row.entity else {
        return Ok(());
    };
    let state = world.get::<DoorState>(entity);
    if let Some(hung) = &door.hung {
        if state.is_some_and(|state| !state.broken) {
            return hung.stand(row, physics);
        }
        physics.remove_body(entity);
        return Ok(());
    }
    let solid = state.and_then(|state| door.solid(state));
    if physics.setup(entity) == solid.as_ref() {
        return Ok(());
    }
    physics.remove_body(entity);
    match solid {
        Some(solid) => physics.spawn_body(entity, solid, Placement::at(door.at)),
        None => Ok(()),
    }
}

pub(crate) fn keep(world: &World, row: &Row, door: &DoorPlan, done: &mut ObjectProgress) {
    let Some(state) = row.entity.and_then(|it| world.get::<DoorState>(it)) else {
        return;
    };
    let start = door.at_start(row);
    done.locked = changed(state.locked, &start.locked);
    (done.broken, done.struck) = (state.broken, state.ticks_struck);
    if let Some(hung) = &door.hung {
        hung::keep(world, row, hung, done);
    } else if (state.opening, state.swing) != (start.opening, start.swing) {
        done.open = Some(state.opening);
        done.share = Fx::from_ratio(state.swing.into(), door.swing_ticks.into());
        done.by.clone_from(&state.shut_by);
    }
}

pub(crate) fn lay(
    world: &mut World,
    physics: &mut PhysicsWorld,
    row: &Row,
    door: &DoorPlan,
    done: &ObjectProgress,
) {
    let Some(state) = state(world, row) else {
        return;
    };
    state.locked = done.locked.unwrap_or(state.locked);
    (state.broken, state.ticks_struck) = (done.broken, done.struck);
    if let Some(open) = done.open {
        state.opening = open;
        state.swing = door.swing_at(done.share + Fx::EPSILON);
        state.shut_by = done.by.clone().filter(|_| !open);
    }
    if let Some(hung) = &door.hung {
        hung::lay(world, physics, row, hung, done);
    }
}

pub(crate) fn follow_the_wheel(
    world: &mut World,
    plan: &Plan,
    row: &Row,
    door: &DoorPlan,
    laid: &BTreeSet<&str>,
) {
    let wheel = door.driven_by.as_deref();
    let wheel = wheel.filter(|wheel| laid.contains(wheel));
    let share = wheel.and_then(|wheel| crank::share_of(world, plan, wheel));
    let state = state(world, row).filter(|state| !state.broken);
    if let (Some(share), Some(state)) = (share, state)
        && !(state.locked && share > Fx::ZERO && !state.is_open())
    {
        state.swing = door.swing_at(share);
        state.opening = state.swing > 0;
    }
}
