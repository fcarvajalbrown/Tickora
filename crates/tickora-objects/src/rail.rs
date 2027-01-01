use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::{Axes, Rotation};
use tickora_project::{Kinds, Level, Object, RAIL, Value, Warning};
use tickora_script::{Kept, Thing};

use crate::cart;
use crate::no_go::NoGoPlan;
use crate::plan::{Body, Plan, Row};
use crate::progress::ObjectProgress;
use crate::stages::Objects;
use crate::volume::Volume;
use crate::winch::WinchPlan;

const PARTS_OF_A_BEND: i64 = 12;
const STRAIGHT: Fx = Fx::from_raw(Fx::ONE.raw() / 20);
const CELL_CM: i32 = 80;
const CREATURES_KEEP_OFF: Fx = Fx::from_int(200);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RailState {
    pub is_aside: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnTrack {
    pub bit: u32,
    pub along: Fx,
}

#[derive(Clone, Debug)]
struct Rail {
    id: String,
    at: Location,
    ways: [String; 2],
    is_drawn: bool,
}

#[derive(Clone, Debug)]
struct Node {
    row: String,
    ways_out: Vec<usize>,
    ways_in: Vec<usize>,
    is_drawn: bool,
}

#[derive(Clone, Debug)]
struct Bit {
    from: usize,
    to: usize,
    points: Vec<Location>,
    far: Vec<Fx>,
}

#[derive(Clone, Debug)]
pub(crate) struct Cell {
    pub row: String,
    pub middle: Location,
    pub half: Fx,
    pub area: NoGoPlan,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Track {
    nodes: Vec<Node>,
    bits: Vec<Bit>,
    pub cells: Vec<Cell>,
    pub warnings: Vec<(String, &'static str)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Rolled {
    pub to: OnTrack,
    pub left: Fx,
    pub passed: Vec<Passed>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Passed {
    pub node: usize,
    pub came_from_aside: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackDrawn {
    pub id: String,
    pub points: Vec<Location>,
}

impl Component for RailState {
    const NAME: &'static str = "rail";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.is_aside);
    }

    fn fields(&self) -> Fields {
        vec![("is_aside", FieldValue::Bool(self.is_aside))]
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

pub(crate) fn length(a: Location) -> Fx {
    dot(a, a).sqrt()
}

fn unit(a: Location) -> Location {
    let long = length(a);
    if long == Fx::ZERO {
        a
    } else {
        times(a, Fx::ONE / long)
    }
}

fn flat(a: Location) -> Location {
    Location::new(a.x, a.y, Fx::ZERO)
}

fn bend(from: Location, to: Location, leaves: Location, arrives: Location) -> Vec<Location> {
    let chord = flat(minus(to, from));
    let far = length(chord);
    let way = unit(chord);
    let is_straight = |other: Location| length(minus(way, other)) < STRAIGHT;
    if far < Fx::ONE || is_straight(leaves) && is_straight(arrives) {
        return vec![from, to];
    }
    let (leaves, arrives) = (times(leaves, far), times(arrives, far));
    let mut points: Vec<Location> = (0..=PARTS_OF_A_BEND)
        .map(|part| {
            let t = Fx::from_ratio(part, PARTS_OF_A_BEND);
            let (two, three) = (Fx::from_int(2), Fx::from_int(3));
            let (t2, t3) = (t * t, t * t * t);
            let along = [
                times(chord, three * t2 - two * t3),
                times(leaves, t3 - two * t2 + t),
                times(arrives, t3 - t2),
            ];
            along.into_iter().fold(from, plus)
        })
        .collect();
    let steps = points.windows(2).map(|two| length(minus(two[1], two[0])));
    let steps: Vec<Fx> = steps.collect();
    let whole = steps.iter().fold(Fx::ZERO, |sum, step| sum + *step);
    let mut gone = Fx::ZERO;
    for (point, step) in points.iter_mut().skip(1).zip(steps) {
        gone += step;
        point.z = from.z + (to.z - from.z) * (gone / whole);
    }
    if let Some(last) = points.last_mut() {
        *last = to;
    }
    points
}

impl Bit {
    fn new(from: usize, to: usize, points: Vec<Location>) -> Bit {
        let mut far = vec![Fx::ZERO];
        for two in points.windows(2) {
            let before = far[far.len() - 1];
            far.push(before + length(minus(two[1], two[0])));
        }
        Bit {
            from,
            to,
            points,
            far,
        }
    }

    fn long(&self) -> Fx {
        self.far[self.far.len() - 1]
    }

    fn at(&self, along: Fx) -> Location {
        let last = self.points.len() - 2;
        let part = self.far[1..].iter().position(|far| along <= *far);
        let part = part.unwrap_or(last).min(last);
        let (start, end) = (self.far[part], self.far[part + 1]);
        let share = ((along - start) / (end - start).max(Fx::EPSILON)).clamp(Fx::ZERO, Fx::ONE);
        let [from, to] = [self.points[part], self.points[part + 1]];
        plus(from, times(minus(to, from), share))
    }
}

impl Track {
    pub fn of_rows(rows: &[Row]) -> Track {
        let rails = rows.iter().filter(|row| matches!(row.body, Body::Rail));
        let rails: Vec<Rail> = rails
            .map(|row| Rail {
                id: row.id.clone(),
                at: row.at,
                ways: [row.text("next"), row.text("other_way")],
                is_drawn: row.flag("drawn"),
            })
            .collect();
        let mut track = Track::of(&rails);
        let has_carts = rows.iter().any(|row| matches!(row.body, Body::Cart(_)));
        if has_carts {
            track.divide(rows);
        }
        track
    }

    fn of(rails: &[Rail]) -> Track {
        let place = (0..).zip(rails).map(|(at, it)| (it.id.as_str(), at));
        let place: BTreeMap<&str, usize> = place.collect();
        let mut ways: Vec<(usize, usize)> = Vec::new();
        for (from, rail) in rails.iter().enumerate() {
            for to in rail.ways.iter().filter_map(|to| place.get(to.as_str())) {
                let way = (from, *to);
                if rails[*to].at != rail.at && !ways.contains(&way) {
                    ways.push(way);
                }
            }
        }
        let where_to = |node: usize, end: fn(&(usize, usize)) -> usize| {
            let ways = ways.iter().enumerate();
            let here = ways.filter(|(_, way)| end(way) == node);
            here.map(|(index, _)| index).collect()
        };
        let nodes = rails.iter().enumerate().map(|(node, rail)| Node {
            row: rail.id.clone(),
            ways_out: where_to(node, |way| way.0),
            ways_in: where_to(node, |way| way.1),
            is_drawn: rail.is_drawn,
        });
        let mut track = Track {
            nodes: nodes.collect(),
            ..Track::default()
        };
        let heading = |node: usize| {
            let at = rails[node].at;
            let before = ways.iter().find(|(_, to)| *to == node);
            let after = ways.iter().find(|(from, _)| *from == node);
            let came = before.map(|(from, _)| unit(flat(minus(at, rails[*from].at))));
            let goes = after.map(|(_, to)| unit(flat(minus(rails[*to].at, at))));
            match (came, goes) {
                (Some(came), Some(goes)) => unit(plus(came, goes)),
                (one, other) => one.or(other).unwrap_or_default(),
            }
        };
        for (from, to) in &ways {
            let points = bend(rails[*from].at, rails[*to].at, heading(*from), heading(*to));
            track.bits.push(Bit::new(*from, *to, points));
        }
        track.look_for_faults();
        track
    }

    fn look_for_faults(&mut self) {
        for node in &self.nodes {
            let (out, into) = (node.ways_out.len(), node.ways_in.len());
            let reason = if out > 1 && into > 1 {
                "is a switch on both sides: one track may come in where two go out"
            } else if into > 2 {
                "has more than two tracks that come in; a cart that rolls back takes one of two"
            } else if out + into == 0 {
                "joins no other rail, so no cart can stand on it"
            } else {
                continue;
            };
            self.warnings.push((node.row.clone(), reason));
        }
    }

    fn divide(&mut self, rows: &[Row]) {
        let carts = rows.iter().filter_map(|row| match &row.body {
            Body::Cart(cart) => Some(cart.half().y),
            _ => None,
        });
        let wide = carts.max().unwrap_or_default();
        for bit in &self.bits {
            let count = (bit.long() / Fx::from_int(CELL_CM)).floor_to_int() + 1;
            let half = bit.long() / Fx::from_int(2 * count as i32);
            for index in 0..count {
                let along = half * Fx::from_int(2 * index as i32 + 1);
                let middle = bit.at(along);
                let way = minus(bit.at(along + half), bit.at(along - half));
                let axes = along_the_track(way);
                let tall = CREATURES_KEEP_OFF / Fx::from_int(2);
                let up = Location::new(middle.x, middle.y, middle.z + tall);
                let size = Location::new(half, wide, tall);
                self.cells.push(Cell {
                    row: self.nodes[bit.from].row.clone(),
                    middle,
                    half,
                    area: NoGoPlan::around(Volume::around(up, axes, size)),
                });
            }
        }
    }

    pub fn nearest(&self, at: Location, within: Fx) -> Option<OnTrack> {
        let mut best: Option<(Fx, OnTrack)> = None;
        for (index, bit) in self.bits.iter().enumerate() {
            for part in 0..bit.points.len() - 1 {
                let (from, to) = (bit.points[part], bit.points[part + 1]);
                let long = bit.far[part + 1] - bit.far[part];
                let way = unit(minus(to, from));
                let along = dot(minus(at, from), way).clamp(Fx::ZERO, long);
                let away = length(minus(at, plus(from, times(way, along))));
                let is_nearer = best.is_none_or(|(nearest, _)| away < nearest);
                if away <= within && is_nearer {
                    let along = bit.far[part] + along;
                    let bit = index as u32;
                    best = Some((away, OnTrack { bit, along }));
                }
            }
        }
        best.map(|(_, at)| at)
    }

    pub fn holds(&self, at: &OnTrack) -> bool {
        let bit = self.bits.get(at.bit as usize);
        bit.is_some_and(|bit| at.along >= Fx::ZERO && at.along <= bit.long())
    }

    pub fn at(&self, at: &OnTrack) -> Location {
        self.bits[at.bit as usize].at(at.along)
    }

    pub fn name_of(&self, node: usize) -> &str {
        &self.nodes[node].row
    }

    pub fn index_of(&self, row: &str) -> Option<usize> {
        self.nodes.iter().position(|node| node.row == row)
    }

    pub fn ends_of(&self, at: &OnTrack) -> [&str; 2] {
        let bit = &self.bits[at.bit as usize];
        [bit.from, bit.to].map(|node| self.name_of(node))
    }

    pub fn bit_between(&self, ends: [&str; 2]) -> Option<u32> {
        let found = self
            .bits
            .iter()
            .position(|bit| self.name_of(bit.from) == ends[0] && self.name_of(bit.to) == ends[1]);
        found.map(|bit| bit as u32)
    }

    pub fn is_a_switch(&self, node: usize) -> bool {
        let node = &self.nodes[node];
        node.ways_out.len() > 1 || node.ways_in.len() > 1
    }

    fn onward(&self, node: usize, ahead: bool, is_aside: bool) -> Option<usize> {
        let node = &self.nodes[node];
        let ways = if ahead { &node.ways_out } else { &node.ways_in };
        match ways.as_slice() {
            [] => None,
            [only] => Some(*only),
            [first, second, ..] => Some(if is_aside { *second } else { *first }),
        }
    }

    fn side_it_came_from(&self, node: usize, bit: usize, ahead: bool) -> Option<bool> {
        let node = &self.nodes[node];
        let ways = if ahead { &node.ways_in } else { &node.ways_out };
        (ways.len() > 1).then(|| ways.get(1) == Some(&bit))
    }

    pub fn roll(&self, from: &OnTrack, by: Fx, is_aside: impl Fn(usize) -> bool) -> Rolled {
        let ahead = by > Fx::ZERO;
        let mut rolled = Rolled {
            to: *from,
            left: by.abs(),
            passed: Vec::new(),
        };
        loop {
            let index = rolled.to.bit as usize;
            let bit = &self.bits[index];
            let room = if ahead {
                bit.long() - rolled.to.along
            } else {
                rolled.to.along
            };
            let step = rolled.left.min(room);
            rolled.to.along += if ahead { step } else { -step };
            rolled.left -= step;
            if rolled.left == Fx::ZERO || rolled.passed.len() > self.nodes.len() {
                return rolled;
            }
            let node = if ahead { bit.to } else { bit.from };
            let side = self.side_it_came_from(node, index, ahead);
            let Some(next) = self.onward(node, ahead, is_aside(node)) else {
                return rolled;
            };
            rolled.passed.push(Passed {
                node,
                came_from_aside: side,
            });
            rolled.to = OnTrack {
                bit: next as u32,
                along: if ahead {
                    Fx::ZERO
                } else {
                    self.bits[next].long()
                },
            };
        }
    }

    pub fn drawn(&self) -> impl Iterator<Item = TrackDrawn> + '_ {
        let bits = self.bits.iter();
        let bits = bits.filter(|bit| self.nodes[bit.from].is_drawn);
        bits.map(|bit| TrackDrawn {
            id: self.nodes[bit.from].row.clone(),
            points: bit.points.clone(),
        })
    }
}

pub(crate) fn along_the_track(way: Location) -> Axes {
    let forward = unit(way);
    let flat = (forward.x * forward.x + forward.y * forward.y).sqrt();
    let right = if flat < Fx::from_ratio(1, 100) {
        Location::new(Fx::ZERO, Fx::ONE, Fx::ZERO)
    } else {
        Location::new(-forward.y / flat, forward.x / flat, Fx::ZERO)
    };
    let up = Location::new(
        forward.y * right.z - forward.z * right.y,
        forward.z * right.x - forward.x * right.z,
        forward.x * right.y - forward.y * right.x,
    );
    Axes { forward, right, up }
}

pub(crate) fn turn_along(way: Location) -> Rotation {
    Rotation::from_axes(&along_the_track(way))
}

pub(crate) fn is_aside(plan: &Plan, world: &World, node: usize) -> bool {
    let row = plan.row(plan.track.name_of(node));
    let state = row.and_then(|row| world.get::<RailState>(row.entity?));
    state.is_some_and(|state| state.is_aside)
}

pub(crate) fn set(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    aside: bool,
    who: Option<Thing>,
) -> bool {
    let state = row.entity.and_then(|it| world.get_mut::<RailState>(it));
    let Some(state) = state.filter(|state| state.is_aside != aside) else {
        return false;
    };
    state.is_aside = aside;
    objects.raise(row, "switched", who.clone());
    objects.sound(&row.text("switch_sound"), row.at);
    objects.noise_by(who.as_ref(), row.at, row.share("loudness"));
    true
}

pub(crate) fn act(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    action: &str,
    who: Option<Thing>,
) -> Result<bool, &'static str> {
    let plan = objects.plan();
    let node = plan.track.index_of(&row.id);
    let Some(node) = node.filter(|node| plan.track.is_a_switch(*node)) else {
        return Err("it is no switch");
    };
    if cart::stands_over(&plan, world, node) {
        return Err("a cart stands on it");
    }
    let aside = match action {
        "set_straight" => false,
        "set_aside" => true,
        _ => !is_aside(&plan, world, node),
    };
    Ok(set(objects, world, row, aside, who))
}

pub(crate) fn answer(world: &World, row: &Row) -> Option<Kept> {
    let state = world.get::<RailState>(row.entity?)?;
    Some(Kept::Flag(state.is_aside))
}

pub(crate) fn keep(world: &World, row: &Row, done: &mut ObjectProgress) {
    let state = row.entity.and_then(|it| world.get::<RailState>(it));
    let aside = state.is_some_and(|state| state.is_aside);
    done.end = (aside != row.flag("starts_aside")).then_some(aside);
}

pub(crate) fn lay(world: &mut World, row: &Row, done: &ObjectProgress) {
    let state = row.entity.and_then(|it| world.get_mut::<RailState>(it));
    if let (Some(state), Some(aside)) = (state, done.end) {
        state.is_aside = aside;
    }
}

pub fn tracks_of(level: &Level, kinds: &Kinds) -> Vec<TrackDrawn> {
    let text = |object: &Object, name: &str| match object.get(kinds, name) {
        Some(Value::Text(text)) => text.clone(),
        _ => String::new(),
    };
    let rails = level.objects().filter(|it| it.base_kind(kinds) == RAIL);
    let rails: Vec<Rail> = rails
        .map(|object| Rail {
            id: object.id().to_string(),
            at: Volume::place_of(object),
            ways: ["next", "other_way"].map(|name| text(object, name)),
            is_drawn: object.get(kinds, "drawn") == Some(&Value::Flag(true)),
        })
        .collect();
    Track::of(&rails).drawn().collect()
}

impl Objects {
    pub fn tracks(&self) -> Vec<TrackDrawn> {
        self.plan().track.drawn().collect()
    }
}

impl Plan {
    fn drives_a_rope_without_a_winch(&self, driven: &str) -> bool {
        let row = self.row(driven);
        row.is_some_and(|row| matches!(&row.body, Body::Rope(rope) if rope.winch.is_none()))
    }

    pub(crate) fn about_the_tracks(&self) -> Vec<Warning> {
        let about = |id: &str, reason: &str| Warning {
            object: Some(id.to_string()),
            reason: reason.to_string(),
        };
        let faults = self.track.warnings.iter();
        let faults = faults.map(|(id, reason)| about(id, reason));
        let rows = self.rows.iter().filter_map(|row| match &row.body {
            Body::Cart(cart) if !cart.is_on_a_track() => Some(about(
                &row.id,
                "stands on no track: there is no rail within 100 cm",
            )),
            Body::Rope(rope) if rope.is_too_short(&self.rows) => {
                Some(about(&row.id, "is shorter than the way to what it holds"))
            }
            Body::Rope(rope) if rope.winch.as_ref().is_some_and(WinchPlan::is_of_no_use) => Some(
                about(&row.id, "cannot be wound: winds_to is not less than length"),
            ),
            Body::Crank(wheel) if self.drives_a_rope_without_a_winch(&wheel.drives) => Some(about(
                &row.id,
                "drives a rope that cannot be wound: give it winds_to",
            )),
            _ => None,
        });
        faults.chain(rows).collect()
    }
}
