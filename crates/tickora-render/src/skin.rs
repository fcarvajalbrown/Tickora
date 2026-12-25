use std::collections::BTreeMap;

use gltf::animation::util::ReadOutputs;
use gltf::animation::{Interpolation, Property};

use crate::mesh::{
    CENTIMETRES_PER_METRE, IDENTITY, Mesh, multiply, read_primitive, single_buffer,
    transform_normal, transform_point,
};

type Matrix = [[f32; 4]; 4];
type Turn = [f32; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub clip: usize,
    pub seconds: f32,
    pub weight: f32,
}

#[derive(Clone, Debug)]
pub struct SkinnedMesh {
    pub mesh: Mesh,
    influences: Vec<Vec<Influence>>,
    bones: Vec<Bone>,
    joints: Vec<Joint>,
    clips: Vec<Clip>,
}

#[derive(Clone, Copy, Debug)]
struct Influence {
    joints: [u16; 4],
    weights: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Placed {
    moved: [f32; 3],
    turned: Turn,
    scaled: [f32; 3],
}

#[derive(Clone, Debug)]
struct Bone {
    name: String,
    parent: Option<usize>,
    rest: Placed,
}

#[derive(Clone, Copy, Debug)]
struct Joint {
    bone: usize,
    unbind: Matrix,
}

#[derive(Clone, Debug)]
struct Clip {
    name: String,
    seconds: f32,
    tracks: Vec<Track>,
}

#[derive(Clone, Debug)]
struct Track {
    bone: usize,
    times: Vec<f32>,
    keys: Keys,
}

#[derive(Clone, Debug)]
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
        let mut skinned = gltf
            .nodes()
            .filter_map(|node| Some((node.mesh()?, node.skin()?)));
        let (mesh, skin) = skinned.next().ok_or("the file has no skinned mesh")?;
        if skinned.next().is_some() {
            return Err("more than one skinned mesh is not supported".to_string());
        }
        let (bones, places) = read_bones(&gltf)?;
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
            let part = read_primitive(&primitive, blob, &IDENTITY)?;
            let influences = read_influences(&primitive, blob, joints.len())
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
            .map(|animation| read_clip(&animation, blob, &places))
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
        let part = if span > 0.0 {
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

fn read_bones(gltf: &gltf::Gltf) -> Result<(Vec<Bone>, BTreeMap<usize, usize>), String> {
    let scene = gltf
        .default_scene()
        .or_else(|| gltf.scenes().next())
        .ok_or("the file has no scene")?;
    let mut bones = Vec::new();
    let mut places = BTreeMap::new();
    let mut stack: Vec<(gltf::Node, Option<usize>)> =
        scene.nodes().map(|node| (node, None)).collect();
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
    if places.len() < gltf.nodes().count() {
        return Err("a node is not in the scene".to_string());
    }
    Ok((bones, places))
}

fn read_influences(
    primitive: &gltf::Primitive,
    blob: Option<&[u8]>,
    joints: usize,
) -> Result<Vec<Influence>, String> {
    let reader = primitive.reader(|_| blob);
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

fn read_clip(
    animation: &gltf::Animation,
    blob: Option<&[u8]>,
    places: &BTreeMap<usize, usize>,
) -> Result<Clip, String> {
    let name = animation.name().unwrap_or("unnamed").to_string();
    let mut tracks = Vec::new();
    for channel in animation.channels() {
        let wrong = |what: &str| format!("clip {name:?}: {what}");
        if channel.sampler().interpolation() != Interpolation::Linear {
            return Err(wrong("only linear keys are supported"));
        }
        if channel.target().property() == Property::MorphTargetWeights {
            return Err(wrong("morph targets are not supported"));
        }
        let reader = channel.reader(|_| blob);
        let times: Vec<f32> = reader
            .read_inputs()
            .ok_or_else(|| wrong("a track has no times"))?
            .collect();
        let keys = match reader
            .read_outputs()
            .ok_or_else(|| wrong("a track has no keys"))?
        {
            ReadOutputs::Translations(keys) => Keys::Moved(keys.collect()),
            ReadOutputs::Rotations(keys) => Keys::Turned(keys.into_f32().collect()),
            ReadOutputs::Scales(keys) => Keys::Scaled(keys.collect()),
            ReadOutputs::MorphTargetWeights(_) => {
                return Err(wrong("morph targets are not supported"));
            }
        };
        let count = match &keys {
            Keys::Moved(keys) | Keys::Scaled(keys) => keys.len(),
            Keys::Turned(keys) => keys.len(),
        };
        if times.is_empty() || times.len() != count {
            return Err(wrong("a track's times and keys differ"));
        }
        tracks.push(Track {
            bone: places[&channel.target().node().index()],
            times,
            keys,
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
