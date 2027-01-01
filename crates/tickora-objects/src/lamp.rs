use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_physics::Axes;
use tickora_physics::turn::sin_cos;
use tickora_play::Prompt;
use tickora_project::{Hundredths, Object};
use tickora_script::Thing;

use crate::events::hash_text;
use crate::hand::Offer;
use crate::plan::Row;
use crate::progress::{ObjectProgress, changed};
use crate::shine::{Shine, fixed};
use crate::stages::{Objects, Seen};
use crate::volume::Volume;
use crate::waiting::ticks;

const SIDE_CM: i16 = 20;
const TICKS_OF_A_FLICKER: u64 = 5;
const FLICKER_STEPS: u32 = 1_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LampState {
    pub lit: bool,
    pub fade: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct LampPlan {
    at: Location,
    forward: Location,
    reach: Fx,
    cosine_of_the_cone: Option<Fx>,
    has_strength: bool,
    fade_ticks: u32,
    flicker: Fx,
    may_light: bool,
    may_put_out: bool,
    shine: Shine,
    volume: Volume,
    light_sound: String,
    out_sound: String,
    pub goes_out_in_water: bool,
}

impl Component for LampState {
    const NAME: &'static str = "placed_lamp";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.lit);
        hasher.write_u32(self.fade);
    }

    fn fields(&self) -> Fields {
        vec![
            ("lit", FieldValue::Bool(self.lit)),
            ("fade", FieldValue::Int(self.fade.into())),
        ]
    }
}

impl LampPlan {
    pub fn new(object: &Object, row: &Row) -> LampPlan {
        let [pitch, yaw, roll] = object.turn.map(Hundredths::to_fx);
        let width = row.number("fov").to_fx();
        let half_width = width / Fx::from_int(2);
        let by_hand = row.text("by_hand");
        let at = Volume::place_of(object);
        let reach = row.number("attenuation_radius").to_fx();
        LampPlan {
            at,
            shine: Shine {
                at,
                color: row.color("color").map(fixed),
                strength: fixed(row.real("intensity")),
                reach,
            },
            forward: Axes::from_degrees(pitch, yaw, roll).forward,
            reach,
            cosine_of_the_cone: (width > Fx::ZERO).then(|| sin_cos(half_width).1),
            has_strength: row.is_above_zero("intensity"),
            fade_ticks: ticks(row.number("fade")),
            flicker: row.share("flicker"),
            may_light: by_hand != "nobody",
            may_put_out: by_hand == "both",
            volume: Volume::new(object, [Hundredths::whole(SIDE_CM); 3]),
            light_sound: row.text("light_sound"),
            out_sound: row.text("out_sound"),
            goes_out_in_water: row.flag("goes_out_in_water"),
        }
    }

    pub fn at_start(&self, row: &Row) -> LampState {
        let lit = row.flag("lit");
        LampState {
            lit,
            fade: if lit { self.fade_ticks } else { 0 },
        }
    }

    pub fn place(&self) -> Location {
        self.at
    }

    fn reaches(&self, at: Location) -> bool {
        let raw = |to: Fx, from: Fx| i128::from(to.raw()) - i128::from(from.raw());
        let away = [
            raw(at.x, self.at.x),
            raw(at.y, self.at.y),
            raw(at.z, self.at.z),
        ];
        let squares: i128 = away.iter().map(|part| part * part).sum();
        let far = squares.unsigned_abs().isqrt().cast_signed();
        if far > i128::from(self.reach.raw()) {
            return false;
        }
        let Some(cosine) = self.cosine_of_the_cone else {
            return true;
        };
        let forward = [self.forward.x, self.forward.y, self.forward.z];
        let along = away.iter().zip(forward);
        let along: i128 = along.map(|(part, way)| part * i128::from(way.raw())).sum();
        along >= far * i128::from(cosine.raw())
    }

    fn share_of_its_light(&self, state: &LampState) -> Fx {
        if self.fade_ticks == 0 {
            Fx::from_int(state.lit.into())
        } else {
            Fx::from_ratio(state.fade.into(), self.fade_ticks.into()).min(Fx::ONE)
        }
    }

    fn may_be_used(&self, state: &LampState) -> bool {
        if state.lit {
            self.may_put_out
        } else {
            self.may_light
        }
    }
}

pub(crate) fn lights(world: &World, row: &Row, plan: &LampPlan, seen: &Seen) -> bool {
    let state = row.entity.and_then(|it| world.get::<LampState>(it));
    if !plan.has_strength || !state.is_some_and(|state| state.lit) {
        return false;
    }
    let middle = seen.feet.z + (seen.eye.z - seen.feet.z) / Fx::from_int(2);
    let chest = Location::new(seen.eye.x, seen.eye.y, middle);
    [seen.eye, chest]
        .into_iter()
        .any(|at| plan.reaches(at) && (seen.is_clear)(plan.at, at))
}

