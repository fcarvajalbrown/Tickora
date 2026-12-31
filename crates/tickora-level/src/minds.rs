use tickora        lines.extend(of_one(watcher, mind));core::noise::Location;
use tickora_objects::{CreatureMind, Watcher};
use tickora_render::Lines;
use tickora_render::math::Vec3;

use crate::outlines::{ABOVE_THE_FLOOR_CM, Color, HEARS, SEES_DARK, SEES_LIT, arc, small};

pub const GOES_TO: Color = [255, 0, 255, 255];
pub const LAST_KNOWN: Color = [255, 0, 0, 255];
pub const SEES_HIM: Color = [90, 255, 120, 255];
pub const NOISE: Color = [240, 240, 240, 255];
const EYES_CM: f64 = 165.0;
const CHEST_CM: f64 = 100.0;
const GOAL_CM: f64 = 20.0;
const LAST_KNOWN_CM: f64 = 30.0;
const NOISE_CM: f64 = 10.0;
const WHOLE_TURN: f64 = 360.0;

pub const LEGEND: [(Color, &str); 7] = [
    (GOES_TO, "Where         let of_nobody = lines(&watcher, Some("nobody"));
        assert!(of_nobody.iter().all(|set| set.color == NOISE)); goes, and its way"),
    (LAST_KNOWN, "Where it last saw or heard the player"),
    (SEES_HIM, "It has the player in sight"),
    (SEES_LIT, "How far it sees him in the light he stands in"),
    (SEES_DARK, "How far it sees him in the dark he stands in"),
    (HEARS, "What it heard last"),
    (NOISE, "A noise, and how far it is heard"),
];

fn vector(at: Location) -> Vec3 {
    [at.x, at.y, at.z].map(|part| part.to_f64())
}

fn above(at: Location, cm: f64) -> Vec3 {
    let [x, y, z] = vector(at);
    [x, y, z + cm]
}

fn ball(middle: Vec3, radius: f64) -> Vec<[f32; 3]> {
    let flat = arc([0.0; 3], radius, 0.0, WHOLE_TURN);
    let moved = |[x, y, z]: [f32; 3]| {
        let [to_x, to_y, to_z] = small(middle);
        [x + to_x, y + to_y, z + to_z]
    };
    let turned: [fn([f32; 3]) -> [f32; 3]; 3] = [
        |[x, y, z]| [x, y, z],
        |[x, y, z]| [x, z, y],
        |[x, y, z]| [z, x, y],
    ];
    let circles = turned.into_iter().map(|turn| flat.iter().copied().map(turn));
    circles.flatten().map(moved).collect()
}

fn slice(mind: &CreatureMind) -> Vec<[f32; 3]> {
    let [x, y] = mind.sight.ahead.map(f64::from);
    if x == 0.0 && y == 0.0 {
        return Vec::new();
    }
    let ahead = y.atan2(x).to_degrees();
    let (part, whole) = mind.sight.cosine_squared;
    let half = (f64::from(part) / f64::from(whole)).sqrt().acos();
    let half = half.to_degrees();
    let radius = f64::from(mind.sight.reach_cm);
    let middle = above(mind.at, ABOVE_THE_FLOOR_CM);
    let mut ends = arc(middle, radius, ahead - half, ahead + half);
    for side in [ahead - half, ahead + half] {
        let (sine, cosine) = side.to_radians().sin_cos();
        let edge = [
            middle[0] + radius * cosine,
            middle[1] + radius * sine,
            middle[2],
        ];
        ends.extend([small(middle), small(edge)]);
    }
    ends
}

fn way(mind: &CreatureMind) -> Vec<[f32; 3]> {
    let Some(goal) = mind.goes_to else {
        return Vec::new();
    };
    let goal = above(goal, GOAL_CM);
    let mut ends = ball(goal, GOAL_CM);
    let mut from = above(mind.at, ABOVE_THE_FLOOR_CM);
    for to in &mind.way {
        let to = above(*to, ABOVE_THE_FLOOR_CM);
        ends.extend([small(from), small(to)]);
        from = to;
    }
    ends
}

fn of_one(watcher: &Watcher, mind: &CreatureMind) -> Vec<Lines> {
    let colored = |ends, color| Lines { ends, color };
    let mut lines = vec![colored(way(mind), GOES_TO)];
    if let Some(known) = watcher.last_known(&mind.id) {
        let ends = ball(above(known.at, LAST_KNOWN_CM), LAST_KNOWN_CM);
        lines.push(colored(ends, LAST_KNOWN));
    }
    if !mind.is_asleep {
        let color = if mind.sight.is_lit {
            SEES_LIT
        } else {
            SEES_DARK
        };
        lines.push(colored(slice(mind), color));
    }
    if mind.sight.hidden.is_none() {
        let ends = [above(mind.at, EYES_CM), above(mind.sight.player, CHEST_CM)].map(small);
        lines.push(colored(ends.to_vec(), SEES_HIM));
    }
    if let Some((_, noise)) = watcher.last_heard(&mind.id) {
        let ends = [above(noise.at, NOISE_CM), above(mind.at, EYES_CM)].map(small);
        lines.push(colored(ends.to_vec(), HEARS));
    }
    lines
}

fn noises(watcher: &Watcher, only: Option<&CreatureMind>) -> Lines {
    let mut ends = Vec::new();
    for (_, noise) in watcher.noises() {
        let carries = match only {
            Some(mind) => mind.hears_to_cm * noise.loudness,
            None => noise.carries_cm,
        };
        ends.extend(ball(above(noise.at, NOISE_CM), NOISE_CM));
        let middle = above(noise.at, ABOVE_THE_FLOOR_CM);
        ends.extend(arc(middle, carries.to_f64(), 0.0, WHOLE_TURN));
    }
    Lines { ends, color: NOISE }
}

pub fn lines(watcher: &Watcher, only: Option<&str>) -> Vec<Lines> {
    let chosen = only.and_then(|only| watcher.mind(only));
    let minds = watcher.minds.iter().flatten();
    let minds = minds.filter(|mind| only.is_none() || chosen.is_some_and(|it| it.id == mind.id));
    let mut lines = vec![noises(watcher, chosen)];
    for mind in minds {
        let is_seen = mind.sight.hidden.is_none();
        let player = Some(mind.sight.player).filter(|_| is_seen);
        lines.extend(of_one(watcher, mind, player));
    }
    lines.retain(|set| !set.ends.is_empty());
    lines
}

#[cfg(test)]
mod tests {
    use tickora_core::fx::Fx;
    use tickora_objects::{Glance, Hidden, Maker, NoiseMade, Sensed, Sight};

    use super::*;

    fn at(x: i32, y: i32) -> Location {
        Location::new(Fx::from_int(x), Fx::from_int(y), Fx::ZERO)
    }

    fn mind(id: &str, hidden: Option<Hidden>) -> CreatureMind {
        CreatureMind {
            id: id.to_string(),
            name: String::new(),
            at: at(0, 0),
            is_asleep: false,
            does: "hunts the player".to_string(),
            why: "it sees him".to_string(),
            goes_to: Some(at(300, 400)),
            way: vec![at(300, 0), at(300, 400)],
            is_cut_off: false,
            sight: Sight {
                ahead: [1, 0],
                cosine_squared: (5_000, 10_000),
                reach_cm: 1_000,
                is_lit: true,
                lights: Vec::new(),
                player: at(500, 0),
                away_cm: Fx::from_int(500),
                hidden,
                notices_percent: 100,
            },
            hears_to_cm: Fx::from_int(200),
            leaves_alone: Vec::new(),
        }
    }

    fn watcher() -> Watcher {
        let noise = NoiseMade {
            at: at(-700, 0),
            loudness: Fx::ONE,
            carries_cm: Fx::from_int(1_800),
            by: Maker::Player,
        };
        let mut watcher = Watcher::default();
        watcher.look(Glance {
            level: String::new(),
            tick: 1,
            noises: vec![noise],
            creatures: vec![Sensed {
                creature: "one".to_string(),
                sees_him_at: None,
                hears: Some(noise),
            }],
        });
        watcher.minds = Some(vec![mind("one", None), mind("two", Some(Hidden::NotAhead))]);
        watcher
    }

    fn of(lines: &[Lines], color: Color) -> Vec<&Lines> {
        lines.iter().filter(|set| set.color == color).collect()
    }

    fn farthest(ends: &[[f32; 3]], [x, y]: [f32; 2]) -> f32 {
        let away = ends.iter().map(|end| (end[0] - x).hypot(end[1] - y));
        away.fold(0.0, f32::max)
    }

    #[test]
    fn the_target_and_the_way_there_are_drawn_for_all_or_for_one() {
        let watcher = watcher();
        let all = lines(&watcher, None);
        assert_eq!(of(&all, GOES_TO).len(), 2);
        let one = lines(&watcher, Some("two"));
        let ways = of(&one, GOES_TO);
        assert_eq!(ways.len(), 1);
        let ends = &ways[0].ends;
        let way = &ends[ends.len() - 4..];
        let corners = [[0.0, 0.0], [300.0, 0.0], [300.0, 0.0], [300.0, 400.0]];
        assert!(way.iter().zip(corners).all(|(end, at)| end[..2] == at));
        assert!(farthest(&ends[..ends.len() - 4], [300.0, 400.0]) < 20.1);
        assert!(lines(&watcher, Some("nobody")).iter().all(|it| it.color == NOISE));
    }

    #[test]
    fn who_sees_the_player_has_a_line_to_him_and_who_heard_him_a_mark() {
        let watcher = watcher();
        let drawn = |id: &str, color: Color| !of(&lines(&watcher, Some(id)), color).is_empty();
        for color in [SEES_HIM, LAST_KNOWN, HEARS] {
            assert!(drawn("one", color) && !drawn("two", color), "{color:?}");
        }
    }

    #[test]
    fn a_noise_reaches_as_far_as_the_best_ears_or_those_of_the_chosen_one() {
        let watcher = watcher();
        for (only, reach) in [(None, 1_800.0), (Some("two"), 200.0)] {
            let all = lines(&watcher, only);
            let noise = &of(&all, NOISE)[0].ends;
            assert!((farthest(noise, [-700.0, 0.0]) - reach).abs() < 0.1);
        }
    }

    #[test]
    fn it_sees_as_wide_as_its_settings_say_where_it_looks() {
        let watcher = watcher();
        let all = lines(&watcher, Some("two"));
        let slice = &of(&all, SEES_LIT)[0].ends;
        assert!((farthest(slice, [0.0, 0.0]) - 1_000.0).abs() < 0.1);
        let widest = slice.iter().map(|end| end[1]).fold(0.0, f32::max);
        assert!((widest - 707.1).abs() < 0.2, "{widest}");
        assert!(slice.iter().all(|end| end[0] >= 0.0));
    }
}
