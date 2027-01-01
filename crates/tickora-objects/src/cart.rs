use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, Entity, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::{
    Axes, Body as Pose, BodySetup, Channel, Mobility, Passenger, Passerby, PhysicalMaterial,
    PhysicsError, PhysicsWorld, Placed, Placement, QueryParams, Rotation, Shape, Struck,
};
use tickora_play::Prompt;
use tickora_script::{Kept, Thing};

use crate::events::{hash_thing, name_of};
use crate::hand::Offer;
use crate::holding::Walk;
use crate::plan::{Body, Plan, Row};
use crate::progress::ObjectProgress;
use crate::rail::{self, OnTrack, length, turn_along};
use crate::sound::Playing;
use crate::stages::Objects;
use crate::volume::Volume;

const TICKS_PER_SECOND: Fx = Fx::from_int(60);
const GRAVITY: Fx = Fx::from_int(981);
const CENTIMETRES_IN_A_METRE: Fx = Fx::from_int(100);
const STANDS_WITHIN: Fx = Fx::from_int(100);
const RAILS_ARE_HIGH: Fx = Fx::from_int(6);
const AXLES_AT: Fx = Fx::from_raw(Fx::ONE.raw() / 10 * 3);
const WALL: Fx = Fx::from_int(5);
const MOST_CLEAR: Fx = Fx::from_int(14);
const LOOKS_AHEAD: Fx = Fx::from_int(2);
const SHRUNK: Fx = Fx::ONE;
const ROLLS_FROM: Fx = Fx::ONE;
const HARD_BUMP: Fx = Fx::from_int(30);
const FREE_AGAIN_AFTER: u32 = 30;
const TICKS_BETWEEN_NOISES: u32 = 20;
const HEARD_TO: Fx = Fx::from_int(2_400);
const LIES_ABOVE: Fx = Fx::from_int(150);
const HIS_ARMS: Fx = Fx::from_int(45);
const HIS_PUSH: Fx = Fx::from_int(300);
const HIS_PULL: Fx = Fx::from_int(700);
const HIS_HEIGHT: Fx = Fx::from_int(150);
const HAND_FOLLOWS: Fx = Fx::from_int(10);
const HAND_REACHES: Fx = Fx::from_int(110);
pub(crate) const FASTEST_BY_HAND: Fx = Fx::from_int(200);

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CartState {
    pub at: OnTrack,
    pub speed: Fx,
    pub push: Fx,
    pub braked: bool,
    pub moves: bool,
    pub at_end: bool,
    pub ticks_free: u32,
    pub ticks: u32,
    pub by: Option<Thing>,
}

#[derive(Clone, Debug)]
pub(crate) struct CartPlan {
    setup: BodySetup,
    half: Location,
    clear: Fx,
    weight: Fx,
    slows: Fx,
    brakes: Fx,
    fastest: Fx,
    shove: Fx,
    loudness: Fx,
    by_hand: bool,
    starts_braked: bool,
    start_sound: String,
    moving_sound: String,
    stop_sound: String,
    bump_sound: String,
    stands_at: Option<OnTrack>,
    is_turned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnWheels {
    pub id: String,
    pub at: Location,
    pub turn: [Fx; 3],
}

impl Component for CartState {
    const NAME: &'static str = "cart";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.at.bit);
        for part in [self.at.along, self.speed, self.push] {
            part.hash_into(hasher);
        }
        for flag in [self.braked, self.moves, self.at_end] {
            hasher.write_bool(flag);
        }
        hasher.write_u32(self.ticks_free);
        hasher.write_u32(self.ticks);
        hash_thing(hasher, self.by.as_ref());
    }

    fn fields(&self) -> Fields {
        vec![
            ("bit", FieldValue::Int(self.at.bit.into())),
            ("along", FieldValue::Fx(self.at.along)),
            ("speed", FieldValue::Fx(self.speed)),
            ("braked", FieldValue::Bool(self.braked)),
            ("moves", FieldValue::Bool(self.moves)),
            (
                "by",
                FieldValue::Text(self.by.as_ref().map(name_of).unwrap_or_default()),
            ),
        ]
    }
}

