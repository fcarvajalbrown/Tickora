use serde::{Deserialize, Serialize};
use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;

use crate::body::Mobility;
use crate::hung::{along, minus, plus, times};
use crate::query::{Channel, QueryParams, Struck};
use crate::world::PhysicsWorld;

const FALLS_IN_A_TICK: Fx = Fx::from_raw(Fx::ONE.raw() / 3_600 * 981);
const ROUNDS: usize = 12;
const BARELY_MOVES: Fx = Fx::from_raw(Fx::ONE.raw() / 25);
const STILL_TICKS_TO_SLEEP: u32 = 60;
const MOVED: Fx = Fx::from_raw(Fx::ONE.raw() / 50);
const PRESSED: Fx = Fx::from_raw(Fx::ONE.raw() / 2);
const RUBS: Fx = Fx::from_raw(Fx::ONE.raw() / 2);
const MOST_IN_A_TICK: Fx = Fx::from_int(50);
const TICKS_TO_SETTLE: u32 = 60;
const STILL_TICKS_TO_SETTLE: u32 = 5;
const SETTLING_KEEPS: Fx = Fx::from_raw(Fx::ONE.raw() / 10 * 9);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RopePoint {
    pub at: Location,
    before: Location,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rope {
    points: Vec<RopePoint>,
    segment: Fx,
    cut_after: Option<u32>,
    still_ticks: u32,
    asleep: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RopeTuning {
    pub radius: Fx,
    pub keeps_speed: Fx,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RopeEnds {
    pub start: Option<Location>,
    pub end: Option<Location>,
    pub hand: Option<(u32, Location)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Passerby {
    pub feet: Location,
    pub radius: Fx,
    pub height: Fx,
}

fn length(a: Location) -> Fx {
    along(a, a).sqrt()
}

fn between(from: Location, to: Location, share: Fx) -> Location {
    plus(from, times(minus(to, from), share))
}

impl Rope {
    pub fn between(start: Location, end: Location, long: Fx, segments: u32) -> Rope {
        let segments = segments.max(1);
        let points = (0..=segments).map(|index| {
            let share = Fx::from_ratio(index.into(), segments.into());
            let at = between(start, end, share);
            RopePoint { at, before: at }
        });
        Rope {
            points: points.collect(),
            segment: long / Fx::from_int(segments as i32),
            cut_after: None,
            still_ticks: 0,
            asleep: false,
        }
    }

    fn sag(&mut self, start: Location, end: Location) {
        let count = self.points.len() as i64 - 1;
        let (long, far) = (
            self.segment * Fx::from_int(count as i32),
            length(minus(end, start)),
        );
        let deep = (far * (long - far).max(Fx::ZERO) * Fx::from_ratio(3, 8)).sqrt();
        let most = (long - far).max(Fx::ZERO) / Fx::from_int(2);
        let deep = if far < long / Fx::from_int(4) {
            most
        } else {
            deep
        };
        for (index, point) in (0..).zip(&mut self.points) {
            let share = Fx::from_ratio(index, count);
            point.at.z -= deep * share * (Fx::ONE - share) * Fx::from_int(4);
            point.before = point.at;
        }
    }

    pub fn settle(&mut self, ends: &RopeEnds) {
        if let Some((start, end)) = ends.start.zip(ends.end) {
            self.sag(start, end);
        }
        let nothing = PhysicsWorld::new();
        let tuning = RopeTuning {
            radius: Fx::ONE,
            keeps_speed: SETTLING_KEEPS,
        };
        for _ in 0..TICKS_TO_SETTLE {
            self.step(&nothing, &tuning, ends, &[], &[]);
            if self.still_ticks >= STILL_TICKS_TO_SETTLE {
                break;
            }
        }
        for point in &mut self.points {
            point.before = point.at;
        }
        self.still_ticks = 0;
    }

    pub fn points(&self) -> impl ExactSizeIterator<Item = Location> + '_ {
        self.points.iter().map(|point| point.at)
    }

    pub fn is_asleep(&self) -> bool {
        self.asleep
    }

    pub fn set_long(&mut self, long: Fx) {
        self.segment = long / Fx::from_int(self.points.len() as i32 - 1);
        self.wake();
    }

    pub fn reaches(&self, index: u32) -> Fx {
        self.segment * Fx::from_int(index as i32)
    }

    pub fn cut_after(&self) -> Option<u32> {
        self.cut_after
    }

    pub fn wake(&mut self) {
        self.asleep = false;
        self.still_ticks = 0;
    }

    pub fn cut(&mut self, share: Fx) -> bool {
        if self.cut_after.is_some() {
            return false;
        }
        let segments = self.points.len() as i64 - 1;
        let after = (share * Fx::from_int(segments as i32)).floor_to_int();
        self.cut_after = Some(after.clamp(0, segments - 1) as u32);
        self.wake();
        true
    }

    pub fn nearest(&self, at: Location) -> Option<(u32, Location)> {
        let points = (0..).zip(self.points());
        points.min_by_key(|(_, point)| {
            let away = minus(*point, at);
            along(away, away)
        })
    }

    pub fn holds_at_start(&self, index: u32) -> bool {
        self.cut_after.is_none_or(|cut| index <= cut)
    }

    fn is_disturbed(&self, ends: &RopeEnds, tuning: &RopeTuning, near: &[Passerby]) -> bool {
        let moved = |point: Option<&RopePoint>, wanted: Option<Location>| {
            point.zip(wanted).is_some_and(|(point, wanted)| {
                let away = minus(point.at, wanted);
                along(away, away) > MOVED * MOVED
            })
        };
        ends.hand.is_some()
            || moved(self.points.first(), ends.start)
            || moved(self.points.last(), ends.end)
            || self.points.iter().any(|point| {
                let mut passers = near.iter();
                passers.any(|who| {
                    who.pushes(point.at, tuning.radius)
                        .is_some_and(|(_, deep)| deep > PRESSED)
                })
            })
    }

    pub fn step(
        &mut self,
        world: &PhysicsWorld,
        tuning: &RopeTuning,
        ends: &RopeEnds,
        near: &[Passerby],
        ignore: &[Entity],
    ) {
        if self.asleep {
            if !self.is_disturbed(ends, tuning, near) {
                return;
            }
            self.wake();
        }
        let old: Vec<Location> = self.points().collect();
        let last = self.points.len() - 1;
        let pinned = |index: usize| {
            let hand = ends.hand.filter(|(held, _)| *held as usize == index);
            let at_the_end = || match index {
                0 => ends.start,
                _ if index == last => ends.end,
                _ => None,
            };
            hand.map(|(_, at)| at).or_else(at_the_end)
        };
        for (index, point) in self.points.iter_mut().enumerate() {
            let at = point.at;
            point.at = pinned(index).unwrap_or_else(|| {
                let speed = times(minus(at, point.before), tuning.keeps_speed);
                let fast = length(speed);
                let speed = if fast > MOST_IN_A_TICK {
                    times(speed, MOST_IN_A_TICK / fast)
                } else {
                    speed
                };
                let fallen = plus(at, speed);
                Location::new(fallen.x, fallen.y, fallen.z - FALLS_IN_A_TICK)
            });
            point.before = at;
        }
        for _ in 0..ROUNDS {
            self.keep_the_length(&pinned);
        }
        for (index, from) in old.iter().enumerate() {
            if pinned(index).is_some() {
                continue;
            }
            let point = &mut self.points[index];
            for who in near {
                if let Some((way, deep)) = who.pushes(point.at, tuning.radius) {
                    point.at = plus(point.at, times(way, deep));
                }
            }
            point.stop_at_solids(world, tuning, *from, ignore);
        }
        self.sleep_when_still(&old);
    }

    fn keep_the_length(&mut self, pinned: &impl Fn(usize) -> Option<Location>) {
        for index in 1..self.points.len() {
            if self.cut_after == Some(index as u32 - 1) {
                continue;
            }
            let way = minus(self.points[index].at, self.points[index - 1].at);
            let far = length(way);
            if far <= self.segment {
                continue;
            }
            let too_far = Fx::ONE - self.segment / far;
            let (upper, lower) = match (pinned(index - 1).is_some(), pinned(index).is_some()) {
                (true, true) => continue,
                (true, false) => (Fx::ZERO, too_far),
                (false, true) => (too_far, Fx::ZERO),
                (false, false) => {
                    let half = too_far / Fx::from_int(2);
                    (half, half)
                }
            };
            let above = &mut self.points[index - 1];
            above.at = plus(above.at, times(way, upper));
            let below = &mut self.points[index];
            below.at = minus(below.at, times(way, lower));
        }
    }

    fn sleep_when_still(&mut self, old: &[Location]) {
        let is_still = self.points.iter().zip(old).all(|(point, old)| {
            let moved = minus(point.at, *old);
            along(moved, moved) < BARELY_MOVES * BARELY_MOVES
        });
        self.still_ticks = if is_still { self.still_ticks + 1 } else { 0 };
        if self.still_ticks >= STILL_TICKS_TO_SLEEP {
            self.asleep = true;
            for point in &mut self.points {
                point.before = point.at;
            }
        }
    }

    pub fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u64(self.points.len() as u64);
        for point in &self.points {
            for place in [point.at, point.before] {
                for part in [place.x, place.y, place.z] {
                    part.hash_into(hasher);
                }
            }
        }
        self.segment.hash_into(hasher);
        hasher.write_bool(self.cut_after.is_some());
        hasher.write_u32(self.cut_after.unwrap_or_default());
        hasher.write_u32(self.still_ticks);
        hasher.write_bool(self.asleep);
    }
}

impl RopePoint {
    fn stop_at_solids(
        &mut self,
        world: &PhysicsWorld,
        tuning: &RopeTuning,
        from: Location,
        ignore: &[Entity],
    ) {
        let way = minus(self.at, from);
        let far = length(way);
        if far == Fx::ZERO {
            return;
        }
        let params = QueryParams {
            ignore,
            ..QueryParams::on(Channel::Bodies)
        };
        let ahead = plus(self.at, times(way, tuning.radius / far));
        let is_solid = |struck: Struck| match struck {
            Struck::Level => true,
            Struck::Body(entity) => world
                .setup(entity)
                .is_some_and(|it| it.mobility != Mobility::Dynamic),
        };
        let hit = world.line_trace(from, ahead, &params);
        let hit = hit.and_then(|hit| {
            if is_solid(hit.struck) {
                return Some(hit);
            }
            let hits = world.line_trace_all(from, ahead, &params).into_iter();
            hits.filter(|hit| is_solid(hit.struck))
                .min_by_key(|hit| hit.distance)
        });
        let Some(hit) = hit else {
            return;
        };
        let above = along(minus(self.at, hit.at), hit.normal);
        if above < tuning.radius {
            self.at = plus(self.at, times(hit.normal, tuning.radius - above));
            let slid = minus(self.at, from);
            let slid = minus(slid, times(hit.normal, along(slid, hit.normal)));
            self.before = minus(self.at, times(slid, RUBS));
        }
    }
}

impl Passerby {
    fn pushes(&self, at: Location, radius: Fx) -> Option<(Location, Fx)> {
        let reach = self.radius + radius;
        let away = Location::new(at.x - self.feet.x, at.y - self.feet.y, Fx::ZERO);
        let is_beside = at.z > self.feet.z && at.z < self.feet.z + self.height;
        if !is_beside || away.x.abs() >= reach || away.y.abs() >= reach {
            return None;
        }
        let far = length(away);
        if far >= reach {
            return None;
        }
        let way = if far == Fx::ZERO {
            Location::new(Fx::ONE, Fx::ZERO, Fx::ZERO)
        } else {
            times(away, Fx::ONE / far)
        };
        Some((way, reach - far))
    }
}
