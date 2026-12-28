use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;

use crate::character::ground::Under;
use crate::character::motion::Motion;
use crate::character::{
    CharacterInput, CharacterMovement, CharacterTuning, Size, hash_location, per_tick,
};
use crate::hung::{along, minus, plus, times};
use crate::query::QueryParams;
use crate::turn::sin_cos;
use crate::units::metres;
use crate::world::PhysicsWorld;

const THICKNESS: Fx = Fx::from_int(10);
const LEVEL_GAZE: Fx = Fx::from_raw(Fx::ONE.raw() / 1_000);
const CLEAR_OF_THE_FLOOR: Fx = Fx::from_int(5);
const LOWEST_ON_IT: Fx = Fx::from_int(10);
const HIGHER_EACH_TRY: Fx = Fx::from_int(10);
const NOT_THE_LAST: Fx = Fx::from_int(20);
const FLOOR_BEYOND_THE_TOP: Fx = Fx::from_int(30);
const HALF_TURN: Fx = Fx::from_int(180);
const FULL_TURN: Fx = Fx::from_int(360);
const LOOKS_ASIDE: Fx = Fx::from_int(120);
const LOOKS_UP: Fx = Fx::from_int(79);
const LOOKS_DOWN: Fx = Fx::from_int(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClimbWay {
    Ladder,
    Ledge { onto: Location },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClimbArea {
    pub way: ClimbWay,
    pub foot: Location,
    pub yaw: Fx,
    pub half_width: Fx,
    pub height: Fx,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClimbTuning {
    pub reach: Fx,
    pub up_speed: Fx,
    pub down_speed: Fx,
    pub rung: Fx,
    pub takes_hold_in: u32,
    pub from_above_in: u32,
    pub onto_a_ledge_in: u32,
    pub leaves_the_top_within: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Surroundings<'a> {
    pub world: &'a PhysicsWorld,
    pub body: &'a CharacterTuning,
    pub climbing: &'a ClimbTuning,
    pub params: QueryParams<'a>,
}

impl Default for ClimbTuning {
    fn default() -> ClimbTuning {
        ClimbTuning {
            reach: Fx::from_int(200),
            up_speed: Fx::from_int(110),
            down_speed: Fx::from_int(140),
            rung: Fx::from_int(35),
            takes_hold_in: 30,
            from_above_in: 72,
            onto_a_ledge_in: 60,
            leaves_the_top_within: 120,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Stage {
    Carried {
        from: Location,
        by: Location,
        to: Location,
        ticks: u32,
        left: u32,
    },
    OnTheLadder,
    OverTheTop {
        left: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Climb {
    area: ClimbArea,
    stage: Stage,
    since_a_rung: Fx,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Climbing(pub Option<Climb>);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClimbStep {
    pub ended: bool,
    pub at_a_rung: bool,
    pub blocked: bool,
}

impl Surroundings<'_> {
    fn fits(&self, feet: Location, size: Size) -> bool {
        self.body.fits(self.world, feet, size, &self.params)
    }
}

fn long(way: Location) -> Fx {
    along(way, way).sqrt()
}

fn at_height(at: Location, z: Fx) -> Location {
    Location::new(at.x, at.y, z)
}

fn shortest_turn(from: Fx, to: Fx) -> Fx {
    let turn = (to - from + HALF_TURN).raw().rem_euclid(FULL_TURN.raw());
    Fx::from_raw(turn) - HALF_TURN
}

fn part_of(from: Location, to: Location, done: Fx, whole: Fx) -> Location {
    if whole <= Fx::ZERO {
        return to;
    }
    plus(from, times(minus(to, from), done / whole))
}

impl ClimbArea {
    fn ahead(&self) -> Location {
        let (sin, cos) = sin_cos(self.yaw);
        Location::new(cos, sin, Fx::ZERO)
    }

    pub fn top(&self) -> Fx {
        self.foot.z + self.height
    }

    fn in_front(&self, tuning: &CharacterTuning) -> Location {
        let away = tuning.radius * Fx::from_ratio(6, 5);
        minus(self.foot, times(self.ahead(), away))
    }

    fn seen_at(&self, eye: Location, gaze: Location) -> Option<Fx> {
        let ahead = self.ahead();
        let aside = Location::new(-ahead.y, ahead.x, Fx::ZERO);
        let from = minus(eye, self.foot);
        let sides = [
            (
                along(from, ahead),
                along(gaze, ahead),
                -THICKNESS,
                THICKNESS,
            ),
            (
                along(from, aside),
                along(gaze, aside),
                -self.half_width,
                self.half_width,
            ),
            (from.z, gaze.z, Fx::ZERO, self.height + THICKNESS),
        ];
        let (mut near, mut far) = (Fx::ZERO, Fx::from_int(100_000));
        for (at, way, low, high) in sides {
            if way.abs() < LEVEL_GAZE {
                if at < low || at > high {
                    return None;
                }
                continue;
            }
            let (one, other) = ((low - at) / way, (high - at) / way);
            near = near.max(one.min(other));
            far = far.min(one.max(other));
        }
        (near <= far).then_some(near)
    }

    fn place_on_the_ladder(&self, around: &Surroundings, feet: Location) -> Option<Location> {
        let spot = self.in_front(around.body);
        let highest = self.top() - around.body.standing_height * Fx::from_ratio(4, 5);
        let mut z = (feet.z + CLEAR_OF_THE_FLOOR)
            .min(highest)
            .max(self.foot.z + LOWEST_ON_IT);
        while !around.fits(at_height(spot, z), Size::Standing) {
            z += HIGHER_EACH_TRY;
            if z > self.top() - NOT_THE_LAST {
                return None;
            }
        }
        Some(at_height(spot, z))
    }
}

impl Stage {
    fn place(&self) -> Option<Location> {
        let Stage::Carried {
            from,
            by,
            to,
            ticks,
            left,
        } = *self
        else {
            return None;
        };
        if left == 0 {
            return Some(to);
        }
        let (first, second) = (long(minus(by, from)), long(minus(to, by)));
        let done = (first + second) * Fx::from_ratio(i64::from(ticks - left), i64::from(ticks));
        Some(if done < first {
            part_of(from, by, done, first)
        } else {
            part_of(by, to, done - first, second)
        })
    }
}

impl Climb {
    pub fn begin(
        around: &Surroundings,
        area: &ClimbArea,
        movement: &mut CharacterMovement,
        feet: Location,
    ) -> Option<Climb> {
        let (size, by, to, ticks) = match area.way {
            ClimbWay::Ladder => {
                let to = area.place_on_the_ladder(around, feet)?;
                if feet.z > area.top() - around.body.max_step_height {
                    let over = at_height(to, feet.z.max(area.top()));
                    (Size::Standing, over, to, around.climbing.from_above_in)
                } else {
                    (Size::Standing, feet, to, around.climbing.takes_hold_in)
                }
            }
            ClimbWay::Ledge { onto } => {
                if onto.z <= feet.z {
                    return None;
                }
                let size = [Size::Standing, Size::Crouching]
                    .into_iter()
                    .find(|size| around.fits(onto, *size))?;
                let over = at_height(area.in_front(around.body), onto.z);
                (size, over, onto, around.climbing.onto_a_ledge_in)
            }
        };
        movement.size = size;
        movement.hangs_at(around.body, feet);
        let ticks = ticks.max(1);
        Some(Climb {
            area: *area,
            stage: Stage::Carried {
                from: feet,
                by,
                to,
                ticks,
                left: ticks,
            },
            since_a_rung: Fx::ZERO,
        })
    }

    pub fn area(&self) -> &ClimbArea {
        &self.area
    }

    pub fn is_over_the_top(&self) -> bool {
        matches!(self.stage, Stage::OverTheTop { .. })
    }

    pub fn is_on_the_ladder(&self) -> bool {
        self.stage == Stage::OnTheLadder
    }

    pub fn view(&self, yaw: Fx, pitch: Fx) -> (Fx, Fx) {
        if self.area.way != ClimbWay::Ladder {
            return (yaw, pitch);
        }
        let aside = shortest_turn(self.area.yaw, yaw);
        match self.stage {
            Stage::Carried { left, .. } => {
                let share = Fx::ONE / Fx::from_int(left.max(1) as i32);
                (yaw - aside * share, pitch - pitch * share)
            }
            Stage::OnTheLadder => {
                let within = aside.clamp(-LOOKS_ASIDE, LOOKS_ASIDE);
                let yaw = if within == aside {
                    yaw
                } else {
                    self.area.yaw + within
                };
                (yaw, pitch.clamp(-LOOKS_DOWN, LOOKS_UP))
            }
            Stage::OverTheTop { .. } => (yaw, pitch),
        }
    }

    pub fn step(
        &mut self,
        around: &Surroundings,
        movement: &mut CharacterMovement,
        feet: &mut Location,
        input: &CharacterInput,
    ) -> ClimbStep {
        movement.hangs_at(around.body, *feet);
        let step = match self.stage {
            Stage::Carried { .. } => self.be_carried(around, movement, feet),
            Stage::OnTheLadder => self.climb(around, movement, feet, input),
            Stage::OverTheTop { left } => self.step_off(around, movement, feet, left),
        };
        movement.floor_height = feet.z;
        step
    }

    fn be_carried(
        &mut self,
        around: &Surroundings,
        movement: &CharacterMovement,
        feet: &mut Location,
    ) -> ClimbStep {
        let Stage::Carried { left, .. } = &mut self.stage else {
            return ClimbStep::default();
        };
        *left = left.saturating_sub(1);
        let arrived = *left == 0;
        let next = self.stage.place().unwrap_or(*feet);
        if !around.fits(next, movement.size) {
            return ClimbStep {
                ended: true,
                blocked: true,
                ..ClimbStep::default()
            };
        }
        *feet = next;
        let is_ladder = self.area.way == ClimbWay::Ladder;
        if arrived && is_ladder {
            self.stage = Stage::OnTheLadder;
        }
        ClimbStep {
            ended: arrived && !is_ladder,
            ..ClimbStep::default()
        }
    }

    fn climb(
        &mut self,
        around: &Surroundings,
        movement: &mut CharacterMovement,
        feet: &mut Location,
        input: &CharacterInput,
    ) -> ClimbStep {
        let mut step = ClimbStep::default();
        if input.jumping {
            movement.velocity.z = around.body.jump_z_velocity;
            step.ended = true;
            return step;
        }
        let stick = input.lean.map(|[forward, _]| forward);
        let push = stick.unwrap_or(Fx::from_int(input.forward.signum().into()));
        if push == Fx::ZERO {
            self.since_a_rung = Fx::ZERO;
            return step;
        }
        let speed = if push > Fx::ZERO {
            around.climbing.up_speed
        } else {
            around.climbing.down_speed
        };
        let rise = per_tick(push * speed);
        let next = at_height(*feet, feet.z + rise);
        if !around.fits(next, movement.size) {
            step.blocked = true;
            return step;
        }
        *feet = next;
        if (self.since_a_rung > Fx::ZERO) != (rise > Fx::ZERO) {
            self.since_a_rung = Fx::ZERO;
        }
        self.since_a_rung += rise;
        if self.since_a_rung.abs() >= around.climbing.rung {
            self.since_a_rung = Fx::ZERO;
            step.at_a_rung = true;
        }
        if push > Fx::ZERO && feet.z > self.area.top() {
            self.stage = Stage::OverTheTop {
                left: around.climbing.leaves_the_top_within,
            };
        } else if push < Fx::ZERO {
            step.ended = feet.z < self.area.foot.z || self.meets_the_floor(around, *feet);
        }
        step
    }

    fn meets_the_floor(&self, around: &Surroundings, feet: Location) -> bool {
        let back = around.body.radius * Fx::from_ratio(7, 5);
        let behind = minus(feet, times(self.area.ahead(), back));
        [feet, behind].into_iter().any(|at| {
            let from = at_height(at, at.z + CLEAR_OF_THE_FLOOR);
            let to = at_height(at, at.z - CLEAR_OF_THE_FLOOR);
            around.world.line_trace(from, to, &around.params).is_some()
        })
    }

    fn step_off(
        &mut self,
        around: &Surroundings,
        movement: &mut CharacterMovement,
        feet: &mut Location,
        left: u32,
    ) -> ClimbStep {
        movement.velocity = times(self.area.ahead(), around.body.walk_speed);
        let motion = Motion {
            body: around.body.body(movement.size),
            feet: *feet,
            step: metres(Location::new(
                per_tick(movement.velocity.x),
                per_tick(movement.velocity.y),
                Fx::ZERO,
            )),
            velocity: movement.velocity,
            footing: None,
            fences: &[],
        };
        let moved = around.world.move_character(&motion, &around.params);
        *feet = moved.feet;
        let left = left.saturating_sub(1);
        self.stage = Stage::OverTheTop { left };
        let lowest = feet.z - FLOOR_BEYOND_THE_TOP;
        let under = around
            .body
            .straight_below(around.world, *feet, lowest, &around.params);
        ClimbStep {
            ended: left == 0 || under != Under::Nothing,
            blocked: moved.blocked_by.is_some(),
            ..ClimbStep::default()
        }
    }

    fn hash_into(&self, hasher: &mut StateHasher) {
        let area = &self.area;
        hash_location(area.foot, hasher);
        for part in [area.yaw, area.half_width, area.height, self.since_a_rung] {
            part.hash_into(hasher);
        }
        match area.way {
            ClimbWay::Ladder => hasher.write_u8(0),
            ClimbWay::Ledge { onto } => {
                hasher.write_u8(1);
                hash_location(onto, hasher);
            }
        }
        match self.stage {
            Stage::Carried {
                from,
                by,
                to,
                ticks,
                left,
            } => {
                hasher.write_u8(0);
                for place in [from, by, to] {
                    hash_location(place, hasher);
                }
                hasher.write_u32(ticks);
                hasher.write_u32(left);
            }
            Stage::OnTheLadder => hasher.write_u8(1),
            Stage::OverTheTop { left } => {
                hasher.write_u8(2);
                hasher.write_u32(left);
            }
        }
    }
}

impl CharacterMovement {
    fn hangs_at(&mut self, tuning: &CharacterTuning, feet: Location) {
        self.velocity = Location::default();
        self.floor = None;
        self.floor_height = feet.z;
        self.fall_speed = Fx::ZERO;
        self.still_ticks = 0;
        self.blocked_by = None;
        self.settle_eye(tuning, Fx::ZERO, Fx::ZERO);
    }
}

impl PhysicsWorld {
    pub fn climb_in_sight(
        &self,
        areas: &[ClimbArea],
        eye: Location,
        gaze: Location,
        climbing: &ClimbTuning,
        params: &QueryParams,
    ) -> Option<usize> {
        let seen = areas.iter().enumerate();
        seen.filter_map(|(index, area)| Some((area.seen_at(eye, gaze)?, index)))
            .filter(|(distance, _)| *distance <= climbing.reach)
            .filter(|(distance, _)| {
                let at = plus(eye, times(gaze, *distance));
                *distance == Fx::ZERO || self.line_trace(eye, at, params).is_none()
            })
            .min()
            .map(|(_, index)| index)
    }
}

impl Component for Climbing {
    const NAME: &'static str = "climbing";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.0.is_some());
        if let Some(climb) = &self.0 {
            climb.hash_into(hasher);
        }
    }

    fn fields(&self) -> Fields {
        let doing = match self.0.map(|climb| (climb.area.way, climb.stage)) {
            None => "",
            Some((ClimbWay::Ledge { .. }, _)) => "onto a ledge",
            Some((ClimbWay::Ladder, Stage::Carried { .. })) => "taking hold",
            Some((ClimbWay::Ladder, Stage::OnTheLadder)) => "on a ladder",
            Some((ClimbWay::Ladder, Stage::OverTheTop { .. })) => "over the top",
        };
        vec![
            ("is_climbing", FieldValue::Bool(self.0.is_some())),
            ("doing", FieldValue::Text(doing.to_string())),
        ]
    }
}
