use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Weak};

use super::blocks::{BLOCK_BYTES, Blocks, Place};
use super::cost::FrameCost;
use super::packed::{self, Parts, Shape};
use super::pages::{Kept, Pages, ROOM_AFTER_LOADING_BYTES};
use super::sight::{self, Sight, Solid};
use super::stream::Stream;
use crate::math::{Mat4, Vec3};
use crate::mesh::Mesh;
use crate::scene3::{Group, MAX_SHADOW_SPOTS, Material, Scene3, SpotLight};

const MOVING_BYTES: u64 = 4 << 20;
const PLACES_BYTES: u64 = 1 << 20;
const MOST_MOVING_BYTES: u64 = 1 << 30;
const SETTLED_FRAMES: u64 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    mesh: usize,
    primitive: usize,
    lines: bool,
}

struct Entry {
    id: u64,
    mesh: Weak<Mesh>,
    solid: Solid,
    shape: Shape,
    bytes: Vec<u8>,
    since: u64,
    last: u64,
    kept: Option<Kept>,
    sent: Option<(u64, Place)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Home {
    Page(usize),
    Block(usize),
}

pub(super) struct Batch {
    pub home: Home,
    pub parts: Parts,
    pub indices: u32,
    pub places: Range<u64>,
    pub copies: u32,
}

pub(super) struct Lamp {
    pub sight: Sight,
    pub location: Vec3,
    pub projection: Mat4,
    pub shines_into_view: bool,
    pub lit: Option<Solid>,
    pub map: Map,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Map {
    pub texture: u32,
    pub side: u32,
    pub bias: (i32, u32),
}

impl Lamp {
    pub(super) fn of(spot: &SpotLight, camera: &Sight, map: Map, scene: &Scene3) -> Lamp {
        let projection = spot.shadow_projection();
        let screens = sight::screens(
            &scene.instances,
            spot.location,
            sight::near_corner(&projection, spot.near_plane),
        );
        let corners = sight::cone_corners(spot.location, &projection, spot.attenuation_radius);
        Lamp {
            sight: Sight::through(&projection).behind(screens),
            location: spot.location,
            shines_into_view: camera.meets(&corners),
            lit: spot.kept_in.and_then(|lamp_box| {
                Solid::around(lamp_box.corners().into_iter().chain([spot.location]))
            }),
            projection,
            map,
        }
    }
}

struct Seen {
    order: u64,
    key: Key,
    model: Mat4,
    instance: usize,
}

#[derive(Default)]
struct Drawn {
    map: Option<Map>,
    casters: Vec<u64>,
}

pub(super) struct Shadow {
    pub batches: Vec<Batch>,
    pub places: Option<wgpu::Buffer>,
}

pub(super) struct Gathered {
    pub groups: Vec<Vec<Batch>>,
    pub places: Option<wgpu::Buffer>,
    pub shadows: Vec<Option<Shadow>>,
    pub moving: Vec<wgpu::Buffer>,
}

struct Places {
    stream: Stream,
    uploaded: Vec<u8>,
}

impl Places {
    fn new(label: &'static str) -> Self {
        Places {
            stream: Stream::vertices(label, PLACES_BYTES),
            uploaded: Vec::new(),
        }
    }

    fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cost: &mut FrameCost,
    ) -> Option<wgpu::Buffer> {
        if self.stream.bytes != self.uploaded {
            self.stream.upload(device, queue, cost);
            self.uploaded.clone_from(&self.stream.bytes);
        }
        self.stream.buffer()
    }
}

pub(super) struct Geometry {
    entries: HashMap<Key, Entry>,
    frame: u64,
    made: u64,
    pages: Pages,
    full: bool,
    most_moving: u64,
    moving_bytes: u64,
    moving: Blocks,
    places: Places,
    casters: [Places; MAX_SHADOW_SPOTS],
    drawn: [Drawn; MAX_SHADOW_SPOTS],
}

impl Default for Geometry {
    fn default() -> Self {
        Geometry {
            entries: HashMap::new(),
            frame: 0,
            made: 0,
            pages: Pages::default(),
            full: false,
            most_moving: MOST_MOVING_BYTES,
            moving_bytes: 0,
            moving: Blocks::new("tickora moving meshes", MOVING_BYTES, BLOCK_BYTES),
            places: Places::new("tickora places"),
            casters: std::array::from_fn(|_| Places::new("tickora shadow casters")),
            drawn: Default::default(),
        }
    }
}

pub(super) struct Asked<'a> {
    pub scene: &'a Scene3,
    pub groups: &'a [Group<'a>],
    pub materials: &'a [Material],
    pub lines: bool,
    pub view: Sight,
    pub lamps: &'a [Lamp],
}