fn minus(a: Location, b: Location) -> Location {
    Location::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn plus(a: Location, b: Location) -> Location {
    Location::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

fn times(a: Location, share: Fx) -> Location {
    Location::new(a.x * share, a.y * share, a.z * share)
}

fn dot(a: Location, b: Location) -> Fx {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn part(half: Location, middle: Location) -> Placed {
    Placed {
        shape: Shape::Box { half },
        place: Placement::at(middle),
    }
}

fn shapes(half: Location, clear: Fx, is_flat: bool) -> Vec<Placed> {
    let two = Fx::from_int(2);
    let high = half.z * two - clear;
    let none = Fx::ZERO;
    if is_flat {
        let middle = Location::new(none, none, clear + high / two);
        return vec![part(Location::new(half.x, half.y, high / two), middle)];
    }
    let thin = WALL / two;
    let up = clear + high / two;
    let bed = part(
        Location::new(half.x, half.y, thin),
        Location::new(none, none, clear + thin),
    );
    let walls = [Fx::ONE, -Fx::ONE].into_iter().flat_map(|side| {
        let ahead = part(
            Location::new(thin, half.y, high / two),
            Location::new((half.x - thin) * side, none, up),
        );
        let aside = part(
            Location::new(half.x, thin, high / two),
            Location::new(none, (half.y - thin) * side, up),
        );
        [ahead, aside]
    });
    [bed].into_iter().chain(walls).collect()
}

impl CartPlan {
    pub fn new(row: &Row) -> CartPlan {
        let two = Fx::from_int(2);
        let [x, y, z] = row.size().map(|side| side.to_fx() / two);
        let half = Location::new(x, y, z);
        let clear = (z * two / Fx::from_int(3)).min(MOST_CLEAR);
        CartPlan {
            setup: BodySetup {
                mobility: Mobility::Kinematic,
                material: PhysicalMaterial::known("metal").unwrap_or_default(),
                ..BodySetup::fixed(shapes(half, clear, row.text("shape") == "flat"))
            },
            half,
            clear,
            weight: row.number("weight").to_fx(),
            slows: row.number("slows").to_fx(),
            brakes: row.number("brakes").to_fx(),
            fastest: row.number("fastest").to_fx(),
            shove: row.number("shove").to_fx(),
            loudness: row.share("loudness"),
            by_hand: row.flag("by_hand"),
            starts_braked: row.flag("starts_braked"),
            start_sound: row.text("start_sound"),
            moving_sound: row.text("moving_sound"),
            stop_sound: row.text("stop_sound"),
            bump_sound: row.text("bump_sound"),
            stands_at: None,
            is_turned: false,
        }
    }

    pub fn half(&self) -> Location {
        self.half
    }

    pub fn is_on_a_track(&self) -> bool {
        self.stands_at.is_some()
    }

    fn axle(&self) -> Fx {
        self.half.x * Fx::from_int(2) * AXLES_AT
    }

    fn sign(&self) -> Fx {
        if self.is_turned { -Fx::ONE } else { Fx::ONE }
    }

    pub fn stand_on(&mut self, track: &rail::Track, row: (Location, [Fx; 3])) {
        let (at, turn) = row;
        let Some(mut stands) = track.nearest(at, STANDS_WITHIN) else {
            return;
        };
        let aside = |_: usize| false;
        for way in [self.axle(), -self.axle()] {
            let left = track.roll(&stands, way, aside).left;
            let back = if way > Fx::ZERO { -left } else { left };
            if left > Fx::ZERO {
                stands = track.roll(&stands, back, aside).to;
            }
        }
        let arrow = Axes::from_degrees(Fx::ZERO, turn[1], Fx::ZERO).forward;
        let ahead = track.roll(&stands, self.axle(), aside).to;
        let behind = track.roll(&stands, -self.axle(), aside).to;
        let way = minus(track.at(&ahead), track.at(&behind));
        self.is_turned = dot(way, arrow) < Fx::ZERO;
        self.stands_at = Some(stands);
    }

    pub fn at_start(&self) -> CartState {
        CartState {
            at: self.stands_at.unwrap_or_default(),
            braked: self.starts_braked,
            ticks_free: FREE_AGAIN_AFTER,
            ..CartState::default()
        }
    }

    fn place(&self, track: &rail::Track, at: &OnTrack, aside: impl Fn(usize) -> bool) -> Placement {
        let ahead = track.at(&track.roll(at, self.axle(), &aside).to);
        let behind = track.at(&track.roll(at, -self.axle(), &aside).to);
        let two = Fx::from_int(2);
        let way = times(minus(ahead, behind), self.sign());
        let turn = turn_along(way);
        let up = times(turn.axes().up, RAILS_ARE_HIGH);
        let middle = times(plus(ahead, behind), Fx::ONE / two);
        Placement {
            at: plus(middle, up),
            turn,
        }
    }

    pub fn place_at_start(&self, track: &rail::Track, row: &Row) -> Placement {
        match &self.stands_at {
            Some(at) => self.place(track, at, |_| false),
            None => Placement {
                at: row.at,
                turn: Rotation::from_degrees(Fx::ZERO, row.turn[1], Fx::ZERO),
            },
        }
    }

    pub fn pose_at_start(&self, track: &rail::Track, row: &Row) -> Pose {
        Pose {
            place: self.place_at_start(track, row),
            velocity: Location::default(),
            spin: Location::default(),
            asleep: false,
        }
    }

    pub fn stand(
        &self,
        world: &World,
        row: &Row,
        physics: &mut PhysicsWorld,
    ) -> Result<(), PhysicsError> {
        let missing = row.entity.filter(|it| physics.setup(*it).is_none());
        let Some((entity, pose)) = missing.and_then(|it| Some((it, world.get::<Pose>(it)?))) else {
            return Ok(());
        };
        physics.spawn_body(entity, self.setup.clone(), pose.place)
    }

    fn volume(&self, place: &Placement) -> Volume {
        let axes = place.turn.axes();
        let middle = plus(place.at, times(axes.up, self.half.z));
        Volume::around(middle, axes, self.half)
    }
}

fn state<'a>(world: &'a World, row: &Row) -> Option<&'a CartState> {
    world.get::<CartState>(row.entity?)
}

fn carts(plan: &Plan) -> impl Iterator<Item = (&Row, &CartPlan)> {
    plan.rows.iter().filter_map(|row| match &row.body {
        Body::Cart(cart) if cart.is_on_a_track() => Some((row, cart.as_ref())),
        _ => None,
    })
}

pub(crate) fn stands_over(plan: &Plan, world: &World, node: usize) -> bool {
    carts(plan).any(|(row, cart)| {
        let Some(state) = state(world, row) else {
            return false;
        };
        let aside = |node: usize| rail::is_aside(plan, world, node);
        [cart.axle(), -cart.axle()].into_iter().any(|way| {
            let rolled = plan.track.roll(&state.at, way, aside);
            rolled.passed.iter().any(|passed| passed.node == node)
        })
    })
}

pub(crate) fn covers(plan: &Plan, world: &World, cell: &rail::Cell) -> bool {
    carts(plan).any(|(row, cart)| {
        let at = row.entity.and_then(|it| world.get::<Pose>(it));
        at.is_some_and(|pose| {
            let reach = cell.half + cart.half.x;
            length(minus(pose.place.at, cell.middle)) < reach
        })
    })
}

pub(crate) fn offer(world: &World, row: &Row, plan: &CartPlan) -> Option<Offer> {
    let pose = world.get::<Pose>(row.entity?)?;
    (plan.by_hand && plan.is_on_a_track()).then(|| Offer {
        prompt: Prompt::offer("take hold"),
        volumes: vec![plan.volume(&pose.place)],
    })
}

pub(crate) fn act(
    world: &mut World,
    row: &Row,
    plan: &CartPlan,
    action: &str,
    who: Option<Thing>,
) -> Result<bool, &'static str> {
    if !plan.is_on_a_track() {
        return Err("it stands on no track");
    }
    let Some(state) = row.entity.and_then(|it| world.get_mut::<CartState>(it)) else {
        return Ok(false);
    };
    let speed = match action {
        "brake" => return Ok(!std::mem::replace(&mut state.braked, true)),
        "release" => return Ok(std::mem::replace(&mut state.braked, false)),
        "shove_back" => -plan.shove * plan.sign(),
        _ => plan.shove * plan.sign(),
    };
    state.speed = speed;
    state.by = who;
    Ok(true)
}

