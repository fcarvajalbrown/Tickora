use std::collections::BTreeSet;

use tickora_assets::{AssetPath, AssetSet, placeholder};
use tickora_project::{Kinds, Level, Object, ObjectId, Value, Warning};
use tickora_render::scene3::{MAX_LIGHTS, MAX_SPOTS};
use tickora_render::{MeshInstance, PointLight, Scene3, SpotLight};

use crate::decals::Decal;
use crate::lens::Lens;
use crate::lights;
use crate::objects::{self, Table};
use crate::parts::Added;
use crate::pick::{self, Hit, Mark, Surface};

pub const SHADOWED_SPOTS: usize = 4;

#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub level: &'a Level,
    pub kinds: &'a Kinds,
    pub assets: &'a AssetSet,
    pub hidden: &'a BTreeSet<ObjectId>,
    pub added: &'a Added,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LevelView {
    scene: Scene3,
    lens: Lens,
    owners: Vec<ObjectId>,
    marks: Vec<Mark>,
    warnings: Vec<Warning>,
}

pub(crate) enum Part {
    Mesh(MeshInstance),
    StandIn(MeshInstance, String),
    Point(PointLight),
    Spot(SpotLight),
    Decal(Decal),
    Nothing,
}

fn mesh(object: &Object, table: Table, assets: &AssetSet) -> Result<Part, String> {
    let file = table.text("mesh").ok_or("has no mesh to draw")?;
    let mesh = match assets.mesh_in(&AssetPath::new(file)?) {
        Ok(mesh) if mesh.triangle_count() == 0 => {
            return Err(format!("{file} has no triangles"));
        }
        Ok(mesh) => Ok(mesh.clone()),
        Err(error) => Err(format!("is drawn as a placeholder: {error}")),
    };
    let scale = table.fixed("scale").ok_or("has no scale")?;
    let placed = |mesh| {
        let mut instance = MeshInstance::new(mesh, objects::place(object));
        instance.rotation = objects::turn(object);
        instance.scale = scale;
        instance
    };
    Ok(match mesh {
        Ok(mesh) => Part::Mesh(placed(mesh)),
        Err(reason) => Part::StandIn(placed(placeholder()), reason),
    })
}

pub(crate) fn part(object: &Object, source: Source) -> Result<Part, String> {
    let Some(kind) = source.kinds.get(object.kind()) else {
        return Err(format!(
            "is not drawn: the kind {:?} is not known here",
            object.kind()
        ));
    };
    let table = Table {
        kind,
        settings: object.settings(),
    };
    let unfit = "has settings that do not fit its kind";
    match kind.base() {
        "mesh" => mesh(object, table, source.assets),
        "point_light" => objects::point_light(object, table)
            .map(Part::Point)
            .ok_or_else(|| unfit.to_string()),
        "spot_light" => objects::spot_light(object, table)
            .map(Part::Spot)
            .ok_or_else(|| unfit.to_string()),
        "decal" => objects::decal(object, table)
            .map(Part::Decal)
            .ok_or_else(|| unfit.to_string()),
        "tiles" | "prefab" => Err("is not drawn yet".to_string()),
        _ => Ok(Part::Nothing),
    }
}

fn cap_warning(count: usize, what: &str) -> Option<Warning> {
    (count > 0).then(|| Warning {
        object: None,
        reason: format!("{count} {what}"),
    })
}

impl LevelView {
    pub fn new(source: Source, lens: Lens) -> LevelView {
        let (mut scene, mut warnings) = source.empty_scene(lens.camera);
        let parts = source.parts();
        warnings.extend(parts.warnings);
        let (owners, instances) = parts.meshes.into_iter().unzip();
        scene.instances = instances;
        let marks = parts
            .without_mesh
            .iter()
            .filter_map(|id| source.level.object(id))
            .filter_map(|object| {
                let kind = object.base_kind(source.kinds);
                Mark::new(&lens, object, kind, objects::place(object))
            })
            .collect();
        let has_letters = source.level.objects().any(|it| it.kind() == "tiles");
        let is_lit = |id: &ObjectId| {
            let lit = source
                .level
                .object(id)
                .and_then(|it| it.get(source.kinds, "lit"));
            has_letters || lit != Some(&Value::Flag(false))
        };
        let points = parts.points.into_iter().filter(|(id, _)| is_lit(id));
        let points = points.map(|(_, light)| light).collect();
        let spots = parts.spots.into_iter().filter(|(id, _)| is_lit(id));
        let spots = spots.map(|(_, light)| light).collect();
        let points = lights::points(points, &lens);
        let (spots, without_shadows) = lights::spots(spots, &lens);
        scene.lights = points.lights;
        scene.spots = spots.lights;
        warnings.extend(
            [
                cap_warning(
                    points.left_out,
                    &format!("point lights in view are not drawn; the nearest {MAX_LIGHTS} are"),
                ),
                cap_warning(
                    spots.left_out,
                    &format!("spot lights in view are not drawn; the nearest {MAX_SPOTS} are"),
                ),
                cap_warning(
                    without_shadows,
                    &format!(
                        "spot lights are drawn without their shadows; the nearest {SHADOWED_SPOTS} have them"
                    ),
                ),
            ]
            .into_iter()
            .flatten(),
        );
        LevelView {
            scene,
            lens,
            owners,
            marks,
            warnings,
        }
    }

    pub fn scene(&self) -> &Scene3 {
        &self.scene
    }

    pub fn lens(&self) -> &Lens {
        &self.lens
    }

    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    pub fn nearest_unhidden_marks(&self, most: usize) -> Vec<&Mark> {
        let mut marks: Vec<&Mark> = self.marks.iter().collect();
        marks.sort_by(|one, other| one.depth.total_cmp(&other.depth));
        marks.truncate(most);
        pick::unhidden(&self.lens, &self.scene.instances, marks)
    }

    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }

    pub fn under(&self, pixel: [f64; 2]) -> Vec<Hit> {
        let meshes = self.owners.iter().zip(&self.scene.instances);
        pick::under(&self.lens, pixel, meshes, &self.marks)
    }

    pub fn surface_under(&self, pixel: [f64; 2], except: Option<&ObjectId>) -> Option<Surface> {
        let meshes = self.owners.iter().zip(&self.scene.instances);
        let others = meshes.filter(|(id, _)| Some(*id) != except);
        pick::surface(&self.lens, pixel, others.map(|(_, instance)| instance))
    }

    pub fn object_at(&self, pixel: [f64; 2]) -> Option<ObjectId> {
        self.under(pixel).into_iter().next().map(|hit| hit.id)
    }
}
