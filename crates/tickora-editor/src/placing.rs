use std::sync::Arc;

use tickora_core::path::AssetPath;
use tickora_level::{LevelView, Source, Surface, along, corners, dot};
use tickora_project::{
    ANIMATED_MESH, Edit, Hundredths, Kind, Object, ObjectId, Setting, Type, Value,
};

use crate::content::{ContentFile, Sort};
use crate::deeds::{self, Deed};
use crate::fields::title;
use crate::open::OpenProject;
use crate::sight::Sight;
use crate::tools::Snap;

const KIND: &str = "mesh";
const UP: [f64; 3] = [0.0, 0.0, 1.0];
const FARTHEST_GROUND_CM: f64 = 5000.0;
const IN_THE_AIR_CM: f64 = 300.0;
const FLAT: f64 = 1e-6;
const LIGHT_AWAY_CM: f64 = 100.0;
const FIRST_TILES: &str = "#";
const LEVEL_WITH_ITS_ORIGIN_CM: f64 = 0.5;

pub(crate) struct Carried {
    pub file: ContentFile,
}

pub(crate) struct Placing {
    pub carried: Arc<Carried>,
    pub id: ObjectId,
    pub placed: Result<Object, String>,
}

fn kind_for(file: &ContentFile, source: Source) -> &'static str {
    let moves = |inside: AssetPath| source.assets.moving_in(&inside).is_some();
    if file.in_assets().is_some_and(moves) {
        ANIMATED_MESH
    } else {
        KIND
    }
}

fn of_the_model(id: &ObjectId, kind: &str, mesh: &Value, source: Source) -> Result<Object, String> {
    let mut object = Object::new(id.clone(), kind, [Hundredths::ZERO; 3]);
    object
        .set(source.kinds, "mesh", mesh.clone())
        .map_err(|error| error.to_string())?;
    Ok(object)
}

impl Placing {
    pub fn new(carried: Arc<Carried>, project: &OpenProject) -> Option<Placing> {
        let source = project.source()?;
        let id = deeds::fresh_id(kind_for(&carried.file, source), project.level()?);
        Some(Placing {
            carried,
            id,
            placed: Err(String::new()),
        })
    }

    pub fn follow(
        &mut self,
        project: &OpenProject,
        view: &LevelView,
        sight: &Sight,
        pixel: [f64; 2],
        snap: Snap,
    ) {
        self.placed = self.at(project, view, sight, pixel, snap);
    }

    fn at(
        &self,
        project: &OpenProject,
        view: &LevelView,
        sight: &Sight,
        pixel: [f64; 2],
        snap: Snap,
    ) -> Result<Object, String> {
        let file = &self.carried.file;
        if file.sort != Sort::Mesh {
            let sort = file.sort.name().to_lowercase();
            return Err(format!("A {sort} cannot be placed in a level, only a mesh"));
        }
        let source = project.source().ok_or("No level is open")?;
        let inside = file
            .in_assets()
            .filter(|inside| source.assets.mesh_in(inside).is_ok())
            .ok_or_else(|| {
                format!(
                    "{} is not in assets/meshes, so it cannot be placed",
                    file.path
                )
            })?;
        let mesh = Value::Text(inside.as_str().to_string());
        let standing = of_the_model(&self.id, KIND, &mesh, source)?;
        let place = match view.surface_under(pixel, Some(&self.id)) {
            Some(surface) => resting(&standing, source, surface, snap),
            None => on_open_ground(&standing, source, open_air(sight, pixel), snap),
        };
        let mut object = of_the_model(&self.id, kind_for(file, source), &mesh, source)?;
        object.name = file.name.clone();
        for (part, wanted) in object.at.iter_mut().zip(place) {
            *part = Hundredths::nearest(wanted).ok_or("That is too far away")?;
        }
        Ok(object)
    }

    pub fn edits(&self) -> Vec<Edit> {
        let object = self.placed.iter();
        object.cloned().map(Edit::Create).collect()
    }

