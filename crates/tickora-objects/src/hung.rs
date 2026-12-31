use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, Entity, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::{
    BodySetup, Hang, Joint, PhysicsError, PhysicsWorld, Placed, Placement, Rotation, Shape,
};
use tickora_play::Prompt;
use tickora_script::Thing;

use crate::events::{hash_thing, name_of};
use crate::hand::Offer;
use crate::plan::Row;
use crate::progress::ObjectProgress;
use crate::stages::Objects;
use crate::volume::Volume;

const WALL_CM: i32 = 3;
const TICKS_PER_SECOND: i32 = 60;
const SHUT: Fx = Fx::from_raw(Fx::ONE.raw() / 2);
const DOOR_WEIGHT_KG: i32 = 25;
const HOLDS_STILL: Fx = Fx::from_int(6_000);

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HungState {
    pub at: Fx,
    pub open: bool,
    pub goal: Option<bool>,
    pub by: Option<Thing>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Feel {
    shuts_itself_from: Fx,
    shuts_itself_at: Fx,
    moves_at: Fx,
    gain: Fx,
    friction: Fx,
    a_slam: Fx,
}

const TURNS: Feel = Feel {
    shuts_itself_from: Fx::from_int(10),
    shuts_itself_at: Fx::from_int(-60),
    moves_at: Fx::from_int(140),
    gain: Fx::from_int(1_700),
    friction: Fx::from_int(120),
    a_slam: Fx::from_int(180),
};
const SLIDES: Feel = Feel {
    shuts_itself_from: Fx::from_int(2),
    shuts_itself_at: Fx::from_int(-20),
    moves_at: Fx::from_int(60),
    gain: Fx::from_int(1_500),
    friction: Fx::from_int(300),
    a_slam: Fx::from_int(120),
};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HungPlan {
    setup: BodySetup,
    shut: Placement,
    pub hang: Hang,
    half: Location,
    middle: Location,
    starts_open: bool,
    prompt: &'static str,
    loudness: Fx,
    open_sound: String,
    shut_sound: String,
}

impl Component for HungState {
    const NAME: &'static str = "hung";

    fn hash_into(&self, hasher: &mut StateHasher) {
        self.at.hash_into(hasher);
        hasher.write_bool(self.open);
        hasher.write_u8(match self.goal {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        });
        hash_thing(hasher, self.by.as_ref());
    }

    fn fields(&self) -> Fields {
        let goal = match self.goal {
            None => "",
            Some(false) => "shut",
            Some(true) => "open",
        };
        vec![
            ("at", FieldValue::Fx(self.at)),
            ("open", FieldValue::Bool(self.open)),
            ("goal", FieldValue::Text(goal.to_string())),
            (
                "by",
                FieldValue::Text(self.by.as_ref().map(name_of).unwrap_or_default()),
            ),
        ]
    }
}

fn block(half: [Fx; 3], at: [Fx; 3]) -> Placed {
    let place = |[x, y, z]: [Fx; 3]| Location::new(x, y, z);
    Placed {
        shape: Shape::Box { half: place(half) },
        place: Placement::at(place(at)),
    }
}

fn open_box(half: Location) -> Vec<Placed> {
    let wall = Fx::from_int(WALL_CM) / Fx::from_int(2);
    let zero = Fx::ZERO;
    let (x, y, z) = (half.x, half.y, half.z);
    vec![
        block([x, y, wall], [zero, zero, wall]),
        block([wall, y, z], [x - wall, zero, z]),
        block([wall, y, z], [wall - x, zero, z]),
        block([x, wall, z], [zero, y - wall, z]),
        block([x, wall, z], [zero, wall - y, z]),
    ]
}

impl HungPlan {
    fn new(row: &Row, shapes: Vec<Placed>, hang: Hang, middle: Location, half: Location) -> Self {
        let weight = row.number("weight").to_fx();
        let [pitch, yaw, roll] = row.turn;
        HungPlan {
            setup: BodySetup::loose(shapes, weight),
            shut: Placement {
                at: row.at,
                turn: Rotation::from_degrees(pitch, yaw, roll),
            },
            hang,
            half,
            middle,
            starts_open: row.flag("starts_open"),
            prompt: "pull",
            loudness: row.share("loudness"),
            open_sound: row.text("open_sound"),
            shut_sound: row.text("shut_sound"),
        }
    }

    pub fn drawer(row: &Row) -> HungPlan {
        let [x, y, z] = row.size().map(|side| side.to_fx() / Fx::from_int(2));
        let half = Location::new(x, y, z);
        let hang = Hang {
            joint: Joint::Slide,
            at: Location::default(),
            along: Location::new(Fx::ONE, Fx::ZERO, Fx::ZERO),
            opens_to: row.number("opens_to").to_fx(),
            starts_at: Fx::ZERO,
        };
        let middle = Location::new(Fx::ZERO, Fx::ZERO, z);
        HungPlan::new(row, open_box(half), hang, middle, half).starting()
    }

    pub fn lid(row: &Row) -> HungPlan {
        let [x, y, z] = row.size().map(|side| side.to_fx() / Fx::from_int(2));
        let half = Location::new(x, y, z);
        let hang = Hang {
            joint: Joint::Hinge,
            at: Location::default(),
            along: Location::new(Fx::ZERO, -Fx::ONE, Fx::ZERO),
            opens_to: row.number("opens_to").to_fx(),
            starts_at: Fx::ZERO,
        };
        let shape = block([x, y, z], [x, Fx::ZERO, z]);
        let middle = Location::new(x, Fx::ZERO, z);
        let lid = HungPlan::new(row, vec![shape], hang, middle, half);
        HungPlan {
            prompt: "lift",
            ..lid
        }
        .starting()
    }

    pub fn door(row: &Row, half: Location, side: i32) -> HungPlan {
        let side = Fx::from_int(side);
        let hang = Hang {
            joint: Joint::Hinge,
            at: Location::new(Fx::ZERO, -(side * half.y), Fx::ZERO),
            along: Location::new(Fx::ZERO, Fx::ZERO, side),
            opens_to: row.number("opens_to").to_fx(),
            starts_at: Fx::ZERO,
        };
        let shape = block([half.x, half.y, half.z], [Fx::ZERO, Fx::ZERO, half.z]);
        let middle = Location::new(Fx::ZERO, Fx::ZERO, half.z);
        let mut door = HungPlan::new(row, vec![shape], hang, middle, half).starting();
        door.setup.mass = Fx::from_int(DOOR_WEIGHT_KG);
        door
    }

    fn starting(mut self) -> HungPlan {
        if self.starts_open {
            self.hang.starts_at = self.hang.opens_to;
        }
        self
    }

    fn feel(&self) -> Feel {
        match self.hang.joint {
            Joint::Hinge => TURNS,
            Joint::Slide => SLIDES,
        }
    }

    pub fn at_start(&self) -> HungState {
        HungState {
            at: self.hang.starts_at,
            open: self.starts_open,
            ..HungState::default()
        }
    }

    pub fn place(&self, state: &HungState) -> Placement {
        self.hang.place_when_at(self.shut, state.at)
    }

    pub fn hinge(&self) -> Location {
        let away = self.shut.turn.axes().turn(self.hang.at);
        Location::new(
            self.shut.at.x + away.x,
            self.shut.at.y + away.y,
            self.shut.at.z + away.z,
        )
    }

    pub fn middle(&self, state: &HungState) -> Location {
        let place = self.place(state);
        let away = place.turn.axes().turn(self.middle);
        Location::new(
            place.at.x + away.x,
            place.at.y + away.y,
            place.at.z + away.z,
        )
    }

    pub fn way(&self) -> Location {
        self.shut.turn.axes().turn(self.hang.along)
    }

    fn where_it_is_gripped(&self, state: &HungState) -> Volume {
        let axes = self.place(state).turn.axes();
        let middle = self.middle(state);
        if self.hang.joint == Joint::Hinge {
            return Volume::around(middle, axes, self.half);
        }
        let front = Fx::from_int(WALL_CM);
        let ahead = axes.turn(Location::new(self.half.x - front, Fx::ZERO, Fx::ZERO));
        let middle = Location::new(middle.x + ahead.x, middle.y + ahead.y, middle.z + ahead.z);
        let half = Location::new(front, self.half.y, self.half.z);
        Volume::around(middle, axes, half)
    }

    pub fn stand(&self, row: &Row, physics: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        match row.entity.filter(|it| physics.setup(*it).is_none()) {
            Some(entity) => physics.spawn_hung(entity, self.setup.clone(), self.shut, &self.hang),
            None => Ok(()),
        }
    }

    pub fn share(&self, state: &HungState) -> Fx {
        (state.at / self.hang.opens_to).clamp(Fx::ZERO, Fx::ONE)
    }

    pub fn next(&self, state: &HungState, physics: &PhysicsWorld, entity: Entity) -> Fx {
        let speed = physics.hung_speed(entity).unwrap_or_default();
        let speed = match state.goal {
            Some(true) => speed.max(self.feel().moves_at),
            Some(false) => speed.min(-self.feel().moves_at),
            None => speed,
        };
        let next = state.at + speed * Fx::from_int(2) / Fx::from_int(TICKS_PER_SECOND);
        next.clamp(Fx::ZERO, self.hang.opens_to)
    }
}

pub(crate) fn offer(world: &World, row: &Row, plan: &HungPlan) -> Option<Offer> {
    let state = world.get::<HungState>(row.entity?)?;
    Some(Offer {
        prompt: Prompt::offer(plan.prompt),
        volumes: vec![plan.where_it_is_gripped(state)],
    })
}

pub(crate) fn go_to(world: &mut World, row: &Row, opens: bool, who: Option<Thing>) -> bool {
    let state = row.entity.and_then(|it| world.get_mut::<HungState>(it));
    let Some(state) = state.filter(|it| it.goal.unwrap_or(it.open) != opens) else {
        return false;
    };
    (state.goal, state.by) = (Some(opens), who);
    true
}

pub(crate) struct Moved {
    pub speed: Option<Fx>,
    pub is_blocked: bool,
}

pub(crate) fn step(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    plan: &HungPlan,
    physics: &mut PhysicsWorld,
    moved: &Moved,
) {
    let Some(entity) = row.entity else {
        return;
    };
    let Some(state) = world.get_mut::<HungState>(entity) else {
        return;
    };
    let feel = plan.feel();
    let was = state.at;
    state.at = physics.hung_at(entity).unwrap_or_default();
    let speed = (state.at - was) * Fx::from_int(TICKS_PER_SECOND);
    let is_held = moved.speed.is_some();
    if is_held {
        (state.goal, state.by) = (None, Some(Thing::Player));
    }
    let how_hard = (speed.abs() / feel.a_slam).clamp(Fx::from_ratio(1, 5), Fx::ONE);
    if !state.open && state.at > feel.shuts_itself_from {
        state.open = true;
        let (at, who) = (plan.middle(state), state.by.clone());
        objects.noise_by(who.as_ref(), at, plan.loudness * how_hard);
        objects.sound(&plan.open_sound, at);
        objects.raise(row, "opened", who);
    } else if state.open && state.at <= SHUT {
        state.open = false;
        let (at, who) = (plan.middle(state), state.by.clone());
        objects.noise_by(who.as_ref(), at, plan.loudness * how_hard);
        objects.sound(&plan.shut_sound, at);
        objects.raise(row, "shut", who);
    }
    let is_there = match state.goal {
        Some(true) => state.at >= plan.hang.opens_to - Fx::ONE,
        Some(false) => state.at <= SHUT,
        None => false,
    };
    if is_there {
        state.goal = None;
    }
    let is_latched = !is_held && state.goal.is_none() && !state.open && state.at <= SHUT;
    let limit = if is_latched {
        Fx::ZERO
    } else {
        plan.hang.opens_to
    };
    physics.let_it_open(entity, limit);
    let (speed, gain) = match (moved.speed, state.goal) {
        _ if moved.is_blocked => (Fx::ZERO, HOLDS_STILL),
        (Some(speed), _) => (speed, feel.gain),
        (None, Some(true)) => (feel.moves_at, feel.gain),
        (None, Some(false)) => (-feel.moves_at, feel.gain),
        _ if is_latched => (Fx::ZERO, feel.gain),
        _ if state.at < feel.shuts_itself_from => (feel.shuts_itself_at, feel.gain),
        _ => (Fx::ZERO, feel.friction),
    };
    if moved.is_blocked && physics.hung_speed(entity).is_some_and(|it| it != Fx::ZERO) {
        physics.fling(entity, Fx::ZERO);
    }
    physics.drive(entity, speed, gain);
}

pub(crate) fn keep(world: &World, row: &Row, plan: &HungPlan, done: &mut ObjectProgress) {
    let state = row.entity.and_then(|it| world.get::<HungState>(it));
    let moved = state.filter(|it| it.open != plan.starts_open || it.goal.is_some());
    if let Some(state) = moved {
        let goal = |opens: bool| if opens { Fx::ONE } else { Fx::ZERO };
        done.open = Some(state.open);
        done.share = plan.share(state);
        done.goal = state.goal.map(goal);
        done.by.clone_from(&state.by);
    }
}

pub(crate) fn lay(
    world: &mut World,
    physics: &mut PhysicsWorld,
    row: &Row,
    plan: &HungPlan,
    done: &ObjectProgress,
) {
    let (Some(entity), Some(open)) = (row.entity, done.open) else {
        return;
    };
    let Some(state) = world.get_mut::<HungState>(entity) else {
        return;
    };
    *state = HungState {
        at: plan.hang.opens_to * done.share,
        open,
        goal: done.goal.map(|goal| goal > Fx::ZERO),
        by: done.by.clone(),
    };
    let hang = Hang {
        starts_at: state.at,
        ..plan.hang
    };
    physics.remove_body(entity);
    physics
        .spawn_hung(entity, plan.setup.clone(), plan.shut, &hang)
        .expect("it was hung there when the level was opened");
}
