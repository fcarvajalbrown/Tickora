use std::rc::Rc;

use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::{
    Axes, Body as Pose, Channel, CharacterTuning, Eye, GrabTuning, Hold, Impact, Joint, Passerby,
    PhysicalMaterial, PhysicsError, PhysicsWorld, QueryParams, Size, Steps, Struck, Way,
};
use tickora_play::mover::distance;
use tickora_script::Thing;

use crate::cart::FASTEST_BY_HAND;
use crate::crank::{self, CrankState, Move};
use crate::door;
use crate::events::hash_text;
use crate::hung::{HungPlan, HungState};
use crate::loose::LooseState;
use crate::plan::{Body, Row};
use crate::rope::{self, RopeGrip};
use crate::stages::Objects;

const HOLD: &str = "hold";
const REACH_CM: i32 = 300;
const TICKS_PER_SECOND: i32 = 60;
const HUNDREDTHS_IN_A_RADIAN: Fx = Fx::from_raw(24_608_349_920_800);
const A_STEP_MOVES: Fx = Fx::from_raw(Fx::ONE.raw() / 100);
const TURN_BY_HAND: Fx = Fx::from_int(3_000);
const TURN_SLOWS: Fx = Fx::from_int(3);
const FASTEST_TURN: Fx = Fx::from_int(340);
const SLIDE_BY_HAND: Fx = Fx::from_int(85_000);
const SLIDE_SLOWS: Fx = Fx::from_int(3);
const FASTEST_SLIDE: Fx = Fx::from_int(250);
const DEGREES_IN_A_RADIAN: Fx = Fx::from_int(57);
const THROWN_TURN: Fx = Fx::from_int(260);
const THROWN_SLIDE: Fx = Fx::from_int(180);
const TICKS_BETWEEN_NOISES: u32 = 12;
const SOUND_LASTS: u32 = 24;
const MOST_SOUNDS: usize = 6;
const QUIETEST: Fx = Fx::from_raw(Fx::ONE.raw() / 50);
const HARD: Fx = Fx::from_raw(Fx::ONE.raw() / 2);
const LOUDEST: Fx = Fx::from_raw(Fx::ONE.raw() / 2 * 3);
const STEPS_BEFORE_THE_CART: Fx = Fx::from_int(30);
const HEARD_FROM: Fx = Fx::from_int(100);
const HEARD_IN_FULL: Fx = Fx::from_int(500);
const WEIGHT_IN_FULL: Fx = Fx::from_int(3);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Grip {
    Loose(Hold),
    Hung {
        speed: Fx,
        farthest: Fx,
    },
    Round {
        speed: Fx,
        farthest: Fx,
        moves: Vec<Move>,
    },
    Rope(RopeGrip),
    Cart,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Held {
    id: String,
    grip: Grip,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Walk {
    pub feet: Location,
    pub forward: Fx,
    pub right: Fx,
    pub wanted: Location,
}

fn dot(a: Location, b: Location) -> Fx {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn cross(a: Location, b: Location) -> Location {
    Location::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

fn minus(a: Location, b: Location) -> Location {
    Location::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn times(a: Location, share: Fx) -> Location {
    Location::new(a.x * share, a.y * share, a.z * share)
}

fn unit(a: Location) -> Location {
    let long = dot(a, a).sqrt();
    if long == Fx::ZERO {
        a
    } else {
        times(a, Fx::ONE / long)
    }
}

fn gaze_of(eye: &Eye) -> Location {
    Axes::from_degrees(eye.pitch, eye.yaw, Fx::ZERO).forward
}

fn hung_of(row: &Row) -> Option<&HungPlan> {
    match &row.body {
        Body::Hung(plan) => Some(plan),
        Body::Door(plan) => plan.hung.as_deref(),
        _ => None,
    }
}

fn ring(material: &PhysicalMaterial) -> Fx {
    Fx::from_ratio(
        match material.surface.as_str() {
            "metal" => 150,
            "stone" => 110,
            "flesh" => 30,
            _ => 80,
        },
        100,
    )
}

fn how_loud(impact: &Impact, weight: Fx) -> Fx {
    let speed = (impact.speed - HEARD_FROM) / HEARD_IN_FULL;
    let speed = speed.clamp(Fx::ZERO, Fx::from_int(2));
    let weight = (weight / WEIGHT_IN_FULL).sqrt();
    let weight = weight.clamp(Fx::from_ratio(3, 10), Fx::from_int(2));
    let [a, b] = &impact.materials;
    speed * weight * (ring(a) + ring(b)) / Fx::from_int(2)
}

fn pull(plan: &HungPlan, state: &HungState, axes: &Axes, hand: [Fx; 2]) -> Fx {
    let [aside, up] = hand;
    let push = [
        times(axes.up, up),
        times(axes.forward, up),
        times(axes.right, aside),
    ];
    let push = push.into_iter().fold(Location::default(), |sum, one| {
        Location::new(sum.x + one.x, sum.y + one.y, sum.z + one.z)
    });
    match plan.hang.joint {
        Joint::Slide => dot(push, plan.way()),
        Joint::Hinge => {
            let arm = unit(minus(plan.middle(state), plan.hinge()));
            let away = times(plan.way(), dot(arm, plan.way()));
            dot(cross(unit(minus(arm, away)), push), plan.way())
        }
    }
}

fn next_speed(joint: Joint, speed: Fx, add: Fx) -> Fx {
    let second = Fx::from_int(TICKS_PER_SECOND);
    let (by_hand, slows, fastest) = match joint {
        Joint::Hinge => (TURN_BY_HAND * DEGREES_IN_A_RADIAN, TURN_SLOWS, FASTEST_TURN),
        Joint::Slide => (SLIDE_BY_HAND, SLIDE_SLOWS, FASTEST_SLIDE),
    };
    let left = speed - speed * slows / second;
    (left + add * by_hand / second).clamp(-fastest, fastest)
}

impl Objects {
    pub fn in_his_hand(&self) -> Option<&str> {
        self.held().map(|held| held.id.as_str())
    }

    pub(crate) fn lifted(&self) -> Option<Entity> {
        match self.held().map(|it| &it.grip) {
            Some(Grip::Loose(hold)) => Some(hold.entity),
            _ => None,
        }
    }

    pub fn is_handling(&self) -> bool {
        matches!(
            self.held().map(|it| &it.grip),
            Some(Grip::Hung { .. } | Grip::Round { .. })
        )
    }

    pub fn move_hand(&mut self, yaw: i32, pitch: i32) {
        let hand = self.hand_mut();
        hand[0] = hand[0].saturating_add(yaw);
        hand[1] = hand[1].saturating_add(pitch);
    }

    pub fn turn_held(&mut self, yaw: i32, pitch: i32) {
        if let Some(Held {
            grip: Grip::Loose(hold),
            ..
        }) = self.held_mut()
            && hold.way == Way::Lift
        {
            let [yaw, pitch] = [yaw, pitch].map(|turn| Fx::from_ratio(turn.into(), 100));
            hold.turn_by(yaw, pitch);
        }
    }

    pub fn hold_farther(&mut self, notches: i32) {
        if let Some(Held {
            grip: Grip::Loose(hold),
            ..
        }) = self.held_mut()
        {
            hold.scroll(notches, &GrabTuning::default());
        }
    }

    pub fn grab(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
        id: &str,
        eye: &Eye,
        (feet, stands_on): (Location, Option<Entity>),
    ) -> bool {
        if self.held().is_some() {
            return true;
        }
        let plan = self.plan();
        let Some((row, entity)) = plan.row(id).and_then(|row| Some((row, row.entity?))) else {
            return false;
        };
        let grip = match &row.body {
            Body::Loose(_) if stands_on == Some(entity) => {
                self.note(
                    row,
                    None,
                    "cannot be taken hold of: the player stands on it",
                );
                return true;
            }
            Body::Loose(_) if !self.may_be_taken_out(world, id) => {
                self.note(row, None, "cannot be taken out of where it is held");
                return true;
            }
            Body::Loose(loose) => {
                if self.take_out(world, physics, id).is_err() {
                    return false;
                }
                let far = times(gaze_of(eye), Fx::from_int(REACH_CM));
                let far = Location::new(eye.at.x + far.x, eye.at.y + far.y, eye.at.z + far.z);
                let hit = physics.line_trace(eye.at, far, &QueryParams::on(Channel::Characters));
                let hit = hit.filter(|it| it.struck == Struck::Body(entity));
                let middle = physics.body(entity).map(|it| it.place.at);
                let Some(focus) = hit.map(|it| it.at).or(middle) else {
                    return false;
                };
                let tuning = loose.grab_tuning();
                let hold = physics.take_hold(entity, focus, eye, feet, &tuning);
                let Some(hold) = hold else {
                    return false;
                };
                Grip::Loose(hold)
            }
            Body::Rope(it) => {
                let Some(grip) = rope::take_hold(world, row, it, eye) else {
                    return false;
                };
                Grip::Rope(grip)
            }
            Body::Cart(_) if stands_on == Some(entity) => {
                self.note(
                    row,
                    None,
                    "cannot be taken hold of: the player stands on it",
                );
                return true;
            }
            Body::Cart(_) => Grip::Cart,
            Body::Crank(crank) => {
                if !crank::may_be_moved(self, world, row, crank) {
                    return true;
                }
                let farthest =
                    distance(feet, crank.middle()) * Fx::from_ratio(6, 5) + Fx::from_int(50);
                if crank.is_wheel() {
                    Grip::Round {
                        speed: Fx::ZERO,
                        farthest,
                        moves: Vec::new(),
                    }
                } else {
                    Grip::Hung {
                        speed: Fx::ZERO,
                        farthest,
                    }
                }
            }
            _ => {
                let Some(hung) = hung_of(row) else {
                    return false;
                };
                if let Body::Door(door) = &row.body
                    && !door::may_be_pulled(self, world, row, door)
                {
                    return true;
                }
                let farthest = match hung.hang.joint {
                    Joint::Hinge => {
                        distance(feet, hung.hinge()) * Fx::from_ratio(6, 5) + Fx::from_int(50)
                    }
                    Joint::Slide => {
                        let state = world.get::<HungState>(entity).cloned();
                        let middle = hung.middle(&state.unwrap_or_default());
                        distance(feet, middle) * Fx::from_ratio(7, 5) + Fx::from_int(30)
                    }
                };
                Grip::Hung {
                    speed: Fx::ZERO,
                    farthest,
                }
            }
        };
        self.tell_of_the_hand(row, "grabbed");
        *self.held_mut() = Some(Held {
            id: id.to_string(),
            grip,
        });
        true
    }

    fn held_row(&self) -> Option<(Rc<crate::plan::Plan>, usize)> {
        let id = self.in_his_hand()?;
        let plan = self.plan();
        let place = plan.rows.iter().position(|row| row.id == id)?;
        Some((plan, place))
    }

    pub fn let_go(&mut self, world: &mut World, physics: &mut PhysicsWorld) {
        self.leave_hold(world, physics, None);
    }

    pub fn throw(&mut self, world: &mut World, physics: &mut PhysicsWorld, eye: &Eye) {
        self.leave_hold(world, physics, Some(gaze_of(eye)));
    }

    fn leave_hold(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
        thrown: Option<Location>,
    ) {
        let Some((plan, place)) = self.held_row() else {
            return;
        };
        let row = &plan.rows[place];
        let (Some(held), Some(entity)) = (self.held_mut().take(), row.entity) else {
            return;
        };
        match (&held.grip, thrown) {
            (Grip::Loose(hold), thrown) => {
                let tuning = GrabTuning::default();
                match thrown {
                    Some(gaze) => physics.throw(hold, gaze, &tuning),
                    None => physics.let_go(hold, &tuning),
                }
                if let Some(state) = world.get_mut::<LooseState>(entity)
                    && hold.way == Way::Lift
                {
                    state.leaves_the_hand = true;
                    state.flies = thrown.is_some();
                }
            }
            (Grip::Hung { .. }, Some(gaze)) => {
                if let Some((hung, state)) = hung_of(row).zip(world.get::<HungState>(entity)) {
                    let ahead = match hung.hang.joint {
                        Joint::Slide => dot(gaze, hung.way()),
                        Joint::Hinge => {
                            let arm = minus(hung.middle(state), hung.hinge());
                            dot(cross(hung.way(), arm), gaze)
                        }
                    };
                    let speed = match hung.hang.joint {
                        Joint::Slide => THROWN_SLIDE,
                        Joint::Hinge => THROWN_TURN,
                    };
                    let speed = if ahead < Fx::ZERO { -speed } else { speed };
                    physics.fling(entity, speed);
                }
            }
            (Grip::Hung { .. }, None) | (Grip::Round { .. } | Grip::Rope(_) | Grip::Cart, _) => {}
        }
        let is_turned = matches!(row.body, Body::Crank(_) | Body::Rope(_) | Body::Cart(_));
        let event = if thrown.is_some() && !is_turned {
            "thrown"
        } else {
            "let_go"
        };
        self.tell_of_the_hand(row, event);
    }

    fn tell_of_the_hand(&mut self, row: &Row, event: &str) {
        if row.kind.events().iter().any(|it| it.name == event) {
            self.raise(row, event, Some(Thing::Player));
        }
    }

    pub fn hold_on(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
        eye: &Eye,
        walk: &Walk,
    ) {
        let hand = std::mem::take(self.hand_mut());
        self.lean_on_the_carts(world, walk);
        let Some((plan, place)) = self.held_row() else {
            return;
        };
        let row = &plan.rows[place];
        let may_be_held = !matches!(&row.body, Body::Loose(loose) if !loose.can_be_held);
        let comes_along = matches!(row.body, Body::Loose(_)) || !self.steps_back();
        let is_there = may_be_held && comes_along && row.is_on(world) && !self.has_ended();
        let tuning = match &row.body {
            Body::Loose(loose) => loose.grab_tuning(),
            _ => GrabTuning::default(),
        };
        let steps = Steps {
            feet: walk.feet,
            wanted: walk.wanted,
        };
        let pulls_the_cart = is_there && self.pull_the_cart(world, row, walk);
        let Some(mut held) = self.held_mut().take() else {
            return;
        };
        let state = row.entity.and_then(|it| world.get::<HungState>(it));
        let turned = row.entity.and_then(|it| world.get::<CrankState>(it));
        let turned = turned.filter(|state| !state.locked);
        let axes = Axes::from_degrees(eye.pitch, eye.yaw, Fx::ZERO);
        let mouse = hand.map(|it| Fx::from_int(it) / HUNDREDTHS_IN_A_RADIAN);
        let hand = [
            mouse[0] + walk.right * A_STEP_MOVES,
            mouse[1] + walk.forward * A_STEP_MOVES,
        ];
        let is_still = hand == [Fx::ZERO; 2];
        let next = |joint: Joint, speed: Fx, add: Fx| {
            if is_still {
                Fx::ZERO
            } else {
                next_speed(joint, speed, add)
            }
        };
        let goes_on = is_there
            && match (&mut held.grip, &row.body) {
                (Grip::Loose(hold), _) => match hold.way {
                    Way::Lift => physics.carry(hold, eye, &tuning),
                    Way::Drag => physics.drag(hold, &steps, &tuning),
                },
                (Grip::Hung { speed, farthest }, Body::Crank(crank)) => {
                    if let Some(state) = turned {
                        let add = crank.pull(state, &axes, hand);
                        *speed = next(Joint::Hinge, *speed, add);
                    }
                    turned.is_some() && distance(walk.feet, crank.middle()) <= *farthest
                }
                (
                    Grip::Round {
                        speed,
                        farthest,
                        moves,
                    },
                    Body::Crank(crank),
                ) => {
                    if is_still {
                        *speed = Fx::ZERO;
                    } else {
                        let add = crank.turn(moves, &axes, hand);
                        *speed = next_speed(Joint::Hinge, *speed, add);
                    }
                    turned.is_some() && distance(walk.feet, crank.middle()) <= *farthest
                }
                (Grip::Rope(grip), Body::Rope(it)) => rope::hold_on(world, row, it, grip, eye),
                (Grip::Cart, _) => pulls_the_cart,
                (Grip::Round { .. } | Grip::Rope(_), _) => false,
                (Grip::Hung { speed, farthest }, _) => match hung_of(row).zip(state) {
                    Some((hung, state)) => {
                        let at = match hung.hang.joint {
                            Joint::Hinge => hung.hinge(),
                            Joint::Slide => hung.middle(state),
                        };
                        let add = pull(hung, state, &axes, hand);
                        *speed = next(hung.hang.joint, *speed, add);
                        distance(walk.feet, at) <= *farthest
                    }
                    None => false,
                },
            };
        *self.held_mut() = Some(held);
        if !goes_on {
            self.leave_hold(world, physics, None);
        }
    }

    pub(crate) fn pulls(&self, row: &Row) -> Option<Fx> {
        match self.held()? {
            Held {
                id,
                grip: Grip::Hung { speed, .. } | Grip::Round { speed, .. },
            } if *id == row.id => Some(*speed),
            _ => None,
        }
    }

    pub(crate) fn rope_in_his_hand(&self, row: &Row) -> Option<&RopeGrip> {
        match self.held()? {
            Held {
                id,
                grip: Grip::Rope(grip),
            } if *id == row.id => Some(grip),
            _ => None,
        }
    }

    pub fn slowed(
        &self,
        physics: &PhysicsWorld,
        body: CharacterTuning,
        wanted: Location,
    ) -> CharacterTuning {
        if matches!(self.held().map(|it| &it.grip), Some(Grip::Cart)) {
            let most = self.cart_moves_at(physics, wanted);
            return CharacterTuning {
                walk_speed: body.walk_speed.min(most),
                run_speed: body.run_speed.min(most),
                crouched_speed: body.crouched_speed.min(most),
                ..body
            };
        }
        let Some(Held {
            grip: Grip::Loose(hold),
            ..
        }) = self.held()
        else {
            return body;
        };
        let tuning = GrabTuning::default();
        let speeds = [body.walk_speed, body.run_speed, body.crouched_speed];
        let [walk_speed, run_speed, crouched_speed] = match hold.way {
            Way::Lift => {
                let mass = physics.setup(hold.entity).map_or(Fx::ZERO, |it| it.mass);
                let share = tuning.walks_at(mass);
                speeds.map(|speed| speed * share)
            }
            Way::Drag => {
                let most = physics.dragged_at(hold, wanted);
                speeds.map(|speed| speed.min(most))
            }
        };
        CharacterTuning {
            walk_speed,
            run_speed,
            crouched_speed,
            ..body
        }
    }

    pub fn not_in_his_way(&self, world: &World) -> Vec<Entity> {
        let lifted = match self.held().map(|it| &it.grip) {
            Some(Grip::Loose(hold)) if hold.way == Way::Lift => Some(hold.entity),
            _ => None,
        };
        let left = world.query::<LooseState>().into_iter();
        let left = left.filter(|(_, it)| it.leaves_the_hand).map(|(it, _)| it);
        lifted.into_iter().chain(left).collect()
    }

    fn cart_moves_at(&self, physics: &PhysicsWorld, wanted: Location) -> Fx {
        let held = self.in_his_hand().map(str::to_string);
        let plan = self.plan();
        let row = held.and_then(|id| plan.row(&id));
        let cart = row.and_then(|row| physics.body(row.entity?));
        let speed = cart.map_or(Fx::ZERO, |it| dot(it.velocity, unit(wanted)));
        (speed.max(Fx::ZERO) + STEPS_BEFORE_THE_CART).min(FASTEST_BY_HAND)
    }

    fn move_what_hangs(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
        body: &CharacterTuning,
        feet: Location,
    ) -> Result<(), PhysicsError> {
        if !self.has_ropes() {
            return Ok(());
        }
        let him = Passerby {
            feet,
            radius: body.radius,
            height: body.standing_height,
        };
        let others = self.creatures_standing(world).into_iter();
        let near: Vec<Passerby> = [him]
            .into_iter()
            .chain(others.map(|(_, who)| who))
            .collect();
        self.move_the_ropes(world, physics, &near)
    }

    pub fn after_physics(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
        body: &CharacterTuning,
        feet: Location,
    ) -> Result<(), PhysicsError> {
        self.follow_the_lifts(world, physics);
        self.move_what_hangs(world, physics, body, feet)?;
        let plan = self.plan();
        if !plan
            .rows
            .iter()
            .any(|row| matches!(row.body, Body::Loose(_)))
        {
            return Ok(());
        }
        for sound in self.sounds_going_on() {
            *sound = sound.saturating_sub(1);
        }
        self.sounds_going_on().retain(|left| *left > 0);
        let mut left = world.query::<LooseState>().into_iter();
        let touched = if left.any(|(_, it)| it.leaves_the_hand) {
            let on = QueryParams::on(Channel::Characters);
            body.touches(physics, feet, Size::Standing, &on)?
        } else {
            Vec::new()
        };
        let blows = self.blows(world, physics);
        for row in &plan.rows {
            let (Body::Loose(loose), Some(entity)) = (&row.body, row.entity) else {
                continue;
            };
            let before = world.get::<Pose>(entity).copied();
            loose.follow(world, entity, physics)?;
            if let Some((from, to)) = before.zip(physics.body(entity)) {
                let way = (from.place.at, to.place.at);
                self.splashes(world, way, -from.velocity.z, loose.weight);
            }
            if let Some(state) = world.get_mut::<LooseState>(entity) {
                state.leaves_the_hand &= touched.contains(&Struck::Body(entity));
            }
        }
        for blow in blows {
            for struck in blow.impact.between {
                if !self.breaks_by_a_blow(world, struck, &blow) {
                    self.hear_impact(world, struck, &blow.impact, physics);
                }
            }
        }
        self.follow_the_pieces(world, physics);
        self.lay_the_broken(world, physics);
        self.hold_what_sticks(world, physics)?;
        Ok(())
    }

    fn hear_impact(
        &mut self,
        world: &mut World,
        struck: Struck,
        impact: &Impact,
        physics: &PhysicsWorld,
    ) {
        let Struck::Body(entity) = struck else {
            return;
        };
        let plan = self.plan();
        let row = plan.rows.iter().find(|row| row.entity == Some(entity));
        let Some((row, Body::Loose(loose))) = row.map(|row| (row, &row.body)) else {
            return;
        };
        let weights = impact.between.iter().filter_map(|it| match it {
            Struck::Body(other) => physics.setup(*other).map(|it| it.mass),
            Struck::Level => None,
        });
        let weights = weights.filter(|mass| *mass > Fx::ZERO);
        let lighter = weights.min().unwrap_or(loose.weight);
        let loudness = (how_loud(impact, lighter) * loose.loudness).min(LOUDEST);
        let Some(state) = world.get_mut::<LooseState>(entity) else {
            return;
        };
        if loudness < QUIETEST {
            return;
        }
        if state.ticks_until_heard == 0 {
            state.ticks_until_heard = TICKS_BETWEEN_NOISES;
            self.noise(impact.at, loudness);
            if loudness >= HARD {
                self.raise(row, "hit_hard", None);
            }
        }
        if state.ticks_until_sound == 0 && self.sounds_going_on().len() < MOST_SOUNDS {
            state.ticks_until_sound = TICKS_BETWEEN_NOISES;
            let is_hard = loudness >= HARD && !loose.hard_hit_sound.is_empty();
            let file = if is_hard {
                &loose.hard_hit_sound
            } else {
                &loose.hit_sound
            };
            let strength = loudness.sqrt().clamp(Fx::from_ratio(1, 5), Fx::ONE);
            self.sound_of_strength(file, impact.at, strength);
            self.sounds_going_on().push(SOUND_LASTS);
        }
    }

    pub(crate) fn hash_held(&self, hasher: &mut StateHasher) {
        let Some(held) = self.held() else {
            return;
        };
        hash_text(hasher, HOLD);
        hash_text(hasher, &held.id);
        match &held.grip {
            Grip::Loose(hold) => {
                hasher.write_u8(0);
                hold.hash_into(hasher);
            }
            Grip::Rope(grip) => {
                hasher.write_u8(3);
                grip.hash_into(hasher);
            }
            Grip::Cart => hasher.write_u8(4),
            Grip::Hung { speed, farthest } => {
                hasher.write_u8(1);
                speed.hash_into(hasher);
                farthest.hash_into(hasher);
            }
            Grip::Round {
                speed,
                farthest,
                moves,
            } => {
                hasher.write_u8(2);
                speed.hash_into(hasher);
                farthest.hash_into(hasher);
                for part in moves.iter().flatten() {
                    part.hash_into(hasher);
                }
            }
        }
    }
}
