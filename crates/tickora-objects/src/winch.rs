use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::{Channel, Mobility, PhysicsWorld, Placement, QueryParams, Shape, Struck};
use tickora_script::{Kept, Thing};

use crate::crank;
use crate::events::hash_thing;
use crate::plan::Row;
use crate::progress::{ObjectProgress, share_of};
use crate::rail::length;
use crate::stages::Objects;

const TICKS_PER_SECOND: Fx = Fx::from_int(60);
const SPEED_GAINED_IN_A_TICK: Fx = Fx::from_raw(Fx::ONE.raw() / 20);
const LOOKS_AHEAD: Fx = Fx::from_int(6);
const SLACK_FROM: Fx = Fx::from_int(3);
const TICKS_A_LOAD_LAGS: Fx = Fx::from_int(3);
const SOUNDS_EVERY: Fx = Fx::from_int(25);
const AN_END_IS_LEFT_BY: Fx = Fx::from_int(2);
const SHORTEST: Fx = Fx::from_int(5);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Winch {
    pub long: Fx,
    pub end: Option<bool>,
    speed: Fx,
    goal: Option<Fx>,
    sounded_at: Fx,
    by: Option<Thing>,
}

#[derive(Clone, Debug)]
pub(crate) struct WinchPlan {
    full: Fx,
    shortest: Fx,
    speed: Fx,
    runs_back: Fx,
    sound: String,
    pub driven_by: Option<String>,
}

pub(crate) struct Load {
    pub thing: Entity,
    pub away: Fx,
    pub middle: Placement,
    pub half: Location,
}

impl Load {
    fn is_caught(&self, physics: &PhysicsWorld, top: Location) -> bool {
        let at = self.middle.at;
        let way = Location::new(top.x - at.x, top.y - at.y, top.z - at.z);
        let share = LOOKS_AHEAD / length(way).max(LOOKS_AHEAD);
        let ahead = Location::new(
            at.x + way.x * share,
            at.y + way.y * share,
            at.z + way.z * share,
        );
        let within = |half: Fx| (half - Fx::ONE).max(Fx::ONE);
        let shape = Shape::Box {
            half: Location::new(
                within(self.half.x),
                within(self.half.y),
                within(self.half.z),
            ),
        };
        let place = Placement {
            at: ahead,
            ..self.middle
        };
        let ignore = [self.thing];
        let params = QueryParams {
            ignore: &ignore,
            ..QueryParams::on(Channel::Bodies)
        };
        let met = physics.overlap(&shape, place, &params).unwrap_or_default();
        met.into_iter().any(|struck| match struck {
            Struck::Level => true,
            Struck::Body(entity) => physics
                .setup(entity)
                .is_some_and(|it| it.mobility != Mobility::Dynamic),
        })
    }
}

impl Winch {
    pub fn hash_into(&self, hasher: &mut StateHasher) {
        for part in [self.long, self.speed, self.sounded_at] {
            part.hash_into(hasher);
        }
        hasher.write_u8(match self.end {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        });
        hasher.write_bool(self.goal.is_some());
        self.goal.unwrap_or_default().hash_into(hasher);
        hash_thing(hasher, self.by.as_ref());
    }
}

impl WinchPlan {
    pub fn new(row: &Row, full: Fx) -> Option<WinchPlan> {
        let winds_to = row.number("winds_to").to_fx();
        (winds_to > Fx::ZERO).then(|| WinchPlan {
            full,
            shortest: winds_to.max(SHORTEST).min(full),
            speed: row.number("winds_at").to_fx() / TICKS_PER_SECOND,
            runs_back: row.number("runs_back").to_fx() / TICKS_PER_SECOND,
            sound: row.text("wind_sound"),
            driven_by: None,
        })
    }

    pub fn is_of_no_use(&self) -> bool {
        self.shortest >= self.full
    }

    pub fn at_start(&self) -> Winch {
        Winch {
            long: self.full,
            end: Some(false),
            speed: Fx::ZERO,
            goal: None,
            sounded_at: self.full,
            by: None,
        }
    }

    fn long_at(&self, share: Fx) -> Fx {
        self.full - (self.full - self.shortest) * share
    }

    fn share_at(&self, long: Fx) -> Fx {
        share_of(self.full - long, self.full - self.shortest)
    }

