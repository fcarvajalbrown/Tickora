use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, Entity, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::{
    Axes, Body as Pose, Eye, Passerby, PhysicsError, PhysicsWorld, Placement, Rope, RopeEnds,
    RopeTuning,
};
use tickora_play::Prompt;
use tickora_script::{Kept, Thing};

use crate::hand::Offer;
use crate::plan::{Body, Plan, Row};
use crate::progress::ObjectProgress;
use crate::rail::length;
use crate::stages::Objects;
use crate::volume::Volume;
use crate::winch::{Load, Winch, WinchPlan};

const LEAST_SEGMENT_CM: i32 = 10;
const MOST_SEGMENTS: i64 = 60;
const LEAST_SEGMENTS: i64 = 4;
const THINNEST: Fx = Fx::ONE;
const HANDHOLD: Fx = Fx::from_int(7);
const REACH: Fx = Fx::from_int(300);
const SLIPS_BEYOND: Fx = Fx::from_int(60);
const SLACK_FROM: Fx = Fx::from_int(3);
const COMES_DOWN: Fx = Fx::from_int(3);
const GOES_BACK: Fx = Fx::from_int(1);
const IS_PULLED_FROM: Fx = Fx::from_raw(Fx::ONE.raw() / 10 * 8);
const MAY_BE_PULLED_AGAIN: Fx = Fx::from_raw(Fx::ONE.raw() / 10 * 4);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RopeState {
    pub rope: Rope,
    pub dropped: bool,
    pub is_pulled: bool,
    pub gives: Fx,
    #[serde(default)]
    pub winch: Option<Winch>,
}

#[derive(Clone, Debug)]
pub(crate) struct RopePlan {
    top: Location,
    end: Location,
    is_fixed: bool,
    holds: String,
    pub long: Fx,
    gives: Fx,
    by_hand: bool,
    cuts_at: Fx,
    tuning: RopeTuning,
    loudness: Fx,
    pull_sound: String,
    cut_sound: String,
    pub winch: Option<WinchPlan>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RopeGrip {
    index: u32,
    depth: Fx,
    hand: Location,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RopeDrawn {
    pub id: String,
    pub pieces: Vec<Vec<Location>>,
}

impl Component for RopeState {
    const NAME: &'static str = "rope";

    fn hash_into(&self, hasher: &mut StateHasher) {
        self.rope.hash_into(hasher);
        hasher.write_bool(self.dropped);
        hasher.write_bool(self.is_pulled);
        self.gives.hash_into(hasher);
        if let Some(winch) = &self.winch {
            winch.hash_into(hasher);
        }
    }

    fn fields(&self) -> Fields {
        let end = self.rope.points().last().unwrap_or_default();
        let long = self
            .winch
            .as_ref()
            .map(|winch| ("long", FieldValue::Fx(winch.long)));
        let usual = vec![
            ("end_x", FieldValue::Fx(end.x)),
            ("end_y", FieldValue::Fx(end.y)),
            ("end_z", FieldValue::Fx(end.z)),
            ("is_cut", FieldValue::Bool(self.rope.cut_after().is_some())),
            ("dropped", FieldValue::Bool(self.dropped)),
            ("is_pulled", FieldValue::Bool(self.is_pulled)),
            ("asleep", FieldValue::Bool(self.rope.is_asleep())),
        ];
        usual.into_iter().chain(long).collect()
    }
}

fn minus(a: Location, b: Location) -> Location {
    Location::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn beyond(from: Location, to: Location, far: Fx) -> Location {
    let way = minus(to, from);
    let share = far / length(way).max(Fx::EPSILON);
    Location::new(
        from.x + way.x * share,
        from.y + way.y * share,
        from.z + way.z * share,
    )
}

impl RopeGrip {
    pub fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.index);
        self.depth.hash_into(hasher);
        Component::hash_into(&self.hand, hasher);
    }
}

impl RopePlan {
    pub fn new(row: &Row) -> RopePlan {
        let axes = Axes::from_degrees(Fx::ZERO, row.turn[1], Fx::ZERO);
        let [ahead, aside, up] = row.vector("ends_at").map(|part| part.to_fx());
        let away = axes.turn(Location::new(ahead, aside, up));
        let end = Location::new(row.at.x + away.x, row.at.y + away.y, row.at.z + away.z);
        let is_fixed = row.text("far_end") == "fixed";
        let long = row.number("length").to_fx();
        RopePlan {
            top: row.at,
            end: if is_fixed || length(away) <= long {
                end
            } else {
                beyond(row.at, end, long)
            },
            is_fixed,
            holds: row.text("holds"),
            long,
            gives: row.number("gives").to_fx(),
            by_hand: row.flag("by_hand"),
            cuts_at: row.share("cuts_at"),
            tuning: RopeTuning {
                radius: (row.number("thickness").to_fx() / Fx::from_int(2)).max(THINNEST),
                keeps_speed: Fx::ONE - row.share("slows"),
            },
            loudness: row.share("loudness"),
            pull_sound: row.text("pull_sound"),
            cut_sound: row.text("cut_sound"),
            winch: WinchPlan::new(row, long),
        }
    }

