use std::collections::BTreeSet;
use std::path::Path;

use tickora_assets::{AssetPath, AssetSet};
use tickora_project::{Hundredths, Kinds, LIGHT_BOX, Level, Object, ObjectId, Value, light_of};
use tickora_render::ambient::MAX_PROBES;
use tickora_render::bake::{self, Bake, Fault, LightSet, Progress};
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::math::Vec3;
use tickora_render::probes::MAX_PROBE_SETS;
use tickora_render::surface::{LAYERS, layer_name};
use tickora_render::{
    Indirect, MeshInstance, PerspectiveCamera, ProbeBox, ProbeField, Rotator, Scene3,
};
use tickora_shapes::Shapes;

use crate::objects::{self, Table};
use crate::parts::NOTHING_ADDED;
use crate::ray::along;
use crate::view::{Part, Source, part_among};

const RAYS: u32 = 1_024;
const PASSES: u32 = 3;
const FAINT: f32 = 0.000_02;
const PART_OF_THE_BEVEL_OUTSIDE: f64 = 2.0 / 3.0;
const OF_THE_LEVEL: &str = "the level itself";
static NOTHING_HIDDEN: BTreeSet<ObjectId> = BTreeSet::new();

pub struct Baking {
    scene: Scene3,
    boxes: Vec<ProbeBox>,
    names: Vec<String>,
    sets: Vec<LightSet>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BakedLight {
    field: ProbeField,
}

pub struct Bounced {
    pub indirect: Indirect,
    pub left_out: usize,
}

fn called(object: &Object) -> String {
    if object.name.is_empty() {
        object.id().to_string()
    } else {
        format!("{} {:?}", object.kind(), object.name)
    }
}

fn vector(object: &Object, kinds: &Kinds, name: &str) -> Option<Vec3> {
    match object.get(kinds, name)? {
        Value::Vector(sides) => Some(sides.map(Hundredths::to_f64)),
        _ => None,
    }
}

fn light_box(object: &Object, kinds: &Kinds) -> Result<ProbeBox, String> {
    if object.turn != [Hundredths::ZERO; 3] {
        return Err(format!(
            "{}: a light box lies along the level and cannot be turned. Set its turn to 0.",
            called(object)
        ));
    }
    let bevel = match object.get(kinds, "bevel") {
        Some(Value::Fixed(bevel)) => Some(bevel.to_f64()),
        _ => None,
    };
    let size = vector(object, kinds, "size");
    let offset = vector(object, kinds, "offset");
    let (Some(size), Some(bevel), Some(offset)) = (size, bevel, offset) else {
        return Err(format!(
            "{} has settings that do not fit its kind.",
            called(object)
        ));
    };
    let half = size.map(|side| (side / 2.0 + bevel * PART_OF_THE_BEVEL_OUTSIDE) as f32);
    Ok(ProbeBox {
        centre: objects::place(object).map(|part| part as f32),
        half,
        bevel: bevel as f32,
        probe_offset: offset.map(|part| part as f32),
    })
}

fn shut_door(object: &Object, source: Source) -> Vec<MeshInstance> {
    let Some(kind) = source.kinds.get(object.kind()) else {
        return Vec::new();
    };
    let table = Table {
        kind,
        settings: object.settings(),
    };
    let model = |name: &str| {
        let file = table.text(name).filter(|file| !file.is_empty())?;
        source.assets.mesh_in(&AssetPath::new(file).ok()?).ok()
    };
    let turn = objects::turn(object);
    let place = objects::place(object);
    let mut parts = Vec::new();
    if let Some(frame) = model("frame") {
        let mut frame = MeshInstance::new(frame.clone(), place);
        frame.rotation = turn;
        parts.push(frame);
    }
    let sides: &[f64] = match table.text("leaves") {
        Some("right") => &[1.0],
        Some("both") => &[-1.0, 1.0],
        _ => &[-1.0],
    };
    let (Some(leaf), Some(width)) = (model("model"), table.fixed("width")) else {
        return parts;
    };
    let upright = Rotator::new(0.0, turn.yaw, 0.0);
    let [_, across, _] = bake::portable_axes(upright);
    parts.extend(sides.iter().map(|side| {
        let hinge = along(place, across, -side * width / 2.0);
        let mut leaf = MeshInstance::new(leaf.clone(), hinge);
        let half_a_turn = if *side > 0.0 { 180.0 } else { 0.0 };
        leaf.rotation = Rotator::new(0.0, turn.yaw + half_a_turn, 0.0);
        leaf
    }));
    parts
}

fn keep_only_what_is_worn(scene: &mut Scene3) {
    let parts = scene.instances.iter();
    let parts = parts.flat_map(|instance| &instance.mesh.primitives);
    let materials: BTreeSet<&str> = parts.map(|part| part.material.as_str()).collect();
    let layers = materials
        .iter()
        .flat_map(|name| (0..LAYERS).map(|layer| layer_name(name, layer)));
    let mut worn: BTreeSet<String> = layers.collect();
    worn.extend(materials.iter().map(ToString::to_string));
    scene.textures.retain(|name, _| worn.contains(name));
}

pub fn has_light_boxes(level: &Level, kinds: &Kinds) -> bool {
    level
        .objects()
        .any(|object| object.base_kind(kinds) == LIGHT_BOX)
}

impl Baking {
    pub fn of(level: &Level, kinds: &Kinds, assets: &AssetSet) -> Result<Baking, String> {
        let mut boxes = Vec::new();
        let mut names = Vec::new();
        for object in level.objects() {
            if object.base_kind(kinds) == LIGHT_BOX {
                boxes.push(light_box(object, kinds)?);
                names.push(called(object));
            }
        }
        if boxes.is_empty() {
            return Err("There is no light box. Add one and lay it around a room.".to_string());
        }
        if level.objects().any(|it| it.base_kind(kinds) == "tiles") {
            return Err(
                "A level drawn with letters cannot be baked: its walls are made by the game."
                    .to_string(),
            );
        }
        let source = Source {
            level,
            kinds,
            assets,
            hidden: &NOTHING_HIDDEN,
            added: &NOTHING_ADDED,
        };
        let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), DEFAULT_FOV)?;
        let (mut scene, _) = source.empty_scene(camera);
        let mut sets = vec![LightSet {
            name: OF_THE_LEVEL.to_string(),
            lights: Vec::new(),
            spots: Vec::new(),
            open: true,
        }];
        let shapes = Shapes::read(level, kinds);
        for object in level.objects() {
            if object.base_kind(kinds) == "door" {
                scene.instances.extend(shut_door(object, source));
                continue;
            }
            let mut set = LightSet {
                name: object.id().to_string(),
                lights: Vec::new(),
                spots: Vec::new(),
                open: false,
            };
            match part_among(object, source, &shapes) {
                Ok(Part::Mesh(instance) | Part::StandIn(instance, _)) => {
                    scene.instances.push(instance);
                    continue;
                }
                Ok(Part::Point(light)) => {
                    set.lights.push(scene.lights.len());
                    scene.lights.push(light);
                }
                Ok(Part::Spot(light)) => {
                    set.spots.push(scene.spots.len());
                    scene.spots.push(light);
                }
                Ok(Part::Decal(_) | Part::Nothing) | Err(_) => continue,
            }
            sets.push(set);
        }
        if sets.len() > MAX_PROBE_SETS {
            return Err(format!(
                "{} lamps are too many for one level: up to {} can be baked.",
                sets.len() - 1,
                MAX_PROBE_SETS - 1
            ));
        }
        keep_only_what_is_worn(&mut scene);
        Ok(Baking {
            scene,
            boxes,
            names,
            sets,
        })
    }

    pub fn boxes(&self) -> usize {
        self.boxes.len()
    }

    pub fn lamps(&self) -> usize {
        self.sets.len() - 1
    }

    fn settings(threads: usize) -> Bake {
        Bake {
            rays: RAYS,
            passes: PASSES,
            threads,
        }
    }

    pub fn hash(&self) -> Result<u64, String> {
        bake::sets_hash(&self.scene, &self.boxes, &self.sets, Baking::settings(1))
    }

    pub fn is_of(&self, light: &[u8]) -> Result<bool, String> {
        Ok(BakedLight::read(light)?.field.input_hash() == self.hash()?)
    }

    pub fn bake(&self, threads: usize, progress: &Progress) -> Result<Vec<u8>, String> {
        let settings = Baking::settings(threads);
        let field = bake::bake_watched(&self.scene, &self.boxes, &self.sets, settings, progress);
        let field = field.map_err(|fault| match fault {
            Fault::Buried { probe, .. } => format!(
                "{}: more than a quarter of what it sees is the inside of walls. Move it or set its offset.",
                self.names[probe]
            ),
            other => other.to_string(),
        })?;
        Ok(field.without_faint(FAINT).write())
    }
}

