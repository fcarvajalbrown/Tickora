use std::sync::Arc;

use tickora_level::{LevelView, Source, Surface, along, corners, dot};
use tickora_project::{Edit, Hundredths, Object, ObjectId, Value};

use crate::content::{ContentFile, Sort};
use crate::deeds::{self, Deed};
use crate::open::OpenProject;
use crate::sight::Sight;
use crate::tools::Snap;

const KIND: &str = "mesh";
const UP: [f64; 3] = [0.0, 0.0, 1.0];
const FARTHEST_GROUND_CM: f64 = 5000.0;
const IN_THE_AIR_CM: f64 = 300.0;
const FLAT: f64 = 1e-6;
const LEVEL_WITH_ITS_ORIGIN_CM: f64 = 0.5;

pub(crate) struct Carried {
    pub file: ContentFile,
}

pub(crate) struct Placing {
    pub carried: Arc<Carried>,
    pub id: ObjectId,
    pub placed: Result<Object, String>,
}

impl Placing {
    pub fn new(carried: Arc<Carried>, project: &OpenProject) -> Option<Placing> {
        let id = deeds::fresh_id(KIND, project.level()?);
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
                    "{} is not in assets/manifest.json, so it cannot be placed",
                    file.path
                )
            })?;
        let mut object = Object::new(self.id.clone(), KIND, [Hundredths::ZERO; 3]);
        object.name = file.name.clone();
        let mesh = Value::Text(inside.as_str().to_string());
        object
            .set(source.kinds, "mesh", mesh)
            .map_err(|error| error.to_string())?;
        let place = match view.surface_under(pixel, Some(&self.id)) {
            Some(surface) => resting(&object, source, surface, snap),
            None => on_open_ground(&object, source, open_air(sight, pixel), snap),
        };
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

fn open_air(sight: &Sight, pixel: [f64; 2]) -> Surface {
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
