use std::collections::BTreeMap;

use tickora_project::{ObjectId, Warning};
use tickora_render::{
    Emitter, Fog, MeshInstance, PerspectiveCamera, PointLight, Scene3, SpotLight, Water,
};
use tickora_shapes::Shapes;

use crate::animations;
use crate::decals;
use crate::objects::{self, Table};
use crate::rigging;
use crate::view::{Part, Source, part_among};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parts {
    pub meshes: Vec<(ObjectId, MeshInstance)>,
    pub points: Vec<(ObjectId, PointLight)>,
    pub spots: Vec<(ObjectId, SpotLight)>,
    pub particles: Vec<(ObjectId, Emitter)>,
    pub waters: Vec<(ObjectId, Water)>,
    pub without_mesh: Vec<ObjectId>,
    pub warnings: Vec<Warning>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Added {
    pub meshes: BTreeMap<ObjectId, Vec<MeshInstance>>,
    pub warnings: Vec<Warning>,
}

pub static NOTHING_ADDED: Added = Added {
    meshes: BTreeMap::new(),
    warnings: Vec::new(),
};

impl Added {
    pub(crate) fn meshes_of(&self, id: &ObjectId) -> &[MeshInstance] {
        self.meshes.get(id).map_or(&[], Vec::as_slice)
    }
}

fn about(object: Option<&ObjectId>, reason: impl Into<String>) -> Warning {
    Warning {
        object: object.map(ObjectId::to_string),
        reason: reason.into(),
    }
}

impl Source<'_> {
    pub fn parts(self) -> Parts {
        let mut parts = Parts::default();
        let mut decals = Vec::new();
        let shapes = Shapes::read(self.level, self.kinds);
        for object in self.level.objects() {
            if self.hidden.contains(object.id()) {
                continue;
            }
            let id = object.id();
            let reasons = animations::about(object, self).into_iter();
            let reasons = reasons.map(|reason| about(Some(id), reason));
            parts.warnings.extend(reasons);
            let added = self.added.meshes_of(id);
            if !added.is_empty() {
                let added = added.iter().map(|instance| (id.clone(), instance.clone()));
                parts.meshes.extend(added);
                let base = object.base_kind(self.kinds);
                if !matches!(base, "point_light" | "spot_light") {
                    continue;
                }
            }
            let part = part_among(object, self, &shapes).unwrap_or_else(|reason| {
                parts.warnings.push(about(Some(id), reason));
                Part::Nothing
            });
            match part {
                Part::Mesh(instance) => {
                    parts.meshes.push((id.clone(), instance));
                    continue;
                }
                Part::StandIn(instance, reason) => {
                    parts.warnings.push(about(Some(id), reason));
                    parts.meshes.push((id.clone(), instance));
                    continue;
                }
                Part::Point(light) => parts.points.push((id.clone(), light)),
                Part::Spot(mut light) => {
                    if light.cast_shadows && light.near_plane >= light.attenuation_radius {
                        light.cast_shadows = false;
                        parts.warnings.push(about(
                            Some(id),
                            "is drawn without shadows: near_plane should be below attenuation_radius",
                        ));
                    }
                    parts.spots.push((id.clone(), light));
                }
                Part::Decal(decal) => decals.push((id.clone(), decal)),
                Part::Particles(emitter) => parts.particles.push((id.clone(), *emitter)),
                Part::Water(water) => parts.waters.push((id.clone(), water)),
                Part::Nothing => {}
            }
            parts.without_mesh.push(id.clone());
        }
        parts.meshes.extend(rigging::tracks(self));
        for (id, reason) in decals::stick(&mut parts.meshes, &decals, self.assets) {
            parts.warnings.push(about(Some(&id), reason));
        }
        parts.warnings.extend(self.added.warnings.iter().cloned());
        parts
    }

    pub fn empty_scene(self, camera: PerspectiveCamera) -> (Scene3, Vec<Warning>) {
        let mut scene = Scene3::new(camera);
        let mut warnings = Vec::new();
        let world = Table {
            kind: self.kinds.world(),
            settings: self.level.world(),
        };
        if objects::set_world(&mut scene, world).is_none() {
            warnings.push(about(None, "the world has settings that do not fit"));
        }
        if scene.fog.end <= scene.fog.start {
            if scene.fog.active() {
                warnings.push(about(
                    None,
                    "the fog is not drawn: fog_end should be beyond fog_start",
                ));
            }
            scene.fog = Fog::default();
        }
        scene.materials = self.assets.materials.clone();
        scene.textures = self
            .assets
            .textures
            .iter()
            .map(|(name, texture)| (name.clone(), texture.image.clone()))
            .collect();
        scene.textures.extend(decals::bumps(self.assets));
        (scene, warnings)
    }
}