    fn starts_at(&self, plan: &[Row]) -> Location {
        let held = plan.iter().find(|row| row.id == self.holds);
        let end = held.and_then(|row| match &row.body {
            Body::Loose(loose) => Some(loose.top(&loose.pose_at_start())),
            _ => None,
        });
        end.unwrap_or(self.end)
    }

    pub fn at_start(&self, plan: &[Row]) -> RopeState {
        let end = self.starts_at(plan);
        let segments = (self.long / Fx::from_int(LEAST_SEGMENT_CM)).floor_to_int();
        let segments = segments.clamp(LEAST_SEGMENTS, MOST_SEGMENTS) as u32;
        let mut rope = Rope::between(self.top, end, self.long, segments);
        let is_slack = length(minus(end, self.top)) + SLACK_FROM < self.long;
        let is_free = !self.is_fixed && self.holds.is_empty();
        let hangs_straight = is_free && (end.x, end.y) == (self.top.x, self.top.y);
        if hangs_straight || is_slack && !is_free {
            rope.settle(&RopeEnds {
                start: Some(self.top),
                end: Some(end).filter(|_| !is_free),
                hand: None,
            });
        }
        RopeState {
            rope,
            dropped: false,
            is_pulled: false,
            gives: Fx::ZERO,
            winch: self.winch.as_ref().map(WinchPlan::at_start),
        }
    }

    pub fn is_too_short(&self, rows: &[Row]) -> bool {
        length(minus(self.starts_at(rows), self.top)) > self.long + Fx::ONE
    }
}

fn state<'a>(world: &'a World, row: &Row) -> Option<&'a RopeState> {
    world.get::<RopeState>(row.entity?)
}

fn held_by<'a>(plan: &'a Plan, rope: &RopePlan, world: &World) -> Option<(Entity, Location, Fx)> {
    let row: &'a Row = plan.row(&rope.holds)?;
    let (Body::Loose(loose), Some(entity)) = (&row.body, row.entity) else {
        return None;
    };
    let pose = world.get::<Pose>(entity)?;
    Some((entity, loose.top(pose), loose.half().z * Fx::from_int(2)))
}

pub(crate) fn offer(world: &World, row: &Row, plan: &RopePlan) -> Option<Offer> {
    let rope = &state(world, row).filter(|_| plan.by_hand)?.rope;
    let half = Location::new(HANDHOLD, HANDHOLD, HANDHOLD);
    let points = (0..).zip(rope.points()).skip(1);
    let held = points.filter(|(index, _)| rope.holds_at_start(*index));
    let volumes = held.map(|(_, at)| {
        let axes = Axes::from_degrees(Fx::ZERO, Fx::ZERO, Fx::ZERO);
        Volume::around(at, axes, half)
    });
    Some(Offer {
        prompt: Prompt::offer("take hold"),
        volumes: volumes.collect(),
    })
}

pub(crate) fn take_hold(world: &World, row: &Row, plan: &RopePlan, eye: &Eye) -> Option<RopeGrip> {
    let rope = &state(world, row).filter(|_| plan.by_hand)?.rope;
    let gaze = Axes::from_degrees(eye.pitch, eye.yaw, Fx::ZERO).forward;
    let points = (0..).zip(rope.points()).skip(1);
    let held = points.filter(|(index, _)| rope.holds_at_start(*index));
    let seen = held.map(|(index, at)| {
        let way = minus(at, eye.at);
        let depth = way.x * gaze.x + way.y * gaze.y + way.z * gaze.z;
        let depth = depth.clamp(Fx::ZERO, REACH);
        let met = Location::new(gaze.x * depth, gaze.y * depth, gaze.z * depth);
        (length(minus(way, met)), depth, index, at)
    });
    let (_, depth, index, hand) = seen.min_by_key(|(beside, _, _, _)| *beside)?;
    Some(RopeGrip { index, depth, hand })
}

