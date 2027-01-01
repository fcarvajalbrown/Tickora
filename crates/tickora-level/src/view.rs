use std::collections::BTreeSet;
use std::sync::Arc;

use tickora_assets::{AssetPath, AssetSet, material_name, placeholder};
use tickora_project::{
    Kinds, Level, Object, ObjectId, PARTICLES, Value, WATER, Warning, no_longer_played,
};
use tickora_render::ambient::MAX_PROBES;
use tickora_render::scene3::{MAX_LIGHTS, MAX_SPOTS};
use tickora_render::{Emitter, Mesh, MeshInstance, PointLight, Scene3, SpotLight, Water};
use tickora_shapes::{Shapes, is_shape};

use crate::baking::BakedLight;
use crate::decals::Decal;
use crate::lens::Lens;
use crate::lights;
use crate::objects::{self, Table};
use crate::particles;
use crate::parts::Added;
use crate::pick::{self, Hit, Mark, Surface};
use crate::shapes;
use crate::water;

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
    Particles(Box<Emitter>),
    Water(Water),
    Nothing,
}

type InPlace = (Arc<Mesh>, String);

fn dressed(mesh: &Arc<Mesh>, table: Table, assets: &AssetSet) -> Result<Arc<Mesh>, InPlace> {
    let Some(file) = table.text("material").filter(|file| !file.is_empty()) else {
        return Ok(mesh.clone());
    };
    let name = AssetPath::new(file).ok();
    let name = name.as_ref().and_then(material_name);
    match name.filter(|name| assets.materials.contains_key(*name)) {
        Some(name) => Ok(assets.dressed(mesh, name)),
        None => {
            let reason = format!("shows the material of its model: {file} is not there");
            Err((mesh.clone(), reason))
        }
    }
}

fn mesh(object: &Object, table: Table, assets: &AssetSet) -> Result<Part, String> {
    let file = table.text("mesh").ok_or("has no mesh to draw")?;
    let mesh = match assets.mesh_in(&AssetPath::new(file)?) {
        Ok(mesh) if mesh.triangle_count() == 0 => {
            return Err(format!("{file} has no triangles"));
        }
        Ok(mesh) => dressed(mesh, table, assets),
        Err(error) => Err((placeholder(), format!("is drawn as a placeholder: {error}"))),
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
        Err((mesh, reason)) => Part::StandIn(placed(mesh), reason),
    })
}

pub(crate) fn part(object: &Object, source: Source) -> Result<Part, String> {
    part_among(object, source, &Shapes::read(source.level, source.kinds))
}

pub(crate) fn part_among(object: &Object, source: Source, shapes: &Shapes) -> Result<Part, String> {
    let Some(kind) = source.kinds.get(object.kind()) else {
        let unknown = || {
            let name = object.kind();
            format!("is not drawn: the kind {name:?} is not known here")
        };
        let reason = no_longer_played(object.kind()).map_or_else(unknown, str::to_string);
        return Err(reason);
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
        PARTICLES => particles::emitter(object, table)
            .map(|emitter| Part::Particles(Box::new(emitter)))
            .ok_or_else(|| unfit.to_string()),
        WATER => water::water(object, table)
            .map(Part::Water)
            .ok_or_else(|| unfit.to_string()),
        base if is_shape(base) => shapes::part(object, source, shapes),
        "prefab" => Err("is not drawn yet".to_string()),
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
                Mark::new(
                    &lens,
                    object,
                    kind,
                    shapes::mark_place(object, source.kinds),
                )
            })
            .collect();
        let is_lit = |id: &ObjectId| {
            let lit = source
                .level
                .object(id)
                .and_then(|it| it.get(source.kinds, "lit"));
            lit != Some(&Value::Flag(false))
        };
        let points = parts.points.into_iter().filter(|(id, _)| is_lit(id));
        let points = points.map(|(_, light)| light).collect();
        let spots = parts.spots.into_iter().filter(|(id, _)| is_lit(id));
        let spots = spots.map(|(_, light)| light).collect();
        let is_on = |id: &ObjectId| {
            let object = source.level.object(id);
            let on = object.and_then(|it| it.get(source.kinds, "enabled"));
            on != Some(&Value::Flag(false))
        };
        let particles = parts.particles.into_iter().filter(|(id, _)| is_on(id));
        scene.emitters = particles.map(|(_, emitter)| emitter).collect();
        let waters = parts.waters.into_iter().filter(|(id, _)| is_on(id));
        scene.waters = waters
            .filter_map(|(id, water)| {
                water::filled(&water, water::share_at_the_start(source, &id)?)
            })
            .collect();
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

    pub fn with_light(mut self, light: &BakedLight, source: Source) -> LevelView {
        let brightness = |id: &str| {
            let id = ObjectId::new(id).ok();
            let lamp = id.and_then(|id| source.level.object(&id));
            let is_lit = lamp.is_some_and(|lamp| {
                !source.hidden.contains(lamp.id())
                    && lamp.get(source.kinds, "lit") != Some(&Value::Flag(false))
            });
            f32::from(u8::from(is_lit))
        };
        let bounced = light.bounced(self.lens.camera.location, brightness);
        self.scene.indirect = bounced.indirect;
        self.warnings.extend(cap_warning(
            bounced.left_out,
            &format!("light boxes are too far away to be drawn; the nearest {MAX_PROBES} are"),
        ));
        self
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

    pub fn material_under(&self, pixel: [f64; 2], id: &ObjectId) -> Option<String> {
        let meshes = self.owners.iter().zip(&self.scene.instances);
        let own = meshes.filter(|(owner, _)| *owner == id);
        pick::material(&self.lens, pixel, own.map(|(_, instance)| instance))
    }

    pub fn object_at(&self, pixel: [f64; 2]) -> Option<ObjectId> {
        self.under(pixel).into_iter().next().map(|hit| hit.id)
    }
}