    pub fn says(&self) -> String {
        match &self.placed {
            Ok(object) => {
                let [x, y, z] = object.at;
                format!("Place {} at {x}, {y}, {z} cm", self.carried.file.name)
            }
            Err(reason) => reason.clone(),
        }
    }

    pub fn deed(&self) -> Option<Deed> {
        self.placed.is_ok().then(|| Deed {
            name: format!("Add {}", self.carried.file.name),
            edits: self.edits(),
        })
    }
}

pub(crate) fn open_air(sight: &Sight, pixel: [f64; 2]) -> Surface {
    let ray = sight.lens.ray(pixel);
    let ground = ray.meets_plane([0.0; 3], UP).filter(|point| {
        let there = [0, 1, 2].map(|axis| point[axis] - ray.from[axis]);
        dot(there, there) <= FARTHEST_GROUND_CM * FARTHEST_GROUND_CM
    });
    let length = dot(ray.step, ray.step).sqrt();
    Surface {
        depth: IN_THE_AIR_CM,
        point: ground.unwrap_or_else(|| ray.at(IN_THE_AIR_CM / length)),
        normal: UP,
    }
}

pub(crate) fn onto(
    objects: &[Object],
    project: &OpenProject,
    surface: Surface,
    snap: Snap,
) -> Result<[f64; 3], String> {
    let source = project.source().ok_or("No level is open")?;
    let place = |object: &Object| object.at.map(Hundredths::to_f64);
    let main = objects
        .last()
        .map(place)
        .ok_or("There is nothing to place")?;
    let reach = objects
        .iter()
        .flat_map(|object| match corners(object, source) {
            Some(corners) if object.base_kind(source.kinds) != "decal" => corners.to_vec(),
            _ => vec![place(object)],
        })
        .map(|corner| {
            dot(
                [0, 1, 2].map(|axis| corner[axis] - main[axis]),
                surface.normal,
            )
        })
        .reduce(f64::min)
        .unwrap_or(0.0);
    let to = along(on_the_grid(surface, snap), surface.normal, -reach);
    Ok([0, 1, 2].map(|axis| to[axis] - main[axis]))
}

pub(crate) fn needed_file(kind: &Kind) -> Option<(&str, &[String])> {
    let mut needed = kind.settings().filter(|it| it.default.is_none());
    needed.find_map(|it| match &it.takes {
        Type::Asset { endings, .. } => Some((it.name.as_str(), endings.as_slice())),
        _ => None,
    })
}

fn is_needed_text(setting: &&Setting) -> bool {
    setting.default.is_none() && matches!(setting.takes, Type::Lines { .. })
}

pub(crate) fn add(
    kind: &str,
    file: Option<&AssetPath>,
    project: &OpenProject,
    surface: Surface,
    snap: Snap,
) -> Result<(Deed, ObjectId), String> {
    let level = project.level().ok_or("No level is open")?;
    let kinds = project.project().kinds();
    let base = kinds.base_of(kind);
    let id = deeds::fresh_id(kind, level);
    let mut object = Object::new(id.clone(), kind, [Hundredths::ZERO; 3]);
    let mut set = |name: &str, value: Value| {
        object
            .set(kinds, name, value)
            .map_err(|error| error.to_string())
    };
    let settings = kinds.get(kind).into_iter().flat_map(|kind| kind.settings());
    for text in settings.filter(is_needed_text) {
        let lines = match base {
            "tiles" => vec![FIRST_TILES.to_string()],
            _ => Vec::new(),
        };
        set(&text.name, Value::Lines(lines))?;
    }
    if let Some(file) = file {
        let needed = kinds.get(kind).and_then(needed_file);
        let (setting, _) = needed.ok_or_else(|| format!("{} takes no file", title(kind)))?;
        set(setting, Value::Text(file.as_str().to_string()))?;
        if matches!(base, "mesh" | "prefab" | ANIMATED_MESH) {
            let name = file.file_name();
            object.name = name.split('.').next().unwrap_or(name).to_string();
        }
    }
    if base == "spot_light" {
        object.turn[0] = Hundredths::whole(-90);
    }
    if base == "decal" {
        object.turn = facing(surface.normal).ok_or("That surface has no side")?;
    }
    let mut objects = [object];
    let mut to = onto(&objects, project, surface, snap)?;
    if base.ends_with("_light") {
        to = along(to, surface.normal, LIGHT_AWAY_CM);
    }
    for (part, wanted) in objects[0].at.iter_mut().zip(to) {
        *part = Hundredths::nearest(wanted).ok_or("That is too far away")?;
    }
    let what = match objects[0].name.as_str() {
        "" => title(kind),
        name => name.to_string(),
    };
    let edits = objects.into_iter().map(Edit::Create).collect();
    let name = format!("Add {what}");
    Ok((Deed { name, edits }, id))
}