pub(crate) fn answer(world: &World, row: &Row, plan: &CartPlan, reading: &str) -> Option<Kept> {
    let state = state(world, row)?;
    Some(match reading {
        "is_moving" => Kept::Flag(state.moves),
        "is_braked" => Kept::Flag(state.braked),
        "speed" => {
            let speed = state.speed * plan.sign() * Fx::from_int(100);
            Kept::Hundredths(speed.floor_to_int())
        }
        _ => return None,
    })
}

pub(crate) fn playing<'a>(world: &World, row: &'a Row, plan: &'a CartPlan) -> Option<Playing<'a>> {
    let state = state(world, row)?;
    let pose = world.get::<Pose>(row.entity?)?;
    (state.moves && !plan.moving_sound.is_empty()).then_some(Playing {
        id: &row.id,
        file: &plan.moving_sound,
        at: pose.place.at,
        volume: Fx::ONE,
        subtitle: "",
        is_speech: false,
        reach: HEARD_TO,
        is_loop: true,
        ticks_played: state.ticks,
    })
}

pub(crate) fn keep(
    plan: &Plan,
    world: &World,
    row: &Row,
    cart: &CartPlan,
    done: &mut ObjectProgress,
) {
    let Some(state) = state(world, row).filter(|_| cart.is_on_a_track()) else {
        return;
    };
    done.locked = (state.braked != cart.starts_braked).then_some(state.braked);
    if cart.stands_at != Some(state.at) {
        done.rails = plan.track.ends_of(&state.at).map(str::to_string).to_vec();
        done.share = state.at.along;
    }
}

