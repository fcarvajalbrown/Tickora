use egui::Color32;
use serde::{Deserialize, Serialize};
use tickora_assets::Folder;
use tickora_collision::Parts;
use tickora_level::{Source, corners};
use tickora_project::folder::ASSET_FOLDER;
use tickora_project::{Hundredths, Object, Value};
use tickora_render::Lines;

use crate::acts::Act;
use crate::fields::NOT_PLAYED_YET;
use crate::legend::Row;
use crate::open::OpenProject;

type Color = [u8; 4];

const SOLID: Color = [80, 225, 165, 255];
const TRIGGER: Color = [255, 165, 60, 255];
const SEES_LIT: Color = [255, 230, 90, 255];
const SEES_DARK: Color = [120, 150, 255, 255];
const HEARS: Color = [110, 230, 230, 255];
const CATCHES: Color = [255, 80, 70, 255];
const ASLEEP_ALPHA: u8 = 90;
const VOLUMES: [&str; 4] = ["area", "checkpoint", "exit", "trigger"];
const CREATURE: &str = "creature";
const ABOVE_THE_FLOOR_CM: f64 = 10.0;
const DEGREES_A_SIDE: f64 = 5.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marks {
    pub collision: bool,
    pub triggers: bool,
    pub senses: bool,
}

impl Marks {
    pub fn switch(&mut self, act: Act) -> Option<&mut bool> {
        match act {
            Act::Collision => Some(&mut self.collision),
            Act::Triggers => Some(&mut self.triggers),
            Act::Senses => Some(&mut self.senses),
            _ => None,
        }
    }
}

#[derive(Default)]
pub(crate) struct Drawings {
    solids_at: Option<u64>,
    solids: Lines,
    left_out: Vec<String>,
}

pub fn shows_senses() -> bool {
    !NOT_PLAYED_YET.contains(&CREATURE)
}

fn opaque([red, green, blue, _]: Color) -> Color32 {
    Color32::from_rgb(red, green, blue)
}

fn small(at: [f64; 3]) -> [f32; 3] {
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

fn volumes(source: Source) -> Lines {
    let volumes = shown(source).filter(|it| VOLUMES.contains(&it.base_kind(source.kinds)));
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
    Lines {
        ends,
        color: TRIGGER,
    }
}

fn arc(middle: [f64; 3], radius: f64, from: f64, to: f64) -> Vec<[f32; 3]> {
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

fn senses(object: &Object, source: Source) -> Option<Vec<Lines>> {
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

impl Drawings {
    fn read_the_solids(&mut self, project: &OpenProject) {
        if self.solids_at == Some(project.revision()) {
            return;
        }
        *self = Drawings {
            solids_at: Some(project.revision()),
            ..Drawings::default()
        };
        let Some(level) = project.level() else {
            return;
        };
        let folder = Folder::open(&project.folder().root().join(ASSET_FOLDER));
        let folder = match folder {
            Ok(folder) => folder,
            Err(error) => {
                self.left_out.push(error.to_string());
                return;
            }
        };
        let Parts {
            parts,
            faults,
            warnings,
            ..
        } = tickora_collision::parts(level, project.project().kinds(), &folder);
        let left_out = faults.into_iter().chain(warnings);
        self.left_out = left_out.map(|warning| warning.to_string()).collect();
        let edges = parts.iter().flat_map(|part| part.form.outline()).flatten();
        self.solids = Lines {
            ends: edges
                .map(|at| small([at.x, at.y, at.z].map(|part| part.to_f64())))
                .collect(),
            color: SOLID,
        };
    }

    pub fn lines(&mut self, project: &OpenProject, marks: Marks) -> Vec<Lines> {
        let Some(source) = project.source() else {
            return Vec::new();
        };
        let mut lines = Vec::new();
        if marks.collision {
            self.read_the_solids(project);
            lines.push(self.solids.clone());
        }
        if marks.triggers {
            lines.push(volumes(source));
        }
        if marks.senses && shows_senses() {
            let creatures = shown(source).filter(|it| it.base_kind(source.kinds) == CREATURE);
            lines.extend(creatures.filter_map(|it| senses(it, source)).flatten());
        }
        lines
    }

    pub fn legend(&self, marks: Marks) -> Vec<Row> {
        let mut rows = Vec::new();
        if marks.collision {
            rows.push(Row::sign(opaque(SOLID), "Solid"));
            if let Some(first) = self.left_out.first() {
                let more = match self.left_out.len() {
                    1 => String::new(),
                    count => format!(" and {} more", count - 1),
                };
                rows.push(Row::words(format!("Not shown: {first}{more}")));
            }
        }
        if marks.triggers {
            rows.push(Row::sign(opaque(TRIGGER), "Areas and triggers"));
        }
        if marks.senses && shows_senses() {
            rows.extend([
                Row::sign(opaque(SEES_LIT), "Sees a player in the light"),
                Row::sign(opaque(SEES_DARK), "Sees a player in the dark"),
                Row::sign(opaque(HEARS), "Hears the loudest noise"),
                Row::sign(opaque(CATCHES), "Catches"),
                Row::words("At its start, as if there were no walls; faint while it sleeps"),
            ]);
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use tickora_level::{NOTHING_ADDED, ProjectAssets};
    use tickora_project::{Kinds, Level, ObjectId};

    use super::*;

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
    fn a_creature_reaches_as_far_as_its_settings_say() {
        let creature = object("creature-aaaa", "creature");
        let reaches = with_source(vec![creature.clone()], &[], |source| {
            let lines = senses(&creature, source).unwrap();
            lines.iter().map(farthest).collect::<Vec<f32>>()
        });
        for (reach, wanted) in reaches.iter().zip([1_400.0, 220.0, 1_800.0, 95.0]) {
            assert!((reach - wanted).abs() < 0.1, "{reach} is not {wanted}");
        }
    }

    #[test]
    fn a_creature_looks_where_it_is_turned() {
        let mut creature = object("creature-aaaa", "creature");
        creature.turn[1] = Hundredths::whole(90);
        let sees = with_source(vec![creature.clone()], &[], |source| {
            senses(&creature, source).unwrap().remove(0)
        });
        assert!(sees.ends.iter().all(|end| end[1] >= 199.9));
        assert!(sees.ends.iter().any(|end| end[1] > 1_590.0));
    }
}
