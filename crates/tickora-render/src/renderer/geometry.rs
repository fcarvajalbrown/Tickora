use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use super::cost::{self, FrameCost};
use super::stream::Stream;
use crate::math::Mat4;
use crate::mesh::Mesh;
use crate::scene3::{self, Group, Scene3};

const KEPT_BYTES: u64 = 16 << 20;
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

struct Kept {
    vertices: Range<u64>,
    tangents: Range<u64>,
}

struct Entry {
    _mesh: Arc<Mesh>,
    vertices: Vec<u8>,
    tangents: Vec<u8>,
    since: u64,
    last: u64,
    kept: Option<Kept>,
    clips: [Option<([u64; 16], Vec<u8>)>; scene3::MAX_SHADOW_SPOTS],
}

pub(super) struct Piece {
    pub kept: bool,
    pub vertices: Range<u64>,
    pub tangents: Range<u64>,
    pub count: u32,
}

pub(super) struct Geometry {
    entries: HashMap<Key, Entry>,
    shown: Vec<Key>,
    frame: u64,
    kept: Option<wgpu::Buffer>,
    kept_bytes: u64,
    full: bool,
    pub moving: Stream,
    clips: [Stream; scene3::MAX_SHADOW_SPOTS],
}

impl Default for Geometry {
    fn default() -> Self {
        Geometry {
            entries: HashMap::new(),
            shown: Vec::new(),
            frame: 0,
            kept: None,
            kept_bytes: 0,
            full: false,
            moving: Stream::vertices("tickora moving meshes", MOVING_BYTES),
            clips: std::array::from_fn(|_| Stream::vertices("tickora shadow casters", CLIP_BYTES)),
        }
    }
}

impl Geometry {
    pub(super) fn begin(&mut self) {
        self.frame += 1;
        self.shown.clear();
        self.moving.bytes.clear();
        if self.full {
            self.entries.clear();
            self.kept_bytes = 0;
            self.full = false;
        }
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
        let kept_buffer = self.kept.get_or_insert_with(|| {
            cost.allocations += 1;
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("tickora static meshes"),
                size: KEPT_BYTES,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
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
                            Entry {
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
                            let size = (entry.vertices.len() + entry.tangents.len()) as u64;
                            if self.kept_bytes + size > KEPT_BYTES {
                                self.full = true;
                            } else {
                                let mut put = |bytes: &[u8]| {
                                    let start = self.kept_bytes;
                                    if !bytes.is_empty() {
                                        queue.write_buffer(kept_buffer, start, bytes);
                                    }
                                    self.kept_bytes += bytes.len() as u64;
                                    start..self.kept_bytes
                                };
                                entry.kept = Some(Kept {
                                    vertices: put(&entry.vertices),
                                    tangents: put(&entry.tangents),
                                });
                                cost.uploaded_kb += cost::kilobytes(size as usize);
                            }
                        }
                        Some(match &entry.kept {
                            Some(kept) => Piece {
                                kept: true,
                                vertices: kept.vertices.clone(),
                                tangents: kept.tangents.clone(),
                                count,
                            },
                            None => Piece {
                                kept: false,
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

    pub(super) fn kept(&self) -> Option<&wgpu::Buffer> {
        self.kept.as_ref()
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
        let stream = &mut self.clips[layer];
        stream.bytes.clear();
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
            stream.bytes.extend_from_slice(&clip.1);
        }
        let count = (stream.bytes.len() as u64 / CLIP_VERTEX_SIZE) as u32;
        stream
            .upload(device, queue, cost)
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
