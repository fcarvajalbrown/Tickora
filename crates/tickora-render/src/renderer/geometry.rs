use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use super::cost::FrameCost;
use super::pages::{Kept, Pages};
use super::stream::Stream;
use crate::math::Mat4;
use crate::mesh::Mesh;
use crate::scene3::{self, Group, Scene3};

const MOVING_BYTES: u64 = 4 << 20;
const CLIP_BYTES: u64 = 2 << 20;
const SETTLED_FRAMES: u64 = 30;
pub(super) const CLIP_VERTEX_SIZE: u64 = 16;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Key {
    mesh: usize,
    primitive: usize,
    location: [u64; 3],
    rotation: [u64; 3],
    scale: u64,
    color: Option<[u32; 4]>,
    lines: bool,
}

struct Entry {
    id: u64,
    _mesh: Arc<Mesh>,
    vertices: Vec<u8>,
    tangents: Vec<u8>,
    since: u64,
    last: u64,
    kept: Option<Kept>,
    clips: [Option<([u64; 16], Vec<u8>)>; scene3::MAX_SHADOW_SPOTS],
}

pub(super) struct Piece {
    pub page: Option<usize>,
    pub vertices: Range<u64>,
    pub tangents: Range<u64>,
    pub count: u32,
}

struct Casters {
    stream: Stream,
    projection: [u64; 16],
    placed: Vec<(u64, u64)>,
}

pub(super) struct Geometry {
    entries: HashMap<Key, Entry>,
    shown: Vec<Key>,
    frame: u64,
    baked: u64,
    pages: Pages,
    full: bool,
    pub moving: Stream,
    casters: [Casters; scene3::MAX_SHADOW_SPOTS],
}

impl Default for Geometry {
    fn default() -> Self {
        Geometry {
            entries: HashMap::new(),
            shown: Vec::new(),
            frame: 0,
            baked: 0,
            pages: Pages::default(),
            full: false,
            moving: Stream::vertices("tickora moving meshes", MOVING_BYTES),
            casters: std::array::from_fn(|_| Casters {
                stream: Stream::vertices("tickora shadow casters", CLIP_BYTES),
                projection: [0; 16],
                placed: Vec::new(),
            }),
        }
    }
}

impl Geometry {
    pub(super) fn begin(&mut self) {
        if self.full {
            self.drop_unseen();
            self.full = false;
        }
        self.frame += 1;
        self.shown.clear();
        self.moving.bytes.clear();
    }

    fn drop_unseen(&mut self) {
        let Geometry {
            entries,
            pages,
            frame,
            ..
        } = self;
        entries.retain(|_, entry| {
            let seen = entry.last == *frame;
            if let Some(kept) = entry.kept.as_ref().filter(|_| !seen) {
                pages.give(kept);
            }
            seen
        });
    }