pub(crate) fn lay(
    plan: &Plan,
    (world, physics): (&mut World, &mut PhysicsWorld),
    row: &Row,
    cart: &CartPlan,
    done: &ObjectProgress,
) {
    let Some(entity) = row.entity.filter(|_| cart.is_on_a_track()) else {
        return;
    };
    let bit = match done.rails.as_slice() {
        [from, to] => plan.track.bit_between([from, to]),
        _ => None,
    };
    let at = bit.map(|bit| OnTrack {
        bit,
        along: done.share,
    });
    let at = at.filter(|at| plan.track.holds(at));
    let Some(state) = world.get_mut::<CartState>(entity) else {
        return;
    };
    state.braked = done.locked.unwrap_or(state.braked);
    let Some(at) = at else {
        return;
    };
    state.at = at;
    let place = cart.place(&plan.track, &at, |node| rail::is_aside(plan, world, node));
    if let Some(pose) = world.get_mut::<Pose>(entity) {
        pose.place = place;
    }
    physics.remove_body(entity);
    cart.stand(world, row, physics)
        .expect("it stood there when the level was opened");
}

enum Meets {
    Nothing,
    Wall(Option<Thing>),
    Weight { entity: Entity, mass: Fx, speed: Fx },
}

struct Ride<'a> {
    plan: &'a Plan,
    cart: &'a CartPlan,
    entity: Entity,
    way: Location,
    now: Placement,
    ahead: Placement,
}

