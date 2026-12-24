use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use super::blocks::{BLOCK_BYTES, Blocks, Place};
use super::cost::FrameCost;
use super::pages::{Kept, Pages};
use crate::math::Mat4;
use crate::mesh::Mesh;
use crate::scene3::{self, Group, Scene3};

const MOVING_BYTES: u64 = 4 << 20;
const CLIP_BYTES: u64 = 2 << 20;
const MOST_MOVING_BYTES: u64 = 1 << 30;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Home {
    Page(usize),
    Block(usize),
}

pub(super) struct Piece {
    pub home: Home,
    pub vertices: Range<u64>,
    pub tangents: Range<u64>,
    pub count: u32,
}

struct Casters {
    blocks: Blocks,
    projection: [u64; 16],
    placed: Vec<(u64, usize, u64)>,
}

pub(super) struct Geometry {
    entries: HashMap<Key, Entry>,
    shown: Vec<Key>,
    frame: u64,
    baked: u64,
    pages: Pages,
    full: bool,
    most_moving: u64,
    pub moving: Blocks,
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
            most_moving: MOST_MOVING_BYTES,
            moving: Blocks::new("tickora moving meshes", MOVING_BYTES, BLOCK_BYTES),
            casters: std::array::from_fn(|_| Casters {
                blocks: Blocks::new("tickora shadow casters", CLIP_BYTES, BLOCK_BYTES),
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
        self.moving.clear();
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
    ) -> Result<Vec<Vec<Piece>>, String> {
        let pieces = self.pieces(device, queue, scene, groups, lines, cost);
        let frame = self.frame;
        self.entries
            .retain(|_, entry| entry.kept.is_some() || entry.last == frame);
        pieces
    }

    fn pieces(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene3,
        groups: &[Group<'_>],
        lines: bool,
        cost: &mut FrameCost,
    ) -> Result<Vec<Vec<Piece>>, String> {
        let frame = self.frame;
        let largest = device.limits().max_buffer_size;
        let mut moving = 0;
        self.pages.open_first(device, cost);
        let mut all = Vec::with_capacity(groups.len());
        for group in groups {
            let mut pieces = Vec::with_capacity(group.chunks.len());
            for &chunk in &group.chunks {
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
                    continue;
                }
                self.shown.push(key);
                let count = (entry.vertices.len() as u64 / scene3::VERTEX_SIZE) as u32;
                if entry.kept.is_none() && frame - entry.since >= SETTLED_FRAMES {
                    entry.kept =
                        self.pages
                            .put(device, queue, &entry.vertices, &entry.tangents, cost);
                    self.full |= entry.kept.is_none();
                }
                if let Some(kept) = &entry.kept {
                    pieces.push(Piece {
                        home: Home::Page(kept.page),
                        vertices: kept.vertices.clone(),
                        tangents: kept.tangents.clone(),
                        count,
                    });
                    continue;
                }
                let bytes = (entry.vertices.len() + entry.tangents.len()) as u64;
                moving += bytes;
                if bytes > largest {
                    return Err(format!(
                        "the mesh {:?} needs {} MB on the graphics card, and one mesh can have {} MB",
                        instance.mesh.name,
                        bytes.div_ceil(1 << 20),
                        largest >> 20
                    ));
                }
                if moving > self.most_moving {
                    return Err(format!(
                        "its meshes need more than the {} MB on the graphics card that one picture can use",
                        self.most_moving >> 20
                    ));
                }
                let [vertices, tangents] = self
                    .moving
                    .push_together([&entry.vertices, &entry.tangents]);
                pieces.push(Piece {
                    home: Home::Block(vertices.block),
                    vertices: vertices.range,
                    tangents: tangents.range,
                    count,
                });
            }
            all.push(pieces);
        }
        Ok(all)
    }

    pub(super) fn buffer<'a>(&'a self, home: Home, moving: &'a [wgpu::Buffer]) -> &'a wgpu::Buffer {
        match home {
            Home::Page(page) => self.pages.buffer(page),
            Home::Block(block) => &moving[block],
        }
    }

    pub(super) fn casters(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layer: usize,
        view_projection: &Mat4,
        cost: &mut FrameCost,
    ) -> Vec<(wgpu::Buffer, u32)> {
        let rows = view_projection.rows();
        let projection: [u64; 16] = std::array::from_fn(|at| rows[at / 4][at % 4].to_bits());
        let Casters {
            blocks,
            projection: last_projection,
            placed: last_placed,
        } = &mut self.casters[layer];
        let same_view = *last_projection == projection;
        let shown = self.shown.iter().map(|key| self.entries[key].id);
        if !same_view || !shown.eq(last_placed.iter().map(|(id, ..)| *id)) {
            blocks.clear();
            let mut placed = Vec::with_capacity(self.shown.len());
            let mut changed: Vec<Place> = Vec::new();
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
                let at = blocks.push(&clip.1);
                let place = (entry.id, at.block, at.range.start);
                if !same_view || last_placed.get(placed.len()) != Some(&place) {
                    match changed.last_mut() {
                        Some(run) if run.block == at.block && run.range.end == at.range.start => {
                            run.range.end = at.range.end;
                        }
                        _ => changed.push(at),
                    }
                }
                placed.push(place);
            }
            blocks.upload_parts(device, queue, &changed, cost);
            *last_projection = projection;
            *last_placed = placed;
        }
        blocks
            .filled()
            .map(|(buffer, bytes)| (buffer, (bytes / CLIP_VERTEX_SIZE) as u32))
            .filter(|(_, count)| *count > 0)
            .collect()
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
        let kept = pieces
            .unwrap()
            .iter()
            .flatten()
            .filter(|piece| matches!(piece.home, Home::Page(_)))
            .count();
        (cost.chunks_baked, kept)
    }

    #[test]
    fn meshes_go_into_as_many_blocks_as_they_need_and_too_many_are_refused() {
        let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
        let mut geometry = Geometry {
            moving: Blocks::new("test", TRIANGLE_BYTES, 2 * TRIANGLE_BYTES),
            most_moving: 5 * TRIANGLE_BYTES,
            ..Geometry::default()
        };
        let homes = |geometry: &mut Geometry, places: &[f64]| {
            let scene = scene(places);
            geometry.begin();
            let pieces = geometry.gather(
                &renderer.device,
                &renderer.queue,
                &scene,
                &scene.groups(),
                false,
                &mut FrameCost::default(),
            )?;
            Ok::<_, String>(pieces.iter().flatten().map(|p| p.home).collect::<Vec<_>>())
        };
        let five = [0.0, 1.0, 2.0, 3.0, 4.0];
        let wanted = [0, 0, 1, 1, 2].map(Home::Block);
        assert_eq!(homes(&mut geometry, &five).unwrap(), wanted);
        let six = [5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
        let refused = homes(&mut geometry, &six).unwrap_err();
        assert!(refused.contains("graphics card"), "{refused}");
        assert_eq!(geometry.entries.len(), 6);
        assert_eq!(homes(&mut geometry, &five).unwrap(), wanted);
        assert_eq!(geometry.entries.len(), 5);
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