    pub(super) fn gather(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene3,
        groups: &[Group<'_>],
        lines: bool,
        cost: &mut FrameCost,
    ) -> Vec<Vec<Piece>> {
        let frame = self.frame;
        let pages = &mut self.pages;
        pages.open_first(device, cost);
        let pieces = groups
            .iter()
            .map(|group| {
                group
                    .chunks
                    .iter()
                    .filter_map(|&chunk| {
                        let instance = &scene.instances[chunk.instance];
                        let turn = instance.rotation;
                        let key = Key {
                            mesh: Arc::as_ptr(&instance.mesh) as usize,
                            primitive: chunk.primitive,
                            location: instance.location.map(f64::to_bits),
                            rotation: [turn.pitch, turn.yaw, turn.roll].map(f64::to_bits),
                            scale: instance.scale.to_bits(),
                            color: instance.color.map(|color| color.map(f32::to_bits)),
                            lines,
                        };
                        let entry = self.entries.entry(key).or_insert_with(|| {
                            let mut vertices = Vec::new();
                            let mut tangents = Vec::new();
                            scene.bake(chunk, lines, &mut vertices, &mut tangents);
                            cost.chunks_baked += 1;
                            self.baked += 1;
                            Entry {
                                id: self.baked,
                                _mesh: instance.mesh.clone(),
                                vertices,
                                tangents,
                                since: frame,
                                last: frame,
                                kept: None,
                                clips: Default::default(),
                            }
                        });
                        if entry.last + 1 < frame {
                            entry.since = frame;
                        }
                        entry.last = frame;
                        if entry.vertices.is_empty() {
                            return None;
                        }
                        self.shown.push(key);
                        let count = (entry.vertices.len() as u64 / scene3::VERTEX_SIZE) as u32;
                        if entry.kept.is_none() && frame - entry.since >= SETTLED_FRAMES {
                            entry.kept =
                                pages.put(device, queue, &entry.vertices, &entry.tangents, cost);
                            self.full |= entry.kept.is_none();
                        }
                        Some(match &entry.kept {
                            Some(kept) => Piece {
                                page: Some(kept.page),
                                vertices: kept.vertices.clone(),
                                tangents: kept.tangents.clone(),
                                count,
                            },
                            None => Piece {
                                page: None,
                                vertices: self.moving.push(&entry.vertices),
                                tangents: self.moving.push(&entry.tangents),
                                count,
                            },
                        })
                    })
                    .collect()
            })
            .collect();
        self.entries
            .retain(|_, entry| entry.kept.is_some() || entry.last == frame);
        pieces
    }

    pub(super) fn page(&self, page: usize) -> &wgpu::Buffer {
        self.pages.buffer(page)
    }

    pub(super) fn casters(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layer: usize,
        view_projection: &Mat4,
        cost: &mut FrameCost,
    ) -> Option<(wgpu::Buffer, u32)> {
        let rows = view_projection.rows();
        let projection: [u64; 16] = std::array::from_fn(|at| rows[at / 4][at % 4].to_bits());
        let Casters {
            stream,
            projection: last_projection,
            placed: last_placed,
        } = &mut self.casters[layer];
        let same_view = *last_projection == projection;
        let shown = self.shown.iter().map(|key| self.entries[key].id);
        if !same_view || !shown.eq(last_placed.iter().map(|(id, _)| *id)) {
            stream.bytes.clear();
            let mut placed = Vec::with_capacity(self.shown.len());
            let mut changed: Vec<Range<u64>> = Vec::new();
            for key in &self.shown {
                let Some(entry) = self.entries.get_mut(key) else {
                    continue;
                };
                let clip = entry.clips[layer].get_or_insert_with(|| ([0; 16], Vec::new()));
                if clip.0 != projection || clip.1.is_empty() {
                    clip.0 = projection;
                    clip.1.clear();
                    clip_vertices(&entry.vertices, view_projection, &mut clip.1);
                }
                let range = stream.push(&clip.1);
                let place = (entry.id, range.start);
                if !same_view || last_placed.get(placed.len()) != Some(&place) {
                    match changed.last_mut() {
                        Some(run) if run.end == range.start => run.end = range.end,
                        _ => changed.push(range),
                    }
                }
                placed.push(place);
            }
            stream.upload_parts(device, queue, &changed, cost);
            *last_projection = projection;
            *last_placed = placed;
        }
        let count = (stream.bytes.len() as u64 / CLIP_VERTEX_SIZE) as u32;
        stream
            .buffer()
            .filter(|_| count > 0)
            .map(|buffer| (buffer, count))
    }
}

fn clip_vertices(vertices: &[u8], view_projection: &Mat4, bytes: &mut Vec<u8>) {
    for vertex in vertices.chunks_exact(scene3::VERTEX_SIZE as usize) {
        let read = |at: usize| {
            f64::from(f32::from_le_bytes([
                vertex[at],
                vertex[at + 1],
                vertex[at + 2],
                vertex[at + 3],
            ]))
        };
        let clip = view_projection.apply([read(0), read(4), read(8), 1.0]);
        for value in clip {
            bytes.extend_from_slice(&(value as f32).to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::Primitive;
    use crate::renderer::{AdapterChoice, Renderer};
    use crate::{MeshInstance, PerspectiveCamera, Rotator};

    const TRIANGLE_BYTES: u64 = 3 * scene3::VERTEX_SIZE;

    fn scene(places: &[f64]) -> Scene3 {
        let mesh = Arc::new(Mesh {
            name: "part".to_string(),
            primitives: vec![Primitive {
                material: "part".to_string(),
                base_color: [1.0; 4],
                positions: vec![[0.0; 3], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                normals: vec![[1.0, 0.0, 0.0]; 3],
                uvs: vec![[0.0; 2]; 3],
                indices: vec![0, 1, 2],
                normal_map: None,
            }],
        });
        Scene3 {
            background: [0, 0, 0, 255],
            ambient: [1.0; 3],
            exposure: 1.0,
            white_point: 11.2,
            instances: places
                .iter()
                .map(|&x| MeshInstance::new(mesh.clone(), [x, 0.0, 0.0]))
                .collect(),
            lights: Vec::new(),
            spots: Vec::new(),
            textures: Default::default(),
            gobos: Default::default(),
            materials: Default::default(),
            sampling: Default::default(),
            fog: Default::default(),
            fog_areas: Vec::new(),
            indirect: Default::default(),
            ssao: Default::default(),
            post: Default::default(),
            tick: 0,
            camera: PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap(),
        }
    }

    fn gather(geometry: &mut Geometry, renderer: &Renderer, scene: &Scene3) -> (u32, usize) {
        let mut cost = FrameCost::default();
        geometry.begin();
        let pieces = geometry.gather(
            &renderer.device,
            &renderer.queue,
            scene,
            &scene.groups(),
            false,
            &mut cost,
        );
        let kept = pieces.iter().flatten().filter(|p| p.page.is_some()).count();
        (cost.chunks_baked, kept)
    }

    #[test]
    fn a_full_budget_keeps_what_fits_and_makes_room_from_what_left() {
        let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
        let mut geometry = Geometry {
            pages: Pages::new(TRIANGLE_BYTES, 2 * TRIANGLE_BYTES),
            ..Geometry::default()
        };
        let three = scene(&[0.0, 10.0, 20.0]);
        assert_eq!(gather(&mut geometry, &renderer, &three), (3, 0));
        for _ in 0..SETTLED_FRAMES - 1 {
            assert_eq!(gather(&mut geometry, &renderer, &three), (0, 0));
        }
        for _ in 0..3 * SETTLED_FRAMES {
            assert_eq!(gather(&mut geometry, &renderer, &three), (0, 2));
        }
        let mut moved = scene(&[]);
        moved.instances = three.instances[1..].to_vec();
        gather(&mut geometry, &renderer, &moved);
        gather(&mut geometry, &renderer, &moved);
        assert_eq!(gather(&mut geometry, &renderer, &moved), (0, 2));
    }
}