impl Ride<'_> {
    fn carries(&self, feet: Location) -> bool {
        let over = [Fx::ZERO, LIES_ABOVE];
        self.cart.volume(&self.now).is_near(feet, Fx::ZERO, over)
    }

    fn touched(&self, physics: &PhysicsWorld, place: &Placement) -> Vec<Struck> {
        let two = Fx::from_int(2);
        let tall = (self.cart.half.z * two - self.cart.clear) / two;
        let less = |side: Fx| (side - SHRUNK).max(SHRUNK);
        let half = self.cart.half;
        let axes = place.turn.axes();
        let middle = plus(place.at, times(axes.up, self.cart.clear + tall));
        let shape = Shape::Box {
            half: Location::new(half.x, less(half.y), less(tall)),
        };
        let ignore = [self.entity];
        let params = QueryParams {
            ignore: &ignore,
            ..QueryParams::on(Channel::Bodies)
        };
        let place = Placement {
            at: middle,
            turn: place.turn,
        };
        physics.overlap(&shape, place, &params).unwrap_or_default()
    }

    fn runs_into_somebody(&self, who: &Passerby) -> bool {
        let volume = self.cart.volume(&self.ahead);
        let middle = volume.middle();
        let is_before_it =
            dot(minus(who.feet, middle), self.way) > self.cart.half.x / Fx::from_int(2);
        is_before_it
            && !self.carries(who.feet)
            && volume.is_near(who.feet, who.radius, [who.height, Fx::ZERO])
    }

    fn meets(
        &self,
        world: &World,
        physics: &PhysicsWorld,
        people: &[(Option<Thing>, Passerby)],
        speed: Fx,
    ) -> Meets {
        let person = people.iter().find(|(_, who)| self.runs_into_somebody(who));
        if let Some((who, _)) = person {
            return Meets::Wall(who.clone());
        }
        let mut before: Option<Vec<Struck>> = None;
        let mut heaviest = Meets::Nothing;
        for struck in self.touched(physics, &self.ahead) {
            let Struck::Body(entity) = struck else {
                let before = before.get_or_insert_with(|| self.touched(physics, &self.now));
                if before.contains(&struck) {
                    continue;
                }
                return Meets::Wall(None);
            };
            let other = self.plan.rows.iter().find(|row| row.entity == Some(entity));
            let weighs = match other.map(|row| (row, &row.body)) {
                Some((row, Body::Cart(cart))) => {
                    let speed = state(world, row).map_or(Fx::ZERO, |it| it.speed);
                    let way = world.get::<Pose>(entity).map(|pose| {
                        let ahead = pose.place.turn.axes().forward;
                        dot(times(ahead, cart.sign() * speed), self.way)
                    });
                    Some((cart.weight, way.unwrap_or_default()))
                }
                _ => {
                    let setup = physics.setup(entity);
                    let loose = setup.filter(|it| it.mobility == Mobility::Dynamic);
                    let body = physics.body(entity);
                    if body.is_some_and(|it| loose.is_some() && self.carries(it.place.at)) {
                        continue;
                    }
                    loose
                        .zip(body)
                        .map(|(setup, body)| (setup.mass, dot(body.velocity, self.way)))
                }
            };
            let Some((mass, along)) = weighs else {
                let before = before.get_or_insert_with(|| self.touched(physics, &self.now));
                if before.contains(&struck) {
                    continue;
                }
                return Meets::Wall(other.map(|row| Thing::Object(row.id.clone())));
            };
            let is_heavier = match &heaviest {
                Meets::Weight { mass: most, .. } => mass > *most,
                _ => true,
            };
            if along < speed / Fx::from_int(2) && is_heavier {
                let speed = along;
                heaviest = Meets::Weight {
                    entity,
                    mass,
                    speed,
                };
            }
        }
        heaviest
    }
}

