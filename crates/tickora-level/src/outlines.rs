use tickora_project::{Hundredths, Object, Value};
use tickora_render::Lines;

use crate::shape::corners;
use crate::view::Source;

pub type Color = [u8; 4];

pub const TRIGGER: Color = [255, 165, 60, 255];
pub const NO_GO: Color = [255, 70, 70, 255];
pub const SEES_LIT: Color = [255, 230, 90, 255];
pub const SEES_DARK: Color = [120, 150, 255, 255];
pub const HEARS: Color = [110, 230, 230, 255];
pub const CATCHES: Color = [255, 80, 70, 255];
const ASLEEP_ALPHA: u8 = 90;
const VOLUMES: [&str; 14] = [
    "area",
    "checkpoint",
    "echo_zone",
    "exit",
    "hiding_spot",
    "ladder",
    "ledge",
    "light_box",
    "no_go_area",
    "particles",
    "stick_area",
    "trigger",
    "water",
    "zoom_area",
];
const CREATURE: &str = "creature";
pub(crate) const ABOVE_THE_FLOOR_CM: f64 = 10.0;
const DEGREES_A_SIDE: f64 = 5.0;

pub(crate) fn small(at: [f64; 3]) -> [f32; 3] {
    at.map(|part| part as f32)
}

fn number(object: &Object, source: Source, name: &str) -> Option<f64> {
    match object.get(source.kinds, name)? {
        Value::Fixed(number) => Some(Hundredths::to_f64(*number)),
        _ => None,
    }
}

fn shown(source: Source<'_>) -> impl Iterator<Item = &Object> {
    let hidden = source.hidden;
    source
        .level
        .objects()
        .filter(move |object| !hidden.contains(object.id()))
}

pub fn volumes(source: Source) -> Lines {
    boxes_of(source, &VOLUMES, TRIGGER)
}

pub fn boxes_of(source: Source, kinds: &[&str], color: Color) -> Lines {
    let volumes = shown(source).filter(|it| kinds.contains(&it.base_kind(source.kinds)));
    let mut ends = Vec::new();
    for corners in volumes.filter_map(|object| corners(object, source)) {
        for from in 0..corners.len() {
            for side in [1, 2, 4] {
                if from & side == 0 {
                    ends.extend([corners[from], corners[from | side]].map(small));
                }
            }
        }
    }
    Lines { ends, color }
}

pub(crate) fn arc(middle: [f64; 3], radius: f64, from: f64, to: f64) -> Vec<[f32; 3]> {
    let sides = ((to - from) / DEGREES_A_SIDE).ceil().max(1.0) as usize;
    let at = |side: usize| {
        let turn = (from + (to - from) * side as f64 / sides as f64).to_radians();
        small([
            middle[0] + radius * turn.cos(),
            middle[1] + radius * turn.sin(),
            middle[2],
        ])
    };
    (0..sides)
        .flat_map(|side| [at(side), at(side + 1)])
        .collect()
}

fn senses_of(object: &Object, source: Source) -> Option<Vec<Lines>> {
    let reach = |name| number(object, source, name);
    let mut middle = object.at.map(Hundredths::to_f64);
    middle[2] += ABOVE_THE_FLOOR_CM;
    let yaw = object.turn[1].to_f64();
    let half = reach("sees_wide")? / 2.0;
    let asleep = object.get(source.kinds, "asleep") == Some(&Value::Flag(true));
    let colored = |ends, [red, green, blue, alpha]: Color| Lines {
        ends,
        color: [red, green, blue, if asleep { ASLEEP_ALPHA } else { alpha }],
    };
    let slice = |radius: f64| {
        let mut ends = arc(middle, radius, yaw - half, yaw + half);
        for side in [yaw - half, yaw + half] {
            let turn = side.to_radians();
            let edge = [
                middle[0] + radius * turn.cos(),
                middle[1] + radius * turn.sin(),
                middle[2],
            ];
            ends.extend([small(middle), small(edge)]);
        }
        ends
    };
    let ring = |radius: f64| arc(middle, radius, 0.0, 360.0);
    Some(vec![
        colored(slice(reach("sees_lit_to")?), SEES_LIT),
        colored(slice(reach("sees_dark_to")?), SEES_DARK),
        colored(ring(reach("hears_to")?), HEARS),
        colored(ring(reach("catches_at")?), CATCHES),
    ])
}

pub fn senses(source: Source) -> Vec<Lines> {
    let creatures = shown(source).filter(|it| it.base_kind(source.kinds) == CREATURE);
    let senses = creatures.filter_map(|creature| senses_of(creature, source));
    senses.flatten().collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use tickora_project::{Kinds, Level, ObjectId};

    use super::*;
    use crate::{NOTHING_ADDED, ProjectAssets};

    fn with_source<T>(objects: Vec<Object>, hide: &[&str], act: impl FnOnce(Source) -> T) -> T {
        let kinds = Kinds::engine();
        let mut level = Level::new("Room");
        for object in objects {
            level.insert(&kinds, object).unwrap();
        }
        let hidden: BTreeSet<ObjectId> = hide.iter().map(|id| ObjectId::new(id).unwrap()).collect();
        let assets = ProjectAssets::default();
        act(Source {
            level: &level,
            kinds: &kinds,
            assets: assets.set(),
            hidden: &hidden,
            added: &NOTHING_ADDED,
        })
    }

    fn object(id: &str, kind: &str) -> Object {
        let at = [100, 200, 0].map(Hundredths::whole);
        Object::new(ObjectId::new(id).unwrap(), kind, at)
    }

    fn farthest(lines: &Lines) -> f32 {
        let away = |end: &[f32; 3]| (end[0] - 100.0).hypot(end[1] - 200.0);
        lines.ends.iter().map(away).fold(0.0, f32::max)
    }

    #[test]
    fn a_volume_has_twelve_lines_and_a_hidden_one_has_none() {
        let two = || {
            vec![
                object("area-aaaa", "area"),
                object("trigger-bbbb", "trigger"),
            ]
        };
        let both = with_source(two(), &[], volumes);
        assert_eq!(both.ends.len(), 2 * 12 * 2);
        let one = with_source(two(), &["area-aaaa"], volumes);
        assert_eq!(one.ends.len(), 12 * 2);
        let lamp = vec![object("start-cccc", "start")];
        assert!(with_source(lamp, &[], volumes).ends.is_empty());
    }

    #[test]
    fn every_kind_that_is_a_box_is_outlined() {
        for kind in VOLUMES {
            let lines = with_source(vec![object("box-aaaa", kind)], &[], volumes);
            assert_eq!(lines.ends.len(), 12 * 2, "{kind}");
        }
    }

    #[test]
    fn a_creature_reaches_as_far_as_its_settings_say() {
        let creature = || vec![object("creature-aaaa", "creature")];
        let lines = with_source(creature(), &[], senses);
        assert_eq!(lines.len(), 4);
        let reaches = lines.iter().map(farthest);
        for (reach, wanted) in reaches.zip([1_400.0, 220.0, 1_800.0, 95.0]) {
            assert!((reach - wanted).abs() < 0.1, "{reach} is not {wanted}");
        }
        assert!(with_source(creature(), &["creature-aaaa"], senses).is_empty());
    }

    #[test]
    fn a_creature_looks_where_it_is_turned() {
        let mut creature = object("creature-aaaa", "creature");
        creature.turn[1] = Hundredths::whole(90);
        let sees = with_source(vec![creature], &[], senses).remove(0);
        assert!(sees.ends.iter().all(|end| end[1] >= 199.9));
        assert!(sees.ends.iter().any(|end| end[1] > 1_590.0));
    }
}