    pub fn act(
        &self,
        winch: &mut Winch,
        action: &str,
        who: Option<Thing>,
    ) -> Result<bool, &'static str> {
        if self.driven_by.is_some() {
            return Err("a wheel moves it");
        }
        let goal = match action {
            "wind_up" => Some(self.shortest),
            "let_out" => Some(self.full),
            _ => None,
        };
        let changed = winch.goal != goal;
        (winch.goal, winch.by) = (goal, who);
        Ok(changed)
    }

    pub fn answer(&self, winch: &Winch, reading: &str) -> Kept {
        if reading == "is_fully_wound" {
            return Kept::Flag(winch.end == Some(true));
        }
        let percent = self.share_at(winch.long) * Fx::from_int(100);
        Kept::Whole((percent + Fx::from_ratio(1, 2)).floor_to_int())
    }

    pub fn keep(&self, winch: &Winch, done: &mut ObjectProgress) {
        if *winch != self.at_start() && self.driven_by.is_none() {
            done.share = self.share_at(winch.long);
            done.goal = winch.goal.map(|goal| self.share_at(goal));
        }
    }

    pub fn lay(&self, winch: &mut Winch, done: &ObjectProgress) {
        let was_wound = Some(done.share).filter(|share| *share > Fx::ZERO);
        let goal = done.goal.or(was_wound);
        winch.goal = goal.map(|share| self.long_at(share));
    }

    fn wanted(&self, winch: &Winch, turned: Option<&crank::Turned>, is_loaded: bool) -> Option<Fx> {
        let Some(turned) = turned else {
            return winch.goal;
        };
        let is_left_alone = !turned.is_moved && !turned.is_locked;
        let runs = self.runs_back > Fx::ZERO && is_left_alone && is_loaded;
        (!runs).then(|| self.long_at(turned.share))
    }

    fn moves_by(&self, winch: &mut Winch, wanted: Option<Fx>, load: Option<&Load>) -> Fx {
        if let Some(wanted) = wanted {
            winch.speed = Fx::ZERO;
            let by = (wanted - winch.long).clamp(-self.speed, self.speed);
            return by;
        }
        let slack = SLACK_FROM + winch.speed * TICKS_A_LOAD_LAGS;
        let is_taut = load.is_some_and(|load| load.away + slack >= winch.long);
        winch.speed = if is_taut && winch.long < self.full {
            (winch.speed + SPEED_GAINED_IN_A_TICK).min(self.runs_back)
        } else {
            Fx::ZERO
        };
        winch.speed
    }

    fn end_at(&self, winch: &Winch) -> Option<bool> {
        if winch.long <= self.shortest {
            Some(true)
        } else if winch.long >= self.full {
            Some(false)
        } else {
            winch.end.filter(|is_wound| {
                let left = if *is_wound {
                    winch.long - self.shortest
                } else {
                    self.full - winch.long
                };
                left < AN_END_IS_LEFT_BY
            })
        }
    }
}

impl Objects {
    pub(crate) fn wind(
        &mut self,
        (world, physics): (&mut World, &mut PhysicsWorld),
        row: &Row,
        plan: &WinchPlan,
        (winch, load): (&mut Winch, Option<Load>),
        (top, loudness): (Location, Fx),
    ) -> bool {
        let wheel = plan.driven_by.as_deref();
        let turned = wheel.and_then(|wheel| crank::turned(self, world, wheel));
        let wanted = plan.wanted(winch, turned.as_ref(), load.is_some());
        let before = winch.long;
        let by = plan.moves_by(winch, wanted, load.as_ref());
        if by < Fx::ZERO && load.is_some_and(|load| load.is_caught(physics, top)) {
            return false;
        }
        winch.long = (before + by).clamp(plan.shortest, plan.full);
        if winch.long == before {
            return false;
        }
        if let Some(turned) = turned {
            winch.by = turned.by;
        }
        if let Some(wheel) = wheel.filter(|_| wanted.is_none()) {
            crank::turn_back(self, world, wheel, plan.share_at(winch.long));
        }
        if let Some(entity) = row.entity {
            physics.wind(entity, winch.long);
        }
        if (winch.long - winch.sounded_at).abs() >= SOUNDS_EVERY {
            winch.sounded_at = winch.long;
            self.sound(&plan.sound, top);
            self.noise_by(winch.by.as_ref(), top, loudness);
        }
        let end = plan.end_at(winch);
        if let Some(is_wound) = end.filter(|_| end != winch.end) {
            let event = if is_wound { "fully_wound" } else { "fully_out" };
            self.raise(row, event, winch.by.clone());
        }
        winch.end = end;
        true
    }
}
