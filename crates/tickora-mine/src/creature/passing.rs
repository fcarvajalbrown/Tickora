use tickora_render::Scene3;

use super::mare::{self, Backdrop, Body};
use super::smooth;
use crate::passing::{COMES_FROM_CM, GOES_TO_CM};
use crate::sim::Mine;

const GLEAM_RISES_CM: f64 = 180.0;

#[derive(Clone, Copy, Debug)]
pub struct Gait {
    previous: Option<Body>,
    current: Option<Body>,
}

impl Gait {
    pub fn new(mine: &Mine, tick: u64) -> Gait {
        let body = body_of(mine, tick);
        Gait {
            previous: body,
            current: body,
        }
    }

    pub fn step(&mut self, mine: &Mine, tick: u64) {
        self.previous = self.current;
        self.current = body_of(mine, tick);
    }

    pub fn sample(&self, alpha: f64) -> Option<Body> {
        match (self.previous, self.current) {
            (Some(from), Some(to)) => Some(from.stepping_to(to, alpha)),
            (_, current) => current,
        }
    }
}

pub fn body_of(mine: &Mine, tick: u64) -> Option<Body> {
    let passing = mine.passing();
    if !passing.is_seen() || mine.dream().is_some() {
        return None;
    }
    let (at, to) = (mine.passing_location(), passing.to);
    let way = [(to.x - at.x).to_f64(), (to.y - at.y).to_f64()];
    let at = [at.x.to_f64(), at.y.to_f64(), at.z.to_f64()];
    let come = f64::from(COMES_FROM_CM + GOES_TO_CM) - way[0].hypot(way[1]);
    let heading = way[1].atan2(way[0]).to_degrees();
    let body = Body::walking_by(at, heading, passing.gait.to_f64(), tick);
    Some(body.against(if passing.under_a_lamp {
        Backdrop::Lamp
    } else {
        Backdrop::Gleam(smooth(way[0].hypot(way[1]).min(come) / GLEAM_RISES_CM))
    }))
}

pub(crate) fn stand_in(scene: &mut Scene3, body: Option<Body>) {
    if let Some(body) = body {
        mare::vanish(scene);
        mare::stand_in(scene, &body);
    }
}

pub fn join(scene: &mut Scene3, body: Option<Body>) {
    if let Some(body) = body {
        mare::vanish(scene);
        mare::appear(scene, &body);
    }
}