impl Geometry {
    pub(super) fn reserve_casters(&mut self, device: &wgpu::Device) {
        for caster in &mut self.casters {
            caster.stream.reserve(device);
        }
    }

    fn begin(&mut self) {
        self.make_room();
        self.frame += 1;
        self.moving.clear();
        self.moving_bytes = 0;
        self.places.stream.bytes.clear();
        for places in &mut self.casters {
            places.stream.bytes.clear();
        }
    }

    fn make_room(&mut self) {
        let Geometry {
            entries,
            pages,
            frame,
            full,
            ..
        } = self;
        let crowded = std::mem::take(full);
        entries.retain(|_, entry| {
            let gone = entry.mesh.strong_count() == 0;
            let stays = !gone && (!crowded || entry.last == *frame);
            if let Some(kept) = entry.kept.as_ref().filter(|_| !stays) {
                pages.give(kept);
            }
            stays
        });
    }

    pub(super) fn gather(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        asked: &Asked<'_>,
        cost: &mut FrameCost,
    ) -> Result<Gathered, String> {
        self.begin();
        let gathered = self.everything(device, queue, asked, cost);
        if gathered.is_err() {
            self.drawn = Default::default();
        }
        let frame = self.frame;
        self.entries
            .retain(|_, entry| entry.kept.is_some() || entry.last == frame);
        gathered
    }

    fn everything(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        asked: &Asked<'_>,
        cost: &mut FrameCost,
    ) -> Result<Gathered, String> {
        self.pages.open_first(device, cost);
        let mut casting: Vec<Vec<Seen>> = asked.lamps.iter().map(|_| Vec::new()).collect();
        let mut groups = Vec::with_capacity(asked.groups.len());
        for (group, material) in asked.groups.iter().zip(asked.materials) {
            let seen = self.look(asked, group, &mut casting);
            let mut batches = Vec::new();
            for run in seen.chunk_by(|one, next| one.order == next.order) {
                let start = self.places.stream.bytes.len() as u64;
                for seen in run {
                    let instance = &asked.scene.instances[seen.instance];
                    packed::placed_bytes(
                        &mut self.places.stream.bytes,
                        instance,
                        &seen.model,
                        &instance.mesh.primitives[seen.key.primitive],
                        material,
                    );
                }
                let end = self.places.stream.bytes.len() as u64;
                batches.push(self.batch(device, run, start..end, cost)?);
            }
            groups.push(batches);
        }
        let mut shadows = Vec::with_capacity(asked.lamps.len());
        for (layer, mut seen) in casting.into_iter().enumerate() {
            seen.sort_by_key(|seen| seen.order);
            shadows.push(self.shadow(device, queue, asked, layer, &seen, cost)?);
        }
        self.settle(device, queue, cost);
        Ok(Gathered {
            groups,
            places: self.places.upload(device, queue, cost),
            shadows,
            moving: self.moving.upload(device, queue, cost),
        })
    }