pub(crate) fn hold_on(
    world: &World,
    row: &Row,
    plan: &RopePlan,
    grip: &mut RopeGrip,
    eye: &Eye,
) -> bool {
    let Some(state) = state(world, row) else {
        return false;
    };
    let gaze = Axes::from_degrees(eye.pitch, eye.yaw, Fx::ZERO).forward;
    grip.hand = Location::new(
        eye.at.x + gaze.x * grip.depth,
        eye.at.y + gaze.y * grip.depth,
        eye.at.z + gaze.z * grip.depth,
    );
    let to_the_hand = state.rope.reaches(grip.index);
    let far = length(minus(grip.hand, plan.top));
    state.rope.holds_at_start(grip.index) && far <= to_the_hand + plan.gives + SLIPS_BEYOND
}

impl RopePlan {
    fn long_now(&self, state: &RopeState) -> Fx {
        state.winch.as_ref().map_or(self.long, |winch| winch.long)
    }
}

pub(crate) fn act(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    plan: &RopePlan,
    action: &str,
    who: Option<Thing>,
) -> Result<bool, &'static str> {
    let holds_nothing = plan.holds.is_empty() && !plan.is_fixed;
    let Some(state) = row.entity.and_then(|it| world.get_mut::<RopeState>(it)) else {
        return Ok(false);
    };
    if matches!(action, "wind_up" | "let_out" | "stop") {
        let winch = plan.winch.as_ref().zip(state.winch.as_mut());
        let (winds, winch) = winch.ok_or("it cannot be wound: winds_to is 0")?;
        return winds.act(winch, action, who);
    }
    let (changed, event) = if action == "cut" {
        (state.rope.cut(plan.cuts_at), "cut")
    } else if holds_nothing {
        return Err("it holds nothing");
    } else {
        state.rope.wake();
        (!std::mem::replace(&mut state.dropped, true), "dropped")
    };
    if changed {
        objects.raise(row, event, who.clone());
        objects.sound(&plan.cut_sound, plan.top);
        objects.noise_by(who.as_ref(), plan.top, plan.loudness);
    }
    Ok(changed)
}

pub(crate) fn answer(world: &World, row: &Row, plan: &RopePlan, reading: &str) -> Option<Kept> {
    let state = state(world, row)?;
    if matches!(reading, "percent_wound" | "is_fully_wound") {
        let winch = plan.winch.as_ref().zip(state.winch.as_ref());
        return Some(match (winch, reading) {
            (Some((winds, winch)), _) => winds.answer(winch, reading),
            (None, "percent_wound") => Kept::Whole(0),
            (None, _) => Kept::Flag(false),
        });
    }
    let is_cut = state.rope.cut_after().is_some();
    Some(Kept::Flag(match reading {
        "is_pulled" => state.is_pulled,
        "is_cut" => is_cut,
        "is_loaded" => !plan.holds.is_empty() && !is_cut && !state.dropped,
        _ => return None,
    }))
}

pub(crate) fn keep(world: &World, row: &Row, plan: &RopePlan, done: &mut ObjectProgress) {
    if let Some(state) = state(world, row) {
        done.broken = state.rope.cut_after().is_some();
        done.gone = state.dropped;
        if let Some((winds, winch)) = plan.winch.as_ref().zip(state.winch.as_ref()) {
            winds.keep(winch, done);
        }
    }
}

pub(crate) fn lay(world: &mut World, row: &Row, plan: &RopePlan, done: &ObjectProgress) {
    if let Some(state) = row.entity.and_then(|it| world.get_mut::<RopeState>(it)) {
        if done.broken {
            state.rope.cut(plan.cuts_at);
        }
        state.dropped = done.gone;
        if let Some((winds, winch)) = plan.winch.as_ref().zip(state.winch.as_mut()) {
            winds.lay(winch, done);
        }
    }
}

impl Objects {
    pub(crate) fn has_ropes(&self) -> bool {
        let plan = self.plan();
        plan.rows
            .iter()
            .any(|row| matches!(row.body, Body::Rope(_)))
    }

    pub(crate) fn tie_the_ropes(
        &self,
        world: &World,
        physics: &mut PhysicsWorld,
    ) -> Result<(), PhysicsError> {
        let plan = self.plan();
        for row in &plan.rows {
            let (Body::Rope(rope), Some(entity)) = (&row.body, row.entity) else {
                continue;
            };
            let Some(state) = state(world, row) else {
                continue;
            };
            let carries = row.is_on(world) && !state.dropped && state.rope.cut_after().is_none();
            if !carries {
                physics.untie(entity);
                continue;
            }
            if let Some((thing, _, high)) = held_by(&plan, rope, world)
                && physics.tied_at(entity).is_none()
                && physics.setup(thing).is_some()
            {
                let top = Location::new(Fx::ZERO, Fx::ZERO, high);
                physics.tie(entity, thing, rope.top, top, rope.long_now(state))?;
            }
        }
        Ok(())
    }

