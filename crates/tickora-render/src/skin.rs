use std::collections::BTreeMap;
use std::sync::Arc;

use gltf::animation::util::ReadOutputs;
use gltf::animation::{Interpolation, Property};
use gltf::buffer::Source;
use gltf::mesh::Mode;

use crate::MAX_SIZE;
use crate::image::Image;
use crate::import::{IDENTITY, Matrix, Reading, multiply};
use crate::mesh::{
    CENTIMETRES_PER_METRE, Mesh, NormalMap, Primitive, gltf_direction_to_unreal, gltf_to_unreal,
    vertex_tangents,
};

type Turn = [f32; 4];

const READ_ANOTHER_WAY: &str = "read another way";
const STRAIGHT: Turn = [0.0, 0.0, 0.0, 1.0];
const LAID_BACK: Turn = [
    -std::f32::consts::FRAC_1_SQRT_2,
    0.0,
    0.0,
    std::f32::consts::FRAC_1_SQRT_2,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub clip: usize,
    pub seconds: f32,
    pub weight: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SkinnedMesh {
    pub mesh: Mesh,
    pub(crate) influences: Vec<Vec<Influence>>,
    pub(crate) bones: Vec<Bone>,
    pub(crate) joints: Vec<Joint>,
    pub(crate) clips: Vec<Clip>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Influence {
    joints: [u16; 4],
    weights: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Placed {
    moved: [f32; 3],
    turned: Turn,
    scaled: [f32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bone {
    name: String,
    parent: Option<usize>,
    rest: Placed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Joint {
    pub(crate) bone: usize,
    pub(crate) unbind: Matrix,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Clip {
    name: String,
    seconds: f32,
    tracks: Vec<Track>,
}

#[derive(Clone, Debug, PartialEq)]
struct Track {
    bone: usize,
    times: Vec<f32>,
    keys: Keys,
    jumps: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Keys {
    Moved(Vec<[f32; 3]>),
    Turned(Vec<Turn>),
    Scaled(Vec<[f32; 3]>),
}

impl SkinnedMesh {
    pub fn from_glb(name: &str, bytes: &[u8]) -> Result<SkinnedMesh, String> {
        let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| format!("not a readable GLB: {e}"))?;
        single_buffer(&gltf)?;
        let blob = gltf.blob.as_deref();
        let buffers: Vec<&[u8]> = blob.into_iter().collect();
        let mut skinned = gltf
            .nodes()
            .filter_map(|node| Some((node.mesh()?, node.skin()?)));
        let (mesh, skin) = skinned.next().ok_or("the file has no skinned mesh")?;
        if skinned.next().is_some() {
            return Err("more than one skinned mesh is not supported".to_string());
        }
        let (bones, places) = read_bones(&gltf, Reading::default())?;
        if places.len() < gltf.nodes().count() {
            return Err("a node is not in the scene".to_string());
        }
        let unbinds: Vec<Matrix> = skin
            .reader(|_| blob)
            .read_inverse_bind_matrices()
            .ok_or("the skin has no inverse bind matrices")?
            .collect();
        let joints: Vec<Joint> = skin
            .joints()
            .zip(unbinds)
            .map(|(node, unbind)| Joint {
                bone: places[&node.index()],
                unbind,
            })
            .collect();
        if joints.len() != skin.joints().count() {
            return Err("the skin has fewer bind matrices than joints".to_string());
        }
        let mut parts = Vec::new();
        for primitive in mesh.primitives() {
            let part = read_primitive(&primitive, blob)?;
            let influences = read_influences(&primitive, &buffers, joints.len())
                .map_err(|e| format!("primitive {:?}: {e}", part.material))?;
            if influences.len() != part.positions.len() {
                return Err(format!(
                    "primitive {:?}: attribute counts differ",
                    part.material
                ));
            }
            parts.push((part, influences));
        }
        parts.sort_by(|(a, _), (b, _)| a.material.cmp(&b.material));
        let (primitives, influences) = parts.into_iter().unzip();
        let clips = gltf
            .animations()
            .map(|animation| read_clip(&animation, &buffers, &places))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(SkinnedMesh {
            mesh: Mesh {
                name: name.to_string(),
                primitives,
            },
            influences,
            bones,
            joints,
            clips,
        })
    }

    pub fn clip(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|clip| clip.name == name)
    }

    pub fn clip_names(&self) -> impl Iterator<Item = &str> {
        self.clips.iter().map(|clip| clip.name.as_str())
    }

    pub fn clip_or_first(&self, name: &str) -> Option<usize> {
        if name.is_empty() {
            (!self.clips.is_empty()).then_some(0)
        } else {
            self.clip(name)
        }
    }

    pub fn seconds(&self, clip: usize) -> f32 {
        self.clips[clip].seconds
    }

    pub fn bone(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|bone| bone.name == name)
    }

    pub fn posed(&self, layers: &[Layer]) -> Mesh {
        self.skinned(&self.bone_places(layers))
    }

    pub fn bone_at(&self, layers: &[Layer], bone: usize) -> [f32; 3] {
        let [x, y, z, _] = self.bone_places(layers)[bone][3];
        [x, z, y].map(|v| v * CENTIMETRES_PER_METRE)
    }

    pub fn carried(&self, layers: &[Layer], points: &[(usize, [f32; 3])]) -> Vec<[f32; 3]> {
        let places = self.bone_places(layers);
        let carry = |&(bone, point): &(usize, [f32; 3])| {
            let joint = self.joints.iter().find(|joint| joint.bone == bone)?;
            let by = in_unreal(&multiply(&places[bone], &joint.unbind));
            Some(transform_point(&by, point))
        };
        points.iter().filter_map(carry).collect()
    }

    fn bone_places(&self, layers: &[Layer]) -> Vec<Matrix> {
        let mut places: Vec<Matrix> = Vec::with_capacity(self.bones.len());
        for (bone, local) in self.bones.iter().zip(self.blended(layers)) {
            let local = local.matrix();
            places.push(match bone.parent {
                Some(parent) => multiply(&places[parent], &local),
                None => local,
            });
        }
        places
    }

    fn blended(&self, layers: &[Layer]) -> Vec<Placed> {
        let rest = || self.bones.iter().map(|bone| bone.rest).collect::<Vec<_>>();
        let total: f32 = layers.iter().map(|layer| layer.weight.max(0.0)).sum();
        if total <= 0.0 {
            return rest();
        }
        let mut sums = vec![Placed::NOTHING; self.bones.len()];
        for layer in layers.iter().filter(|layer| layer.weight > 0.0) {
            let mut pose = rest();
            let clip = &self.clips[layer.clip];
            for track in &clip.tracks {
                track.put(layer.seconds, &mut pose[track.bone]);
            }
            for ((sum, own), bone) in sums.iter_mut().zip(&pose).zip(&self.bones) {
                sum.add(own, layer.weight / total, bone.rest.turned);
            }
        }
        for sum in &mut sums {
            sum.turned = unit(sum.turned);
        }
        sums
    }

    fn skinned(&self, places: &[Matrix]) -> Mesh {
        let moves: Vec<Matrix> = self
            .joints
            .iter()
            .map(|joint| in_unreal(&multiply(&places[joint.bone], &joint.unbind)))
            .collect();
        let mut mesh = self.mesh.clone();
        for (part, influences) in mesh.primitives.iter_mut().zip(&self.influences) {
            for (vertex, influence) in influences.iter().enumerate() {
                let by = influence.matrix(&moves);
                part.positions[vertex] = transform_point(&by, part.positions[vertex]);
                part.normals[vertex] = transform_normal(&by, part.normals[vertex]);
                if let Some(map) = &mut part.normal_map {
                    let [x, y, z, hand] = map.tangents[vertex];
                    let [x, y, z] = transform_normal(&by, [x, y, z]);
                    map.tangents[vertex] = [x, y, z, hand];
                }
            }
        }
        mesh
    }
}

impl Influence {
    pub(crate) fn whole(joint: u16) -> Influence {
        Influence {
            joints: [joint, 0, 0, 0],
            weights: [1.0, 0.0, 0.0, 0.0],
        }
    }

    pub(crate) fn after(self, joints: u16) -> Influence {
        Influence {
            joints: self.joints.map(|joint| joint.saturating_add(joints)),
            ..self
        }
    }

    fn matrix(&self, moves: &[Matrix]) -> Matrix {
        let mut out = [[0.0; 4]; 4];
        for (&joint, &weight) in self.joints.iter().zip(&self.weights) {
            if weight > 0.0 {
                for (out, own) in out.iter_mut().zip(&moves[usize::from(joint)]) {
                    for (out, own) in out.iter_mut().zip(own) {
                        *out += own * weight;
                    }
                }
            }
        }
        out
    }
}

impl Placed {
    const NOTHING: Placed = Placed {
        moved: [0.0; 3],
        turned: [0.0; 4],
        scaled: [0.0; 3],
    };

    fn add(&mut self, other: &Placed, weight: f32, rest: Turn) {
        let side = if along(rest, other.turned) < 0.0 {
            -weight
        } else {
            weight
        };
        for axis in 0..3 {
            self.moved[axis] += other.moved[axis] * weight;
            self.scaled[axis] += other.scaled[axis] * weight;
        }
        for (sum, own) in self.turned.iter_mut().zip(other.turned) {
            *sum += own * side;
        }
    }

    fn matrix(&self) -> Matrix {
        let [x, y, z, w] = self.turned;
        let [sx, sy, sz] = self.scaled;
        let [mx, my, mz] = self.moved;
        [
            [
                (1.0 - 2.0 * (y * y + z * z)) * sx,
                2.0 * (x * y + z * w) * sx,
                2.0 * (x * z - y * w) * sx,
                0.0,
            ],
            [
                2.0 * (x * y - z * w) * sy,
                (1.0 - 2.0 * (x * x + z * z)) * sy,
                2.0 * (y * z + x * w) * sy,
                0.0,
            ],
            [
                2.0 * (x * z + y * w) * sz,
                2.0 * (y * z - x * w) * sz,
                (1.0 - 2.0 * (x * x + y * y)) * sz,
                0.0,
            ],
            [mx, my, mz, 1.0],
        ]
    }
}

impl Track {
    fn put(&self, seconds: f32, placed: &mut Placed) {
        let after = self.times.partition_point(|&time| time <= seconds);
        let (from, to) = (after.saturating_sub(1), after.min(self.times.len() - 1));
        let span = self.times[to] - self.times[from];
        let part = if span > 0.0 && !self.jumps {
            ((seconds - self.times[from]) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let line = |keys: &[[f32; 3]]| -> [f32; 3] {
            std::array::from_fn(|i| keys[from][i] + (keys[to][i] - keys[from][i]) * part)
        };
        match &self.keys {
            Keys::Moved(keys) => placed.moved = line(keys),
            Keys::Scaled(keys) => placed.scaled = line(keys),
            Keys::Turned(keys) => {
                let side = if along(keys[from], keys[to]) < 0.0 {
                    -part
                } else {
                    part
                };
                placed.turned = unit(std::array::from_fn(|i| {
                    keys[from][i] * (1.0 - part) + keys[to][i] * side
                }));
            }
        }
    }
}

fn along(a: Turn, b: Turn) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

fn unit(turn: Turn) -> Turn {
    let length = along(turn, turn).sqrt();
    if length > 0.0 {
        turn.map(|v| v / length)
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

fn in_unreal(m: &Matrix) -> Matrix {
    let [x, y, z, at] = [m[0], m[1], m[2], m[3]].map(|[a, b, c, d]| [a, c, b, d]);
    let [ax, ay, az, aw] = at;
    [
        x,
        z,
        y,
        [
            ax * CENTIMETRES_PER_METRE,
            ay * CENTIMETRES_PER_METRE,
            az * CENTIMETRES_PER_METRE,
            aw,
        ],
    ]
}

pub(crate) fn read_bones(
    document: &gltf::Document,
    reading: Reading,
) -> Result<(Vec<Bone>, BTreeMap<usize, usize>), String> {
    let scene = document
        .default_scene()
        .or_else(|| document.scenes().next())
        .ok_or("the file has no scene")?;
    let mut bones: Vec<Bone> = Vec::new();
    let mut places = BTreeMap::new();
    let whole = (!reading.is_usual()).then_some(bones.len());
    if whole.is_some() {
        bones.push(Bone {
            name: READ_ANOTHER_WAY.to_string(),
            parent: None,
            rest: Placed {
                moved: [0.0; 3],
                turned: if reading.is_z_up() {
                    LAID_BACK
                } else {
                    STRAIGHT
                },
                scaled: [reading.size(); 3],
            },
        });
    }
    let mut stack: Vec<(gltf::Node, Option<usize>)> =
        scene.nodes().map(|node| (node, whole)).collect();
    while let Some((node, parent)) = stack.pop() {
        let (moved, turned, scaled) = node.transform().decomposed();
        places.insert(node.index(), bones.len());
        stack.extend(node.children().map(|child| (child, Some(bones.len()))));
        bones.push(Bone {
            name: node.name().unwrap_or("unnamed").to_string(),
            parent,
            rest: Placed {
                moved,
                turned,
                scaled,
            },
        });
    }
    Ok((bones, places))
}

pub(crate) fn read_influences(
    primitive: &gltf::Primitive,
    buffers: &[&[u8]],
    joints: usize,
) -> Result<Vec<Influence>, String> {
    let reader = primitive.reader(|buffer| data(buffers, &buffer));
    let named = reader.read_joints(0).ok_or("has no JOINTS_0")?.into_u16();
    let weights = reader.read_weights(0).ok_or("has no WEIGHTS_0")?.into_f32();
    named
        .zip(weights)
        .map(|(joints_of, weights)| {
            let total: f32 = weights.iter().sum();
            if total <= 0.0 || !total.is_finite() {
                return Err("a vertex has no weight".to_string());
            }
            if joints_of.iter().any(|&joint| usize::from(joint) >= joints) {
                return Err("a vertex names a joint the skin does not have".to_string());
            }
            Ok(Influence {
                joints: joints_of,
                weights: weights.map(|weight| weight / total),
            })
        })
        .collect()
}

fn data<'a>(buffers: &[&'a [u8]], buffer: &gltf::Buffer) -> Option<&'a [u8]> {
    buffers.get(buffer.index()).copied()
}

pub(crate) fn read_joints(
    skin: &gltf::Skin,
    buffers: &[&[u8]],
    places: &BTreeMap<usize, usize>,
) -> Result<Vec<Joint>, String> {
    let reader = skin.reader(|buffer| data(buffers, &buffer));
    let mut unbinds = reader.read_inverse_bind_matrices().into_iter().flatten();
    let mut joints = Vec::new();
    for node in skin.joints() {
        let bone = places.get(&node.index());
        let unbind = unbinds.next().unwrap_or(IDENTITY);
        if !are_finite(&unbind) {
            return Err("one of its bones has a place that is not a finite number".to_string());
        }
        joints.push(Joint {
            bone: *bone.ok_or("one of its bones is not in the scene")?,
            unbind,
        });
    }
    Ok(joints)
}

fn values_of<T: Copy>(keys: Vec<T>, interpolation: Interpolation) -> Vec<T> {
    match interpolation {
        Interpolation::CubicSpline => keys.chunks_exact(3).map(|key| key[1]).collect(),
        Interpolation::Linear | Interpolation::Step => keys,
    }
}

fn are_finite<const N: usize>(keys: &[[f32; N]]) -> bool {
    keys.iter().flatten().all(|value| value.is_finite())
}

pub(crate) fn read_clip(
    animation: &gltf::Animation,
    buffers: &[&[u8]],
    places: &BTreeMap<usize, usize>,
) -> Result<Clip, String> {
    let name = animation.name().unwrap_or("unnamed").to_string();
    let mut tracks = Vec::new();
    for channel in animation.channels() {
        let wrong = |what: &str| format!("clip {name:?}: {what}");
        let Some(&bone) = places.get(&channel.target().node().index()) else {
            continue;
        };
        if channel.target().property() == Property::MorphTargetWeights {
            continue;
        }
        let interpolation = channel.sampler().interpolation();
        let reader = channel.reader(|buffer| data(buffers, &buffer));
        let times: Vec<f32> = reader
            .read_inputs()
            .ok_or_else(|| wrong("a track has no times"))?
            .collect();
        let keys = match reader
            .read_outputs()
            .ok_or_else(|| wrong("a track has no keys"))?
        {
            ReadOutputs::Translations(keys) => {
                Keys::Moved(values_of(keys.collect(), interpolation))
            }
            ReadOutputs::Rotations(keys) => {
                Keys::Turned(values_of(keys.into_f32().collect(), interpolation))
            }
            ReadOutputs::Scales(keys) => Keys::Scaled(values_of(keys.collect(), interpolation)),
            ReadOutputs::MorphTargetWeights(_) => continue,
        };
        let (count, is_whole) = match &keys {
            Keys::Moved(keys) | Keys::Scaled(keys) => (keys.len(), are_finite(keys)),
            Keys::Turned(keys) => (keys.len(), are_finite(keys)),
        };
        if times.is_empty() || times.len() != count {
            return Err(wrong("a track's times and keys differ"));
        }
        if !is_whole || !times.iter().all(|time| time.is_finite()) || !times.is_sorted() {
            return Err(wrong("a track holds a key that cannot be used"));
        }
        tracks.push(Track {
            bone,
            times,
            keys,
            jumps: interpolation == Interpolation::Step,
        });
    }
    let seconds = tracks
        .iter()
        .filter_map(|track| track.times.last())
        .fold(0.0f32, |longest, &last| longest.max(last));
    Ok(Clip {
        name,
        seconds,
        tracks,
    })
}

fn single_buffer(gltf: &gltf::Gltf) -> Result<(), String> {
    if gltf.buffers().len() > 1 {
        return Err("more than one buffer is not supported".to_string());
    }
    if let Some(Source::Uri(uri)) = gltf.buffers().next().map(|buffer| buffer.source()) {
        return Err(format!("external buffer {uri:?} is not supported"));
    }
    Ok(())
}

fn transform_point(m: &Matrix, p: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|row| m[0][row] * p[0] + m[1][row] * p[1] + m[2][row] * p[2] + m[3][row])
}

fn transform_normal(m: &Matrix, n: [f32; 3]) -> [f32; 3] {
    let moved = [0, 1, 2].map(|row| m[0][row] * n[0] + m[1][row] * n[1] + m[2][row] * n[2]);
    let length = moved.iter().map(|v| v * v).sum::<f32>().sqrt();
    if length > 0.0 {
        moved.map(|v| v / length)
    } else {
        moved
    }
}

fn read_primitive(primitive: &gltf::Primitive, blob: Option<&[u8]>) -> Result<Primitive, String> {
    let material = primitive.material();
    let label = material.name().unwrap_or("unnamed").to_string();
    if primitive.mode() != Mode::Triangles {
        return Err(format!(
            "primitive {label:?}: mode {:?} is not supported, only triangles",
            primitive.mode()
        ));
    }
    if primitive.morph_targets().next().is_some() {
        return Err(format!(
            "primitive {label:?}: morph targets are not supported"
        ));
    }
    if primitive
        .attributes()
        .any(|(_, accessor)| accessor.sparse().is_some())
    {
        return Err(format!(
            "primitive {label:?}: sparse accessors are not supported"
        ));
    }
    let reader = primitive.reader(|_| blob);
    let positions: Vec<[f32; 3]> = reader
        .read_positions()
        .ok_or_else(|| format!("primitive {label:?} has no POSITION"))?
        .map(gltf_to_unreal)
        .collect();
    let normals: Vec<[f32; 3]> = reader
        .read_normals()
        .ok_or_else(|| format!("primitive {label:?} has no NORMAL"))?
        .map(|n| gltf_direction_to_unreal(transform_normal(&IDENTITY, n)))
        .collect();
    let uvs: Vec<[f32; 2]> = match reader.read_tex_coords(0) {
        Some(coords) => coords.into_f32().collect(),
        None => vec![[0.0, 0.0]; positions.len()],
    };
    let colors: Vec<[u8; 4]> = reader
        .read_colors(0)
        .map(|colors| colors.into_rgba_u8().collect())
        .unwrap_or_default();
    let mut indices: Vec<u32> = match reader.read_indices() {
        Some(indices) => indices.into_u32().collect(),
        None => (0..positions.len() as u32).collect(),
    };
    let whole = colors.is_empty() || colors.len() == positions.len();
    if normals.len() != positions.len() || uvs.len() != positions.len() || !whole {
        return Err(format!("primitive {label:?}: attribute counts differ"));
    }
    if !indices.len().is_multiple_of(3) || indices.iter().any(|&i| i as usize >= positions.len()) {
        return Err(format!(
            "primitive {label:?}: indices are not whole triangles"
        ));
    }
    for triangle in indices.chunks_mut(3) {
        triangle.swap(1, 2);
    }
    let normal_map = match material.normal_texture() {
        Some(texture) => {
            if texture.tex_coord() != 0 {
                return Err(format!(
                    "primitive {label:?}: the normal map must use TEXCOORD_0"
                ));
            }
            Some(NormalMap {
                image: normal_image(texture.texture().source().map(|image| image.source()), blob)
                    .map_err(|e| format!("primitive {label:?}: normal map {e}"))?,
                scale: texture.scale(),
                tangents: vertex_tangents(&positions, &normals, &uvs, &indices),
            })
        }
        None => None,
    };
    Ok(Primitive {
        material: label,
        base_color: material.pbr_metallic_roughness().base_color_factor(),
        positions,
        normals,
        uvs,
        colors,
        indices,
        normal_map,
    })
}

fn normal_image(
    source: Option<gltf::image::Source<'_>>,
    blob: Option<&[u8]>,
) -> Result<Arc<Image>, String> {
    let Some(gltf::image::Source::View { view, mime_type }) = source else {
        return Err("must be embedded in the file".to_string());
    };
    if mime_type != "image/png" {
        return Err(format!("is {mime_type}, only image/png is supported"));
    }
    let bytes = blob
        .and_then(|blob| blob.get(view.offset()..view.offset() + view.length()))
        .ok_or("lies outside the buffer")?;
    let image = Image::from_png(bytes)?;
    if image.width.max(image.height) > MAX_SIZE {
        return Err(format!("is larger than {} pixels", MAX_SIZE));
    }
    Ok(Arc::new(image))
}
