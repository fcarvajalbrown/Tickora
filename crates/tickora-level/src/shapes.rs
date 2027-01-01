use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use tickora_assets::{AssetPath, AssetSet, material_name};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_project::{Kinds, Object, ObjectId, Value};
use tickora_render::math::Vec3;
use tickora_render::mesh::vertex_tangents;
use tickora_render::{Image, Mesh, MeshInstance, NormalMap, Primitive};
use tickora_shapes::{Face, Shape, Shapes, Solid};

use crate::objects;
use crate::ray::dot;
use crate::view::{Part, Source};

const NAME: &str = "shape";
const BARE: [f32; 4] = [0.5, 0.5, 0.5, 1.0];
const MOST_KEPT: usize = 4_096;

#[derive(Clone, PartialEq)]
pub(crate) struct Worn {
    pub material: String,
    pub bumps: Option<Arc<Image>>,
}

#[derive(Clone)]
struct Kept {
    solid: Arc<Solid>,
    from: Vec3,
    worn: BTreeMap<Option<String>, Worn>,
    mesh: Arc<Mesh>,
}

fn number(object: &Object, source: Source, name: &str) -> Option<f64> {
    match object.get(source.kinds, name)? {
        Value::Fixed(number) => Some(number.to_f64()),
        _ => None,
    }
}

pub(crate) fn material(
    object: &Object,
    source: Source,
    setting: &str,
) -> Result<Option<String>, String> {
    let Some(Value::Text(file)) = object.get(source.kinds, setting) else {
        return Ok(None);
    };
    if file.is_empty() {
        return Ok(None);
    }
    let path = AssetPath::new(file).ok();
    let name = path.as_ref().and_then(material_name);
    match name.filter(|name| source.assets.materials.contains_key(*name)) {
        Some(name) => Ok(Some(name.to_string())),
        None => Err(format!(
            "is drawn without its material: {file} is not there"
        )),
    }
}

pub(crate) fn worn(material: Option<String>, assets: &AssetSet) -> Worn {
    let material = material.unwrap_or_else(|| NAME.to_string());
    Worn {
        bumps: assets.normal_maps.get(&material).cloned(),
        material,
    }
}

fn small(at: Location) -> [f32; 3] {
    [at.x, at.y, at.z].map(Fx::to_f32)
}

fn add(part: &mut Primitive, face: &Face, from: Vec3, picture: f64) {
    let start = if face.is_rolled {
        face.start
    } else {
        dot(from, face.along) + face.start
    };
    let starts = [start, dot(from, face.down)].map(|start| (start / picture).rem_euclid(1.0));
    let ways = [face.along, face.down];
    for corner in face.triangles().into_iter().flatten() {
        let place = [corner.x, corner.y, corner.z].map(Fx::to_f64);
        let uv = [0, 1].map(|k| (dot(place, ways[k]) / picture + starts[k]) as f32);
        part.indices.push(part.positions.len() as u32);
        part.positions.push(small(corner));
        part.normals.push(face.normal.map(|part| part as f32));
        part.uvs.push(uv);
    }
}

fn mesh(
    solid: &Solid,
    from: Vec3,
    pictures: &BTreeMap<Option<String>, f64>,
    worn: &BTreeMap<Option<String>, Worn>,
) -> Mesh {
    let mut parts: BTreeMap<&str, (Primitive, &Worn)> = BTreeMap::new();
    for face in &solid.faces {
        let (Some(worn), Some(picture)) = (worn.get(&face.by), pictures.get(&face.by)) else {
            continue;
        };
        let (part, _) = parts.entry(&worn.material).or_insert_with(|| {
            let part = Primitive {
                material: worn.material.clone(),
                base_color: if worn.material == NAME {
                    BARE
                } else {
                    [1.0; 4]
                },
                positions: Vec::new(),
                normals: Vec::new(),
                uvs: Vec::new(),
                colors: Vec::new(),
                indices: Vec::new(),
                normal_map: None,
            };
            (part, worn)
        });
        add(part, face, from, *picture);
    }
    let primitives = parts.into_values().map(|(mut part, worn)| {
        part.normal_map = worn.bumps.as_ref().map(|image| NormalMap {
            image: image.clone(),
            scale: 1.0,
            tangents: vertex_tangents(&part.positions, &part.normals, &part.uvs, &part.indices),
        });
        part
    });
    Mesh {
        name: NAME.to_string(),
        primitives: primitives.collect(),
    }
}