    fn look(
        &mut self,
        asked: &Asked<'_>,
        group: &Group<'_>,
        casting: &mut [Vec<Seen>],
    ) -> Vec<Seen> {
        let frame = self.frame;
        let mut orders: HashMap<Key, u64> = HashMap::new();
        let mut in_view = Vec::new();
        for chunk in &group.chunks {
            let instance = &asked.scene.instances[chunk.instance];
            let primitive = &instance.mesh.primitives[chunk.primitive];
            let key = Key {
                mesh: Arc::as_ptr(&instance.mesh) as usize,
                primitive: chunk.primitive,
                lines: asked.lines,
            };
            if !self.entries.contains_key(&key) {
                let Some(solid) = Solid::of(primitive) else {
                    continue;
                };
                self.made += 1;
                self.entries.insert(
                    key,
                    Entry {
                        id: self.made,
                        mesh: Arc::downgrade(&instance.mesh),
                        solid,
                        shape: Shape::of(primitive, asked.lines),
                        bytes: Vec::new(),
                        since: frame,
                        last: frame,
                        kept: None,
                        sent: None,
                    },
                );
            }
            let Some(entry) = self.entries.get_mut(&key) else {
                continue;
            };
            if entry.last + 1 < frame {
                entry.since = frame;
            }
            entry.last = frame;
            let model = instance.model();
            let solid = entry.solid.placed(&model);
            let next = orders.len() as u64;
            let seen = |order| Seen {
                order,
                key,
                model,
                instance: chunk.instance,
            };
            if instance.drawn_in.picture() && asked.view.reaches(&solid) {
                in_view.push(seen(*orders.entry(key).or_insert(next)));
            }
            if !instance.drawn_in.shadows() {
                continue;
            }
            for (lamp, casting) in asked.lamps.iter().zip(&mut *casting) {
                if lamp.shines_into_view
                    && lamp.lit.is_none_or(|lit| lit.touches(&solid))
                    && lamp.sight.reaches(&solid)
                {
                    casting.push(seen(entry.id));
                }
            }
        }
        in_view.sort_by_key(|seen| seen.order);
        in_view
    }

    fn shadow(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        asked: &Asked<'_>,
        layer: usize,
        seen: &[Seen],
        cost: &mut FrameCost,
    ) -> Result<Option<Shadow>, String> {
        let lamp = &asked.lamps[layer];
        if !lamp.shines_into_view {
            return Ok(None);
        }
        let stream = &mut self.casters[layer].stream.bytes;
        for seen in seen {
            packed::caster_bytes(stream, &seen.model, &lamp.projection, lamp.location);
        }
        let drawn = &mut self.drawn[layer];
        let same = drawn.map == Some(lamp.map)
            && self.casters[layer].uploaded == self.casters[layer].stream.bytes
            && drawn
                .casters
                .iter()
                .copied()
                .eq(seen.iter().map(|seen| seen.order));
        if same {
            return Ok(None);
        }
        drawn.map = None;
        let mut batches = Vec::new();
        let mut start = 0;
        for run in seen.chunk_by(|one, next| one.order == next.order) {
            let end = start + run.len() as u64 * packed::CASTER_BYTES;
            batches.push(self.batch(device, run, start..end, cost)?);
            start = end;
        }
        let drawn = &mut self.drawn[layer];
        drawn.map = Some(lamp.map);
        drawn.casters.clear();
        drawn.casters.extend(seen.iter().map(|seen| seen.order));
        Ok(Some(Shadow {
            batches,
            places: self.casters[layer].upload(device, queue, cost),
        }))
    }

    fn batch(
        &mut self,
        device: &wgpu::Device,
        run: &[Seen],
        places: Range<u64>,
        cost: &mut FrameCost,
    ) -> Result<Batch, String> {
        let first = &run[0];
        let (home, start) = self.home(device, first.key, cost)?;
        let shape = self.entries[&first.key].shape;
        Ok(Batch {
            home,
            parts: shape.parts(start),
            indices: shape.indices as u32,
            places,
            copies: run.len() as u32,
        })
    }

    fn home(
        &mut self,
        device: &wgpu::Device,
        key: Key,
        cost: &mut FrameCost,
    ) -> Result<(Home, u64), String> {
        let frame = self.frame;
        let largest = device.limits().max_buffer_size;
        let entry = self.entries.get_mut(&key).ok_or("a mesh was lost")?;
        if let Some(kept) = &entry.kept {
            return Ok((Home::Page(kept.page), kept.range.start));
        }
        if let Some((sent, place)) = &entry.sent
            && *sent == frame
        {
            return Ok((Home::Block(place.block), place.range.start));
        }
        let mesh = entry.mesh.upgrade().ok_or("a mesh was dropped")?;
        entry.pack(&mesh, key, cost);
        let bytes = entry.bytes.len() as u64;
        self.moving_bytes += bytes;
        if bytes > largest {
            return Err(format!(
                "the mesh {:?} needs {} MB on the graphics card, and one mesh can have {} MB",
                mesh.name,
                bytes.div_ceil(1 << 20),
                largest >> 20
            ));
        }
        if self.moving_bytes > self.most_moving {
            return Err(format!(
                "its meshes need more than the {} MB on the graphics card that one picture can use",
                self.most_moving >> 20
            ));
        }
        let place = self.moving.push(&entry.bytes);
        let home = (Home::Block(place.block), place.range.start);
        entry.sent = Some((frame, place));
        Ok(home)
    }

