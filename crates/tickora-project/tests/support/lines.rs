use tickora_core::rng::Rng;
use tickora_project::{Kind, Line};

use crate::support;

pub fn lines(rng: &mut Rng, kind: &Kind) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    for _ in 0..rng.below(4) {
        let events = kind.events();
        if events.is_empty() {
            break;
        }
        let when = &events[rng.below(events.len() as u32) as usize].name;
        let run = support::pick(rng, &["lights_out", "door_slams", "f", "try_2"]);
        if !lines.iter().any(|it| (it.when(), it.run()) == (when, run)) {
            lines.push(Line::new(when, run, rng.chance(1, 2)).unwrap());
        }
    }
    lines
}