fn towards_rest(speed: Fx, by: Fx) -> Fx {
    if speed > Fx::ZERO {
        (speed - by).max(Fx::ZERO)
    } else {
        (speed + by).min(Fx::ZERO)
    }
}

fn give_speed(
    plan: &Plan,
    (world, physics): (&mut World, &mut PhysicsWorld),
    entity: Entity,
    way: Location,
    speed: Fx,
) -> Result<(), PhysicsError> {
    let other = carts(plan).find(|(row, _)| row.entity == Some(entity));
    if let Some((_, cart)) = other {
        let ahead = world.get::<Pose>(entity).map(|it| it.place.turn.axes());
        let ahead = ahead.map_or(Fx::ONE, |axes| dot(axes.forward, way) * cart.sign());
        if let Some(state) = world.get_mut::<CartState>(entity) {
            state.speed = if ahead > Fx::ZERO { speed } else { -speed };
        }
        return Ok(());
    }
    let Some(body) = physics.body(entity) else {
        return Ok(());
    };
    let gain = speed - dot(body.velocity, way);
    physics.set_speeds(entity, plus(body.velocity, times(way, gain)), body.spin)
}

fn drive(
    objects: &mut Objects,
    (world, physics): (&mut World, &mut PhysicsWorld),
    plan: &Plan,
    (row, cart): (&Row, &CartPlan),
    people: &[(Option<Thing>, Passerby)],
) -> Result<(), PhysicsError> {
    let (Some(entity), Some(mut it)) = (row.entity, state(world, row).cloned()) else {
        return Ok(());
    };
    let track = &plan.track;
    let before = it.clone();
    let now = cart.place(track, &it.at, |node| rail::is_aside(plan, world, node));
    let ahead = times(now.turn.axes().forward, cart.sign());
    let push = std::mem::take(&mut it.push);
    if row.is_on(world) {
        let gain = push * CENTIMETRES_IN_A_METRE / cart.weight - GRAVITY * ahead.z;
        let brakes = if it.braked { cart.brakes } else { Fx::ZERO };
        let speed = it.speed + gain / TICKS_PER_SECOND;
        let speed = towards_rest(speed, (cart.slows + brakes) / TICKS_PER_SECOND);
        it.speed = speed.clamp(-cart.fastest, cart.fastest);
    } else {
        it.speed = Fx::ZERO;
    }
    let mut bump = None;
    let mut reached_end = false;
    let mut passed = Vec::new();
    let mut goal = now;
    if it.speed != Fx::ZERO {
        let sign = if it.speed > Fx::ZERO {
            Fx::ONE
        } else {
            -Fx::ONE
        };
        let aside = |node: usize| rail::is_aside(plan, world, node);
        let by = it.speed / TICKS_PER_SECOND;
        let lead = track.roll(&it.at, by + cart.axle() * sign, aside);
        let room = by.abs() - lead.left;
        reached_end = lead.left > Fx::ZERO;
        let by = room.max(Fx::ZERO) * sign;
        let rolled = track.roll(&it.at, by, aside);
        let farther = track.roll(&rolled.to, LOOKS_AHEAD * sign, aside);
        let ride = Ride {
            plan,
            cart,
            entity,
            way: times(ahead, sign),
            now,
            ahead: cart.place(track, &farther.to, aside),
        };
        let fast = it.speed.abs();
        let meets = ride.meets(world, physics, people, fast);
        let trailed: Vec<(usize, bool)> = lead
            .passed
            .iter()
            .filter_map(|passed| Some((passed.node, passed.came_from_aside?)))
            .collect();
        match meets {
            Meets::Nothing => {
                goal = cart.place(track, &rolled.to, aside);
                it.at = rolled.to;
                passed.extend(rolled.passed);
                if reached_end {
                    bump = (fast > HARD_BUMP).then_some((fast, None));
                    it.speed = Fx::ZERO;
                }
            }
            Meets::Wall(who) => {
                bump = Some((fast, who));
                reached_end = false;
                it.speed = Fx::ZERO;
            }
            Meets::Weight {
                entity: other,
                mass,
                speed,
            } => {
                let shared = (cart.weight * fast + mass * speed) / (cart.weight + mass);
                let shared = shared.max(Fx::ZERO);
                bump = Some((fast - speed, None));
                reached_end = false;
                it.speed = shared * sign;
                let way = ride.way;
                give_speed(plan, (&mut *world, &mut *physics), other, way, shared)?;
            }
        }
        for (node, side) in trailed {
            if let Some(rail) = plan.row(track.name_of(node)) {
                rail::set(objects, world, rail, side, None);
            }
        }
    }
    let body = physics.body(entity).ok_or(PhysicsError::Unknown)?;
    if goal != now || it.speed != Fx::ZERO {
        physics.glide(entity, goal)?;
    } else if body.velocity != Location::default() || body.spin != Location::default() {
        physics.set_speeds(entity, Location::default(), Location::default())?;
    }
    let was_free = before.ticks_free >= FREE_AGAIN_AFTER;
    it.ticks_free = if bump.is_some() {
        0
    } else {
        before.ticks_free.saturating_add(1).min(FREE_AGAIN_AFTER)
    };
    it.moves = it.speed.abs() > ROLLS_FROM || goal != now;
    it.ticks = if it.moves {
        before.ticks.saturating_add(1)
    } else {
        0
    };
    let stays_at_the_end = before.at_end && !it.moves;
    it.at_end = reached_end || stays_at_the_end;
    tell(
        objects,
        plan,
        (row, cart),
        (&before, &it),
        (bump, was_free),
        &passed,
        goal.at,
    );
    if !it.moves {
        it.by = None;
    }
    if let Some(kept) = world.get_mut::<CartState>(entity) {
        *kept = it;
    }
    Ok(())
}