fn facing([x, y, z]: [f64; 3]) -> Option<[Hundredths; 3]> {
    let pitch = z.clamp(-1.0, 1.0).acos().to_degrees();
    let level = x.hypot(y) < FLAT;
    let yaw = if level {
        0.0
    } else {
        (-y).atan2(-x).to_degrees()
    };
    Some([
        Hundredths::nearest(pitch)?,
        Hundredths::nearest(yaw)?,
        Hundredths::ZERO,
    ])
}

fn on_the_grid(surface: Surface, snap: Snap) -> [f64; 3] {
    let normal = surface.normal;
    let steepest = (0..3).fold(2, |most: usize, axis| {
        if normal[axis].abs() > normal[most].abs() + FLAT {
            axis
        } else {
            most
        }
    });
    let mut at = surface.point;
    for axis in (0..3).filter(|axis| *axis != steepest) {
        let round = snap.round(at[axis]);
        at[steepest] -= (round - at[axis]) * normal[axis] / normal[steepest];
        at[axis] = round;
    }
    at
}

fn resting(object: &Object, source: Source, surface: Surface, snap: Snap) -> [f64; 3] {
    let reach = corners(object, source)
        .into_iter()
        .flatten()
        .map(|corner| dot(corner, surface.normal))
        .reduce(f64::min)
        .unwrap_or(0.0);
    along(on_the_grid(surface, snap), surface.normal, -reach)
}

fn on_open_ground(object: &Object, source: Source, ground: Surface, snap: Snap) -> [f64; 3] {
    let top = corners(object, source)
        .into_iter()
        .flatten()
        .map(|corner| corner[2])
        .reduce(f64::max);
    if top.is_some_and(|top| top.abs() < LEVEL_WITH_ITS_ORIGIN_CM) {
        on_the_grid(ground, snap)
    } else {
        resting(object, source, ground, snap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEPS: Snap = Snap {
        on: true,
        step: 10.0,
    };

    fn on(normal: [f64; 3]) -> [f64; 3] {
        let surface = Surface {
            depth: 1.0,
            point: [13.0, 27.0, 41.5],
            normal,
        };
        on_the_grid(surface, STEPS)
    }

    #[test]
    fn a_stain_lies_flat_on_what_it_is_dropped_on() {
        let turn = |normal| facing(normal).unwrap().map(Hundredths::to_f64);
        assert_eq!(turn(UP), [0.0, 0.0, 0.0]);
        assert_eq!(turn([-1.0, 0.0, 0.0])[..2], [90.0, 0.0]);
        assert_eq!(turn([0.0, 1.0, 0.0]), [90.0, -90.0, 0.0]);
        assert_eq!(turn([0.0, 0.0, -1.0]), [180.0, 0.0, 0.0]);
    }

    #[test]
    fn a_place_goes_in_steps_along_the_surface_and_stays_on_it() {
        assert_eq!(on(UP), [10.0, 30.0, 41.5]);
        assert_eq!(on([-1.0, 0.0, 0.0]), [13.0, 30.0, 40.0]);
        assert_eq!(on([0.0, 1.0, 0.0]), [10.0, 27.0, 40.0]);
        let slope = [0.6, 0.0, 0.8];
        let [x, y, z] = on(slope);
        assert_eq!((x, y), (10.0, 30.0));
        assert!((dot([x - 13.0, y - 27.0, z - 41.5], slope)).abs() < 1e-9);
    }
}