    pub(crate) fn move_the_ropes(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
        near: &[Passerby],
    ) -> Result<(), PhysicsError> {
        if !self.has_ropes() {
            return Ok(());
        }
        self.tie_the_ropes(world, physics)?;
        let plan = self.plan();
        for row in &plan.rows {
            let (Body::Rope(rope), Some(entity)) = (&row.body, row.entity) else {
                continue;
            };
            let Some(mut state) = state(world, row).filter(|_| row.is_on(world)).cloned() else {
                continue;
            };
            let thing =
                held_by(&plan, rope, world).filter(|(it, _, _)| physics.setup(*it).is_some());
            let end = match &thing {
                _ if state.dropped => None,
                Some((_, top, _)) => Some(*top),
                None => rope.is_fixed.then_some(rope.end),
            };
            if let Some((winds, winch)) = rope.winch.as_ref().zip(state.winch.as_mut()) {
                let hangs = thing.as_ref().filter(|_| {
                    !state.dropped && state.rope.cut_after().is_none() && !rope.holds.is_empty()
                });
                let load = hangs.and_then(|(thing, top, high)| {
                    let Body::Loose(loose) = &plan.row(&rope.holds)?.body else {
                        return None;
                    };
                    let place = physics.body(*thing)?.place;
                    let up = place.turn.axes().up;
                    let half = *high / Fx::from_int(2);
                    let at = place.at;
                    let middle =
                        Location::new(at.x + up.x * half, at.y + up.y * half, at.z + up.z * half);
                    Some(Load {
                        thing: *thing,
                        away: length(minus(*top, rope.top)),
                        middle: Placement {
                            at: middle,
                            ..place
                        },
                        half: loose.half(),
                    })
                });
                let here = (&mut *world, &mut *physics);
                if self.wind(here, row, winds, (winch, load), (rope.top, rope.loudness)) {
                    state.rope.set_long(winch.long);
                }
            }
            let held = self.rope_in_his_hand(row).cloned();
            let wanted = held.as_ref().map_or(Fx::ZERO, |grip| {
                let far = length(minus(grip.hand, rope.top));
                (far - state.rope.reaches(grip.index)).clamp(Fx::ZERO, rope.gives)
            });
            state.gives += (wanted - state.gives).clamp(-GOES_BACK, COMES_DOWN);
            let start = match &held {
                Some(grip) => beyond(rope.top, grip.hand, state.gives),
                None => Location::new(rope.top.x, rope.top.y, rope.top.z - state.gives),
            };
            let hand = held.map(|grip| {
                let most = state.rope.reaches(grip.index);
                let far = length(minus(grip.hand, start));
                let hand = if far > most {
                    beyond(start, grip.hand, most)
                } else {
                    grip.hand
                };
                (grip.index, hand)
            });
            let ends = RopeEnds {
                start: Some(start),
                end,
                hand,
            };
            let ignore: Vec<Entity> = thing.iter().map(|(entity, _, _)| *entity).collect();
            state.rope.step(physics, &rope.tuning, &ends, near, &ignore);
            let (pulls, rests) = (
                rope.gives * IS_PULLED_FROM,
                rope.gives * MAY_BE_PULLED_AGAIN,
            );
            let is_pulled = rope.gives > Fx::ZERO && state.gives >= pulls;
            if is_pulled && !state.is_pulled {
                state.is_pulled = true;
                self.raise(row, "pulled", Some(Thing::Player));
                self.sound(&rope.pull_sound, rope.top);
                self.noise(rope.top, rope.loudness);
            } else if state.gives < rests {
                state.is_pulled = false;
            }
            if let Some(kept) = world.get_mut::<RopeState>(entity) {
                *kept = state;
            }
        }
        Ok(())
    }

    pub fn ropes(&self, world: &World) -> Vec<RopeDrawn> {
        let plan = self.plan();
        let ropes = plan.rows.iter().filter_map(|row| {
            let state = state(world, row).filter(|_| row.is_on(world))?;
            let points: Vec<Location> = state.rope.points().collect();
            let pieces = match state.rope.cut_after() {
                Some(cut) => {
                    let (upper, lower) = points.split_at(cut as usize + 1);
                    vec![upper.to_vec(), lower.to_vec()]
                }
                None => vec![points],
            };
            Some(RopeDrawn {
                id: row.id.clone(),
                pieces: pieces.into_iter().filter(|it| it.len() > 1).collect(),
            })
        });
        ropes.collect()
    }
}