fn tell(
    objects: &mut Objects,
    plan: &Plan,
    (row, cart): (&Row, &CartPlan),
    (before, now): (&CartState, &CartState),
    (bump, was_free): (Option<(Fx, Option<Thing>)>, bool),
    passed: &[rail::Passed],
    at: Location,
) {
    let by = now.by.clone();
    let loud = |speed: Fx| cart.loudness * (speed / cart.fastest).clamp(Fx::ZERO, Fx::ONE);
    if now.moves && !before.moves {
        objects.raise(row, "started", by.clone());
        objects.sound(&cart.start_sound, at);
    }
    for node in passed {
        if let Some(rail) = plan.row(plan.track.name_of(node.node)) {
            objects.raise(rail, "passed", Some(Thing::Object(row.id.clone())));
        }
    }
    if now.moves && now.ticks % TICKS_BETWEEN_NOISES == 1 {
        objects.noise_by(by.as_ref(), at, loud(now.speed.abs()));
    }
    if let Some((speed, who)) = bump.filter(|(speed, _)| was_free && *speed > HARD_BUMP) {
        objects.raise(row, "bumped", who);
        objects.noise_by(by.as_ref(), at, loud(speed));
        let strength = (speed / cart.fastest).sqrt();
        let strength = strength.clamp(Fx::from_ratio(1, 5), Fx::ONE);
        objects.sound_of_strength(&cart.bump_sound, at, strength);
    }
    if now.at_end && !before.at_end {
        objects.raise(row, "reached_end", by.clone());
    }
    if before.moves && !now.moves {
        objects.raise(row, "stopped", by);
        objects.sound(&cart.stop_sound, at);
    }
}

impl Objects {
    pub(crate) fn has_carts(&self) -> bool {
        carts(&self.plan()).next().is_some()
    }