pub(crate) fn light_at(
    world: &World,
    row: &Row,
    plan: &LampPlan,
    at: Location,
    is_clear: &dyn Fn(Location, Location) -> bool,
) -> [Fx; 3] {
    let state = row.entity.and_then(|it| world.get::<LampState>(it));
    let Some(state) = state.filter(|_| plan.reaches(at) && is_clear(plan.at, at)) else {
        return Shine::DARK;
    };
    let share = plan.share_of_its_light(state);
    plan.shine.falls_on(at).map(|part| part * share)
}

pub(crate) fn steady_brightness(world: &World, row: &Row, plan: &LampPlan) -> Option<Fx> {
    let state = world.get::<LampState>(row.entity?)?;
    Some(plan.share_of_its_light(state))
}

pub(crate) fn brightness(world: &World, row: &Row, plan: &LampPlan, tick: u64) -> Option<Fx> {
    let share = steady_brightness(world, row, plan)?;
    let dimmed_at = |step: u64| {
        let mut hasher = StateHasher::new();
        hash_text(&mut hasher, &row.id);
        hasher.write_u64(step);
        let drawn = Rng::from_seed(hasher.finish()).below(FLICKER_STEPS + 1);
        Fx::from_ratio(drawn.into(), FLICKER_STEPS.into())
    };
    let step = tick / TICKS_OF_A_FLICKER;
    let within = (tick % TICKS_OF_A_FLICKER) as i64;
    let on_the_way = Fx::from_ratio(within, TICKS_OF_A_FLICKER as i64);
    let (from, to) = (dimmed_at(step), dimmed_at(step + 1));
    let dimmed = from + (to - from) * on_the_way;
    Some(share * (Fx::ONE - plan.flicker * dimmed))
}

pub(crate) fn offer(world: &World, row: &Row, plan: &LampPlan) -> Option<Offer> {
    let state = world.get::<LampState>(row.entity?)?;
    plan.may_be_used(state).then(|| Offer {
        prompt: Prompt::offer(if state.lit {
            "put out the lamp"
        } else {
            "light the lamp"
        }),
        volumes: vec![plan.volume.clone()],
    })
}

pub(crate) fn act_used(objects: &mut Objects, world: &mut World, row: &Row, plan: &LampPlan) {
    let state = row.entity.and_then(|it| world.get::<LampState>(it));
    if state.is_some_and(|state| plan.may_be_used(state)) {
        act(objects, world, row, plan, "toggle", Some(Thing::Player));
    } else {
        objects.note(row, None, "cannot be used: the player may not do that");
    }
}

pub(crate) fn act(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    plan: &LampPlan,
    action: &str,
    who: Option<Thing>,
) -> bool {
    let is_drowned = objects.is_drowned(world, plan);
    let state = row.entity.and_then(|it| world.get_mut::<LampState>(it));
    let Some(state) = state else {
        return false;
    };
    let lit = match action {
        "light" => true,
        "put_out" => false,
        _ => !state.lit,
    };
    if lit == state.lit || lit && is_drowned {
        return false;
    }
    state.lit = lit;
    let (event, sound) = if lit {
        ("lit", &plan.light_sound)
    } else {
        ("put_out", &plan.out_sound)
    };
    objects.raise(row, event, who);
    objects.sound(sound, plan.at);
    true
}

pub(crate) fn step(world: &mut World, row: &Row, plan: &LampPlan) {
    let state = row.entity.and_then(|it| world.get_mut::<LampState>(it));
    if let Some(state) = state {
        state.fade = if state.lit {
            (state.fade + 1).min(plan.fade_ticks)
        } else {
            state.fade.saturating_sub(1)
        };
    }
}

pub(crate) fn keep(world: &World, row: &Row, plan: &LampPlan, done: &mut ObjectProgress) {
    let state = row.entity.and_then(|it| world.get::<LampState>(it));
    done.lit = state.and_then(|state| changed(state.lit, &plan.at_start(row).lit));
}

pub(crate) fn lay(world: &mut World, row: &Row, plan: &LampPlan, done: &ObjectProgress) {
    let state = row.entity.and_then(|it| world.get_mut::<LampState>(it));
    if let (Some(state), Some(lit)) = (state, done.lit) {
        *state = LampState {
            lit,
            fade: if lit { plan.fade_ticks } else { 0 },
        };
    }
}