type Pictures = BTreeMap<Option<String>, f64>;

fn kept(
    id: &ObjectId,
    solid: Arc<Solid>,
    from: Vec3,
    pictures: &Pictures,
    worn: BTreeMap<Option<String>, Worn>,
) -> Arc<Mesh> {
    type Known = HashMap<(ObjectId, Vec<u64>), Kept>;
    static KEPT: OnceLock<Mutex<Known>> = OnceLock::new();
    let kept = KEPT.get_or_init(Mutex::default);
    let sizes = pictures.values().map(|size| size.to_bits());
    let key = (id.clone(), sizes.collect());
    let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
    let same = |known: &&Kept| {
        Arc::ptr_eq(&known.solid, &solid) && known.from == from && known.worn == worn
    };
    if let Some(known) = kept.get(&key).filter(same) {
        return known.mesh.clone();
    }
    let made = Arc::new(mesh(&solid, from, pictures, &worn));
    if kept.len() >= MOST_KEPT {
        kept.clear();
    }
    let known = Kept {
        solid,
        from,
        worn,
        mesh: made.clone(),
    };
    kept.insert(key, known);
    made
}

pub(crate) fn part(object: &Object, source: Source, shapes: &Shapes) -> Result<Part, String> {
    let shape = Shape::of(object, source.kinds).ok_or("has settings that do not fit its kind")?;
    let Some(solid) = shapes.solid(object, source.kinds) else {
        return Ok(Part::Nothing);
    };
    if solid.is_cut_away() {
        return Err("is cut away whole by the holes in it, so nothing is left of it".to_string());
    }
    let mut reason = None;
    let own = material(object, source, "material").unwrap_or_else(|said| {
        reason = Some(said);
        None
    });
    let own_size = number(object, source, "picture_size").ok_or("has no picture size")?;
    let mut pictures = Pictures::from([(None, own_size)]);
    let mut materials = BTreeMap::from([(None, worn(own.clone(), source.assets))]);
    for id in solid.faces.iter().filter_map(|face| face.by.as_ref()) {
        let by = Some(id.clone());
        if pictures.contains_key(&by) {
            continue;
        }
        let hole = ObjectId::new(id).ok();
        let hole = hole.and_then(|id| source.level.object(&id));
        let theirs = hole.and_then(|hole| {
            let material = material(hole, source, "material").ok().flatten()?;
            Some((material, number(hole, source, "picture_size")?))
        });
        let (material, size) = match theirs {
            Some((material, size)) => (Some(material), size),
            None => (own.clone(), own_size),
        };
        materials.insert(by.clone(), worn(material, source.assets));
        pictures.insert(by, size);
    }
    let axes = [shape.axes.forward, shape.axes.right, shape.axes.up];
    let place = objects::place(object);
    let from = axes.map(|axis| dot(place, [axis.x, axis.y, axis.z].map(Fx::to_f64)));
    let mesh = kept(object.id(), solid, from, &pictures, materials);
    let mut instance = MeshInstance::new(mesh, place);
    instance.rotation = objects::turn(object);
    Ok(match reason {
        Some(reason) => Part::StandIn(instance, reason),
        None => Part::Mesh(instance),
    })
}

pub(crate) fn mark_place(object: &Object, kinds: &Kinds) -> Vec3 {
    let middle = tickora_shapes::place_of_its_middle(object, kinds);
    middle.unwrap_or_else(|| objects::place(object))
}