    pub(crate) fn drive_carts(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
        passenger: Option<Passenger>,
    ) -> Result<(), PhysicsError> {
        if !self.has_carts() {
            return Ok(());
        }
        let plan = self.plan();
        let him = passenger.map(|him| {
            let size = him.movement.size;
            let who = Passerby {
                feet: him.feet,
                radius: him.tuning.radius,
                height: him.tuning.height(size),
            };
            (Some(Thing::Player), who)
        });
        let others = self.creatures_standing(world).into_iter();
        let others = others.map(|(id, who)| (Some(Thing::Object(id)), who));
        let people: Vec<(Option<Thing>, Passerby)> = him.into_iter().chain(others).collect();
        for cart in carts(&plan) {
            let open = (&mut *world, &mut *physics);
            drive(self, open, &plan, cart, &people)?;
        }
        Ok(())
    }

    pub(crate) fn lean_on_the_carts(&self, world: &mut World, walk: &Walk) {
        if walk.wanted == Location::default() {
            return;
        }
        let held = self.in_his_hand();
        for (row, cart) in carts(&self.plan()) {
            let Some(pose) = row.entity.and_then(|it| world.get::<Pose>(it)) else {
                continue;
            };
            if held == Some(row.id.as_str()) {
                continue;
            }
            let volume = cart.volume(&pose.place);
            let forward = pose.place.turn.axes().forward;
            let away = dot(minus(walk.feet, volume.middle()), forward);
            let is_at_an_end = away.abs() > cart.half.x
                && volume.is_near(walk.feet, HIS_ARMS, [HIS_HEIGHT, Fx::ZERO]);
            let wanted = dot(walk.wanted, forward);
            let goes_to_it = (wanted > Fx::ZERO) == (away < Fx::ZERO);
            if !is_at_an_end || !goes_to_it {
                continue;
            }
            let Some(state) = row.entity.and_then(|it| world.get_mut::<CartState>(it)) else {
                continue;
            };
            let missing = wanted - state.speed * cart.sign();
            let is_short = (missing > Fx::ZERO) == (wanted > Fx::ZERO);
            if is_short {
                let needed = missing * HAND_FOLLOWS * cart.weight / CENTIMETRES_IN_A_METRE;
                state.push += needed.clamp(-HIS_PUSH, HIS_PUSH) * cart.sign();
                state.by = Some(Thing::Player);
            }
        }
    }

    pub(crate) fn pull_the_cart(&self, world: &mut World, row: &Row, walk: &Walk) -> bool {
        let Body::Cart(cart) = &row.body else {
            return false;
        };
        let Some(pose) = row.entity.and_then(|it| world.get::<Pose>(it)) else {
            return false;
        };
        let volume = cart.volume(&pose.place);
        if !volume.is_near(walk.feet, HAND_REACHES, [HIS_HEIGHT, Fx::ZERO]) {
            return false;
        }
        let forward = pose.place.turn.axes().forward;
        let most = FASTEST_BY_HAND;
        let wanted = dot(walk.wanted, forward).clamp(-most, most);
        if let Some(state) = row.entity.and_then(|it| world.get_mut::<CartState>(it)) {
            let missing = wanted - state.speed * cart.sign();
            let needed = missing * HAND_FOLLOWS * cart.weight / CENTIMETRES_IN_A_METRE;
            state.push += needed.clamp(-HIS_PULL, HIS_PULL) * cart.sign();
            state.by = Some(Thing::Player);
        }
        true
    }

    pub fn carts(&self, world: &World) -> Vec<OnWheels> {
        let plan = self.plan();
        let rows = plan.rows.iter().filter(|row| match &row.body {
            Body::Cart(_) => true,
            Body::Loose(loose) => loose.wheels.is_some(),
            _ => false,
        });
        let shown = rows.filter(|row| row.text("model").is_empty());
        let shown = shown.filter_map(|row| {
            let place = world.get::<Pose>(row.entity?)?.place;
            Some(OnWheels {
                id: row.id.clone(),
                at: place.at,
                turn: place.turn.to_degrees(),
            })
        });
        shown.collect()
    }
}