    fn settle(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cost: &mut FrameCost) {
        self.settle_after(SETTLED_FRAMES, device, queue, cost);
    }

    pub(super) fn settle_now(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cost: &mut FrameCost,
    ) {
        self.settle_after(0, device, queue, cost);
    }

    fn settle_after(
        &mut self,
        frames: u64,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cost: &mut FrameCost,
    ) {
        for (key, entry) in &mut self.entries {
            let waited = entry.last == self.frame && self.frame - entry.since >= frames;
            if entry.kept.is_some() || !waited {
                continue;
            }
            let Some(mesh) = entry.mesh.upgrade() else {
                continue;
            };
            entry.pack(&mesh, *key, cost);
            entry.kept = self.pages.put(device, queue, &entry.bytes, cost);
            if entry.kept.is_none() {
                self.full = true;
                continue;
            }
            entry.bytes = Vec::new();
        }
    }

    pub(super) fn leave_room(&mut self, device: &wgpu::Device, cost: &mut FrameCost) {
        self.pages
            .leave_room(device, ROOM_AFTER_LOADING_BYTES, cost);
    }

    pub(super) fn page(&self, page: usize) -> &wgpu::Buffer {
        self.pages.buffer(page)
    }
}

impl Entry {
    fn pack(&mut self, mesh: &Mesh, key: Key, cost: &mut FrameCost) {
        if self.bytes.is_empty() {
            self.bytes = packed::mesh_bytes(&mesh.primitives[key.primitive], key.lines);
            cost.chunks_baked += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::Primitive;
    use crate::renderer::{AdapterChoice, Renderer};
    use crate::{MeshInstance, PerspectiveCamera, Rotator, SpotLight};

    const TRIANGLE_BYTES: u64 =
        3 * (packed::POSITION_BYTES + packed::SHADING_BYTES + packed::INDEX_BYTES);

    fn triangle(name: &str) -> Arc<Mesh> {
        Arc::new(Mesh {
            name: name.to_string(),
            primitives: vec![Primitive {
                material: "part".to_string(),
                base_color: [1.0; 4],
                positions: vec![[0.0; 3], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                normals: vec![[1.0, 0.0, 0.0]; 3],
                uvs: vec![[0.0; 2]; 3],
                indices: vec![0, 1, 2],
                colors: Vec::new(),
                normal_map: None,
            }],
        })
    }

    fn many(count: usize) -> Vec<Arc<Mesh>> {
        (0..count).map(|at| triangle(&at.to_string())).collect()
    }

    fn scene(meshes: &[Arc<Mesh>]) -> Scene3 {
        let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
        let mut scene = Scene3::new(camera);
        scene.instances = meshes
            .iter()
            .map(|mesh| MeshInstance::new(mesh.clone(), [100.0, 0.0, 0.0]))
            .collect();
        scene
    }

    fn renderer() -> Renderer {
        Renderer::new(AdapterChoice::from_env().unwrap()).unwrap()
    }

    fn gathered(
        geometry: &mut Geometry,
        renderer: &Renderer,
        scene: &Scene3,
    ) -> Result<(Gathered, FrameCost), String> {
        let mut cost = FrameCost::default();
        let groups = scene.groups();
        let camera = Sight::through(&scene.camera.view_projection(100, 100));
        let lamps: Vec<Lamp> = scene
            .spots
            .iter()
            .map(|spot| lamp(spot, &camera, scene))
            .collect();
        let asked = Asked {
            scene,
            groups: &groups,
            materials: &vec![Material::default(); groups.len()],
            lines: false,
            view: camera,
            lamps: &lamps,
        };
        geometry
            .gather(&renderer.device, &renderer.queue, &asked, &mut cost)
            .map(|gathered| (gathered, cost))
    }

    fn lamp(spot: &SpotLight, camera: &Sight, scene: &Scene3) -> Lamp {
        Lamp::of(
            spot,
            camera,
            Map {
                texture: 1,
                side: 64,
                bias: (0, 0),
            },
            scene,
        )
    }

    fn homes(gathered: &Gathered) -> Vec<Home> {
        gathered.groups.iter().flatten().map(|b| b.home).collect()
    }

    fn kept(geometry: &mut Geometry, renderer: &Renderer, scene: &Scene3) -> (u32, usize) {
        let (gathered, cost) = gathered(geometry, renderer, scene).unwrap();
        let kept = homes(&gathered)
            .iter()
            .filter(|home| matches!(home, Home::Page(_)))
            .count();
        (cost.chunks_baked, kept)
    }

    #[test]
    fn meshes_go_into_as_many_blocks_as_they_need_and_too_many_are_refused() {
        let renderer = renderer();
        let mut geometry = Geometry {
            moving: Blocks::new("test", TRIANGLE_BYTES, 2 * TRIANGLE_BYTES),
            most_moving: 5 * TRIANGLE_BYTES,
            ..Geometry::default()
        };
        let five = scene(&many(5));
        let wanted = [0, 0, 1, 1, 2].map(Home::Block);
        let (first, _) = gathered(&mut geometry, &renderer, &five).unwrap();
        assert_eq!(homes(&first), wanted);
        let six = scene(&many(6));
        let refused = gathered(&mut geometry, &renderer, &six).err().unwrap();
        assert!(refused.contains("graphics card"), "{refused}");
        let (again, _) = gathered(&mut geometry, &renderer, &five).unwrap();
        assert_eq!(homes(&again), wanted);
        assert_eq!(geometry.entries.len(), 5);
    }

    #[test]
    fn a_full_budget_keeps_what_fits_and_makes_room_from_what_left() {
        let renderer = renderer();
        let mut geometry = Geometry {
            pages: Pages::new(TRIANGLE_BYTES, 2 * TRIANGLE_BYTES),
            ..Geometry::default()
        };
        let meshes = many(3);
        let three = scene(&meshes);
        assert_eq!(kept(&mut geometry, &renderer, &three), (3, 0));
        for _ in 0..SETTLED_FRAMES {
            assert_eq!(kept(&mut geometry, &renderer, &three), (0, 0));
        }
        for _ in 0..10 {
            assert_eq!(kept(&mut geometry, &renderer, &three), (0, 2));
        }
        let two = scene(&meshes[1..]);
        for _ in 0..3 {
            kept(&mut geometry, &renderer, &two);
        }
        assert_eq!(kept(&mut geometry, &renderer, &two), (0, 2));
    }

    #[test]
    fn a_mesh_too_large_to_keep_does_not_stop_the_others() {
        let renderer = renderer();
        let mut geometry = Geometry {
            pages: Pages::new(TRIANGLE_BYTES, 3 * TRIANGLE_BYTES),
            ..Geometry::default()
        };
        let mut large = Mesh::clone(&triangle("large"));
        large.primitives[0].indices = [0, 1, 2].repeat(100);
        let mut meshes = many(3);
        meshes.push(Arc::new(large));
        let mixed = scene(&meshes);
        for _ in 0..=SETTLED_FRAMES {
            kept(&mut geometry, &renderer, &mixed);
        }
        assert_eq!(kept(&mut geometry, &renderer, &mixed), (0, 3));
    }

    #[test]
    fn a_mesh_the_game_dropped_gives_its_room_back() {
        let renderer = renderer();
        let mut geometry = Geometry {
            pages: Pages::new(TRIANGLE_BYTES, TRIANGLE_BYTES),
            ..Geometry::default()
        };
        for _ in 0..3 {
            let one = scene(&many(1));
            for _ in 0..=SETTLED_FRAMES {
                kept(&mut geometry, &renderer, &one);
            }
            assert_eq!(kept(&mut geometry, &renderer, &one), (0, 1));
            assert!(!geometry.full);
        }
        assert_eq!(geometry.entries.len(), 1);
    }

    #[test]
    fn a_picture_given_up_half_way_leaves_no_shadow_marked_as_drawn() {
        let renderer = renderer();
        let mut geometry = Geometry {
            most_moving: 2 * TRIANGLE_BYTES,
            ..Geometry::default()
        };
        let meshes = many(3);
        let mut crowded = scene(&meshes);
        for (instance, y) in crowded.instances.iter_mut().zip([0.0, -1_000.0, 1_000.0]) {
            instance.location = [200.0, y, 0.0];
        }
        crowded.camera.rotation.yaw = 45.0;
        crowded.spots = [1_000.0, -1_000.0]
            .map(|y| {
                let mut spot = SpotLight::new([100.0, y, 0.0], Rotator::default());
                spot.attenuation_radius = 5_000.0;
                spot
            })
            .to_vec();
        crowded.instances[0].location = [100.0, 100.0, 0.0];
        assert!(gathered(&mut geometry, &renderer, &crowded).is_err());
        assert_eq!(
            geometry.casters[0].uploaded.len() as u64,
            packed::CASTER_BYTES
        );
        assert!(geometry.drawn.iter().all(|drawn| drawn.map.is_none()));
    }

    #[test]
    fn meshes_settled_while_loading_are_not_packed_when_they_are_first_seen() {
        let renderer = renderer();
        let mut geometry = Geometry::default();
        let mut three = scene(&many(3));
        three.instances[1].location = [-100.0, 0.0, 0.0];
        assert_eq!(kept(&mut geometry, &renderer, &three), (2, 0));
        let mut cost = FrameCost::default();
        geometry.settle_now(&renderer.device, &renderer.queue, &mut cost);
        three.instances[1].location = [100.0, 0.0, 0.0];
        assert_eq!(kept(&mut geometry, &renderer, &three), (0, 3));
    }

    #[test]
    fn a_mesh_shown_many_times_is_stored_once_and_drawn_once() {
        let renderer = renderer();
        let mut geometry = Geometry::default();
        let two = many(2);
        let mixed = scene(&[two[0].clone(), two[1].clone(), two[0].clone()]);
        let (gathered, cost) = gathered(&mut geometry, &renderer, &mixed).unwrap();
        assert_eq!(cost.chunks_baked, 2);
        let batches: Vec<_> = gathered.groups.iter().flatten().collect();
        assert_eq!(batches.iter().map(|b| b.copies).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(batches[0].places, 0..2 * packed::PLACED_BYTES);
        assert_eq!(batches[1].places.start, 2 * packed::PLACED_BYTES);
        assert_eq!(batches[0].indices, 3);
    }

    #[test]
    fn what_the_camera_and_a_lamp_cannot_see_is_not_drawn_and_a_still_shadow_is_kept() {
        let renderer = renderer();
        let mut geometry = Geometry::default();
        let mut scene = scene(&many(3));
        scene.instances[1].location = [-100.0, 0.0, 0.0];
        scene.instances[2].location = [100.0, 500.0, 0.0];
        let mut spot = SpotLight::new([-200.0, 0.0, 0.0], Rotator::default());
        spot.attenuation_radius = 1_000.0;
        scene.spots = vec![spot];
        let counts = |geometry: &mut Geometry, scene: &Scene3| {
            let (gathered, _) = gathered(geometry, &renderer, scene).unwrap();
            let shadow = gathered.shadows[0].as_ref().map(|s| s.batches.len());
            (homes(&gathered).len(), shadow)
        };
        assert_eq!(counts(&mut geometry, &scene), (1, Some(2)));
        assert_eq!(counts(&mut geometry, &scene), (1, None));
        scene.camera.rotation.yaw = 10.0;
        assert_eq!(counts(&mut geometry, &scene), (1, None));
        scene.instances[1].location[2] = 1.0;
        assert_eq!(counts(&mut geometry, &scene), (1, Some(2)));
        scene.spots[0].rotation.yaw = 1.0;
        assert_eq!(counts(&mut geometry, &scene), (1, Some(2)));
        scene.spots[0].rotation.yaw = 180.0;
        assert_eq!(counts(&mut geometry, &scene), (1, None));
        scene.spots[0].rotation.yaw = 1.0;
        assert_eq!(counts(&mut geometry, &scene), (1, None));
        scene.instances.truncate(1);
        assert_eq!(counts(&mut geometry, &scene), (1, Some(1)));
    }
}