impl BakedLight {
    pub fn beside(folder: &Path, level: &AssetPath) -> Result<Option<BakedLight>, String> {
        let light = light_of(level).map(|light| (folder.join(light.as_str()), light));
        let Some((path, light)) = light.filter(|(path, _)| path.is_file()) else {
            return Ok(None);
        };
        let bytes = std::fs::read(path).map_err(|error| error.to_string());
        let read = bytes.and_then(|bytes| BakedLight::read(&bytes));
        read.map(Some).map_err(|error| {
            format!("{light} is not used, so the level has no bounced light: {error}")
        })
    }

    pub fn read(bytes: &[u8]) -> Result<BakedLight, String> {
        ProbeField::read(bytes).map(|field| BakedLight { field })
    }

    pub fn bounced(&self, eye: Vec3, brightness: impl Fn(&str) -> f32) -> Bounced {
        let levels: Vec<(usize, f32)> = self
            .field
            .set_names()
            .map(|name| match name {
                OF_THE_LEVEL => 1.0,
                lamp => brightness(lamp),
            })
            .enumerate()
            .filter(|(_, level)| *level > 0.0)
            .collect();
        Bounced {
            indirect: Indirect {
                probes: self.field.near(eye, &levels, MAX_PROBES),
                ..Indirect::default()
            },
            left_out: self.field.len().saturating_sub(MAX_PROBES),
        }
    }
}
