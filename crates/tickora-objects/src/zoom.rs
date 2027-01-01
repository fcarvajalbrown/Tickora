use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::{CharacterInput, CharacterMovement};
use tickora_play::{Mover, MoverTuning, Prompt};
use tickora_project::Object;
use tickora_script::Thing;

use crate::events::hash_text;
use crate::hand::Offer;
use crate::plan::{Body, Plan, Row};
use crate::stages::{Objects, Seen};
use crate::volume::Volume;
use crate::waiting::ticks;

pub(crate) const ZOOMED: &str = "zoomed";
const STEP_BACK: &str = "step back";
const HALF_TURN: i32 = 18_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZoomState {
    ticks_looked_at: u32,
    waits_for_him_to_look_away: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Zoomed {
    area: String,
    share_in: u32,
    ticks_near: u32,
    goes_back: bool,
    has_let_go_of_the_keys: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Near {
    pub share: Fx,
    pub view_width: Fx,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StartsBy {
    Use,
    Look,
    Action,
}

#[derive(Clone, Debug)]
pub(crate) struct ZoomPlan {
    volume: Volume,
    eye: Location,
    yaw: i32,
    pitch: i32,
    looks_around: i32,
    view_width: Fx,
    starts_by: StartsBy,
    prompt: String,
    look_ticks: u32,
    look_distance: Fx,
    ticks: u32,
    walking_leaves: bool,
    lasts: u32,
}

impl Component for ZoomState {
    const NAME: &'static str = "zoom_area";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.ticks_looked_at);
        hasher.write_bool(self.waits_for_him_to_look_away);
    }

    fn fields(&self) -> Fields {
        vec![(
            "ticks_looked_at",
            FieldValue::Int(self.ticks_looked_at.into()),
        )]
    }
}

impl Zoomed {
    pub fn hash_into(&self, hasher: &mut StateHasher) {
        hash_text(hasher, ZOOMED);
        hash_text(hasher, &self.area);
        hasher.write_u32(self.share_in);
        hasher.write_u32(self.ticks_near);
        hasher.write_bool(self.goes_back);
        hasher.write_bool(self.has_let_go_of_the_keys);
    }
}

fn hundredths(degrees: Fx) -> i32 {
    (degrees * Fx::from_int(100)).floor_to_int() as i32
}

impl ZoomPlan {
    pub fn new(object: &Object, row: &Row) -> ZoomPlan {
        let volume = Volume::new(object, row.size());
        let ahead = Location::new(row.number("distance").to_fx(), Fx::ZERO, Fx::ZERO);
        let [pitch, yaw, _] = row.turn;
        ZoomPlan {
            eye: volume.point(ahead),
            volume,
            yaw: hundredths(yaw) + HALF_TURN,
            pitch: -hundredths(pitch),
            looks_around: row.number("looks_around").count() as i32,
            view_width: row.number("view_width").to_fx(),
            starts_by: match row.text("starts_by").as_str() {
                "look" => StartsBy::Look,
                "action" => StartsBy::Action,
                _ => StartsBy::Use,
            },
            prompt: row.text("prompt"),
            look_ticks: ticks(row.number("look_time")).max(1),
            look_distance: row.number("look_distance").to_fx(),
            ticks: ticks(row.number("time")).max(1),
            walking_leaves: row.flag("walking_leaves"),
            lasts: ticks(row.number("lasts")),
        }
    }
}

pub(crate) fn plan_of<'a>(plan: &'a Plan, id: &str) -> Option<(&'a Row, &'a ZoomPlan)> {
    let row = plan.row(id)?;
    match &row.body {
        Body::Zoom(zoom) => Some((row, zoom)),
        _ => None,
    }
}

pub(crate) fn is_an_area(plan: &Plan, zoomed: &Zoomed) -> bool {
    plan_of(plan, &zoomed.area).is_some()
}

pub(crate) fn offer(plan: &ZoomPlan) -> Option<Offer> {
    let is_offered = plan.starts_by == StartsBy::Use && !plan.prompt.is_empty();
    is_offered.then(|| Offer {
        prompt: Prompt::offer(plan.prompt.clone()),
        volumes: vec![plan.volume.clone()],
    })
}

pub(crate) fn act_used(objects: &mut Objects, row: &Row, plan: &ZoomPlan) {
    if objects.zooms_in_on() == Some(row.id.as_str()) {
        go_back(objects);
    } else if plan.starts_by == StartsBy::Use {
        come_near(objects, row);
    } else {
        objects.note(row, None, "cannot be used: it does not start by use");
    }
}

pub(crate) fn act(objects: &mut Objects, row: &Row, action: &str) -> bool {
    match action {
        "zoom_in" => come_near(objects, row),
        _ => objects.zooms_in_on() == Some(row.id.as_str()) && go_back(objects),
    }
}

fn come_near(objects: &mut Objects, row: &Row) -> bool {
    let is_busy = objects.zoomed().is_some()
        || objects.hides_in().is_some()
        || objects.is_climbing()
        || objects.in_his_hand().is_some()
        || objects.has_ended();
    if !is_busy {
        *objects.zoomed_mut() = Some(Zoomed {
            area: row.id.clone(),
            share_in: 0,
            ticks_near: 0,
            goes_back: false,
            has_let_go_of_the_keys: false,
        });
    }
    !is_busy
}

fn go_back(objects: &mut Objects) -> bool {
    let zoomed = objects.zoomed_mut().as_mut();
    zoomed.is_some_and(|zoomed| !std::mem::replace(&mut zoomed.goes_back, true))
}

pub(crate) fn look(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    plan: &ZoomPlan,
    seen: &Seen,
) {
    if plan.starts_by != StartsBy::Look {
        return;
    }
    let Some(state) = row.entity.and_then(|it| world.get_mut::<ZoomState>(it)) else {
        return;
    };
    if objects.zoomed().is_some() {
        *state = ZoomState {
            ticks_looked_at: 0,
            waits_for_him_to_look_away: true,
        };
        return;
    }
    let met = plan.volume.met_by(seen.eye, seen.gaze, plan.look_distance);
    if !met.is_some_and(|at| (seen.is_clear)(seen.eye, at)) {
        *state = ZoomState::default();
        return;
    }
    if state.waits_for_him_to_look_away {
        return;
    }
    state.ticks_looked_at = (state.ticks_looked_at + 1).min(plan.look_ticks);
    if state.ticks_looked_at == plan.look_ticks {
        come_near(objects, row);
    }
}

impl Objects {
    pub fn zooms_in_on(&self) -> Option<&str> {
        self.zoomed().map(|zoomed| zoomed.area.as_str())
    }

    pub fn near(&self) -> Option<Near> {
        let plan = self.plan();
        let zoomed = self.zoomed()?;
        let (_, zoom) = plan_of(&plan, &zoomed.area)?;
        let share = Fx::from_ratio(zoomed.share_in.into(), zoom.ticks.into());
        let (two, three) = (Fx::from_int(2), Fx::from_int(3));
        Some(Near {
            share: share * share * (three - two * share),
            view_width: zoom.view_width,
        })
    }

    pub(crate) fn eye_near(&self, standing: Location) -> Option<Location> {
        let plan = self.plan();
        let (_, zoom) = plan_of(&plan, self.zooms_in_on()?)?;
        let share = self.near()?.share;
        let between = |from: Fx, to: Fx| from + (to - from) * share;
        Some(Location::new(
            between(standing.x, zoom.eye.x),
            between(standing.y, zoom.eye.y),
            between(standing.z, zoom.eye.z),
        ))
    }

    pub(crate) fn turn_to_what_is_near(&self, tuning: &MoverTuning, mover: &mut Mover) -> bool {
        let plan = self.plan();
        let Some(zoomed) = self.zoomed() else {
            return false;
        };
        let Some((_, zoom)) = plan_of(&plan, &zoomed.area).filter(|_| !zoomed.goes_back) else {
            return true;
        };
        let left = zoom.ticks.saturating_sub(zoomed.share_in).max(1) as i32;
        let aside = (mover.yaw - zoom.yaw + HALF_TURN).rem_euclid(HALF_TURN * 2) - HALF_TURN;
        let back = |turn: i32| {
            let is_there = zoomed.share_in >= zoom.ticks;
            let most = if is_there { zoom.looks_around } else { 0 };
            let beyond = turn - turn.clamp(-most, most);
            -(beyond / left + (beyond % left).signum())
        };
        let (yaw, pitch) = (back(aside), back(mover.pitch - zoom.pitch));
        mover.turn(tuning, yaw, pitch);
        true
    }

    pub(crate) fn step_back_prompt(&self) -> Option<(String, Prompt)> {
        let zoomed = self.zoomed().filter(|zoomed| !zoomed.goes_back)?;
        Some((zoomed.area.clone(), Prompt::offer(STEP_BACK)))
    }

    pub(crate) fn stays_near(
        &mut self,
        world: &World,
        movement: &mut CharacterMovement,
        input: &CharacterInput,
    ) -> bool {
        let plan = self.plan();
        let Some(zoomed) = self.zoomed_mut() else {
            return false;
        };
        movement.velocity = Location::default();
        let Some((row, zoom)) = plan_of(&plan, &zoomed.area) else {
            *self.zoomed_mut() = None;
            return true;
        };
        if zoomed.goes_back {
            zoomed.share_in = zoomed.share_in.saturating_sub(1);
            if zoomed.share_in == 0 {
                *self.zoomed_mut() = None;
                self.raise(row, "went_back", Some(Thing::Player));
            }
            return true;
        }
        let was_near = zoomed.share_in == zoom.ticks;
        zoomed.share_in = (zoomed.share_in + 1).min(zoom.ticks);
        let comes_near = !was_near && zoomed.share_in == zoom.ticks;
        zoomed.ticks_near = zoomed.ticks_near.saturating_add(u32::from(was_near));
        let wants_to_walk = input.forward != 0 || input.right != 0 || input.lean.is_some();
        let walks_away = zoom.walking_leaves && wants_to_walk && zoomed.has_let_go_of_the_keys;
        zoomed.has_let_go_of_the_keys |= !wants_to_walk;
        let is_over = zoom.lasts > 0 && zoomed.ticks_near >= zoom.lasts;
        zoomed.goes_back = walks_away || is_over || !row.is_on(world);
        if comes_near {
            self.raise(row, "came_near", Some(Thing::Player));
        }
        true
    }
}
