use std::collections::BTreeSet;

use tickora_assets::{AssetPath, AssetSet};
use tickora_project::{Kinds, Level, Object, ObjectId, Warning};
use tickora_render::scene3::{MAX_LIGHTS, MAX_SHADOW_SPOTS, MAX_SPOTS};
use tickora_render::{Fog, MeshInstance, PointLight, Scene3, SpotLight};

use crate::lens::Lens;
use crate::lights;
use crate::objects::{self, Table};
use crate::pick::{self, Hit, Mark, Surface};

#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub level: &'a Level,
    pub kinds: &'a Kinds,
    pub assets: &'a AssetSet,
    pub hidden: &'a BTreeSet<ObjectId>,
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
    Point(PointLight),
    Spot(SpotLight),
    Nothing,
}

fn mesh(object: &Object, table: Table, assets: &AssetSet) -> Result<Part, String> {
    let file = table.text("mesh").ok_or("has no mesh to draw")?;
    let mesh = assets
        .mesh_in(&AssetPath::new(file)?)
        .map_err(|error| error.to_string())?;
    if mesh.triangle_count() == 0 {
        return Err(format!("{file} has no triangles"));
    }
    let mut instance = MeshInstance::new(mesh.clone(), objects::place(object));
    instance.rotation = objects::turn(object);
    instance.scale = table.fixed("scale").ok_or("has no scale")?;
    Ok(Part::Mesh(instance))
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
    match object.kind() {
        "mesh" => mesh(object, table, source.assets),
        "point_light" => objects::point_light(object, table)
            .map(Part::Point)
            .ok_or_else(|| unfit.to_string()),
        "spot_light" => objects::spot_light(object, table)
            .map(Part::Spot)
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
        let mut scene = Scene3::new(lens.camera);
        let mut warnings = Vec::new();
        let world = Table {
            kind: source.kinds.world(),
            settings: source.level.world(),
        };
        let mut warn = |object: Option<&ObjectId>, reason: String| {
            warnings.push(Warning {
                object: object.map(ObjectId::to_string),
                reason,
            });
        };
        if objects::set_world(&mut scene, world).is_none() {
            warn(None, "the world has settings that do not fit".to_string());
        }
        if scene.fog.end <= scene.fog.start {
            if scene.fog.active() {
                warn(
                    None,
                    "the fog is not drawn: fog_end should be beyond fog_start".to_string(),
                );
            }
            scene.fog = Fog::default();
        }
        scene.materials = source.assets.materials.clone();
        scene.textures = source
            .assets
            .textures
            .iter()
            .map(|(name, texture)| (name.clone(), texture.image.clone()))
            .collect();
        let mut owners = Vec::new();
        let mut marks = Vec::new();
        let (mut points, mut spots) = (Vec::new(), Vec::new());
        for object in source.level.objects() {
            if source.hidden.contains(object.id()) {
                continue;
            }
            let part = part(object, source).unwrap_or_else(|reason| {
                warn(Some(object.id()), reason);
                Part::Nothing
            });
            match part {
                Part::Mesh(instance) => {
                    scene.instances.push(instance);
                    owners.push(object.id().clone());
                    continue;
                }
                Part::Point(light) => points.push(light),
                Part::Spot(mut light) => {
                    if light.cast_shadows && light.near_plane >= light.attenuation_radius {
                        light.cast_shadows = false;
                        warn(
                            Some(object.id()),
                            "is drawn without shadows: near_plane should be below attenuation_radius"
                                .to_string(),
                        );
                    }
                    spots.push(light);
                }
                Part::Nothing => {}
            }
            let place = objects::place(object);
            marks.extend(Mark::new(&lens, object.id(), object.kind(), place));
        }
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
                        "spot lights are drawn without their shadows; the nearest {MAX_SHADOW_SPOTS} have them"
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
