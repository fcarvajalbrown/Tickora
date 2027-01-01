use std::collections::HashMap;
use std::f64::consts::TAU;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_objects::{Objects, tracks_of};
use tickora_project::{Hundredths, Object, ObjectId, TROLLEY, Value};
use tickora_render::math::Vec3;
use tickora_render::mesh::vertex_tangents;
use tickora_render::{Mesh, MeshInstance, NormalMap, Primitive, Rotator};

use crate::outlines::small;
use crate::ray::{along, dot};
use crate::shapes::{Worn, material, worn};
use crate::view::Source;

const PICTURE_CM: f64 = 60.0;
const ROUND: usize = 8;
const ROUND_LINK: usize = 5;
const PARTS_OF_A_LINK: usize = 10;
const MOST_LINKS: f64 = 400.0;
const LINK_LONG: f64 = 1.7;
const LINK_THICK: f64 = 0.16;
const LINKS_APART: f64 = 1.32;
const MOST_MADE: usize = 1_000;
const IRON: [f32; 4] = [0.06, 0.055, 0.05, 1.0];
const RUST: [f32; 4] = [0.12, 0.07, 0.045, 1.0];
const TIMBER: [f32; 4] = [0.22, 0.15, 0.09, 1.0];
const PAINT: [f32; 4] = [0.045, 0.05, 0.045, 1.0];
const RAIL_HIGH: f64 = 6.0;
const RAIL_WIDE: f64 = 5.0;
const SLEEPERS_APART: f64 = 65.0;
const SLEEPER: Vec3 = [8.0, 22.0, 2.5];
const AXLES_AT: f64 = 0.3;
const WALL: f64 = 5.0;

#[derive(Clone, PartialEq)]
struct Look {
    worn: Worn,
    color: [f32; 4],
}

#[derive(Clone, PartialEq)]
struct Key {
    looks: Vec<Look>,
    numbers: Vec<u64>,
}

type Made = HashMap<String, (Key, Arc<Mesh>)>;

static MADE: LazyLock<Mutex<Made>> = LazyLock::new(Mutex::default);

fn number(object: &Object, source: Source, name: &str) -> f64 {
    match object.get(source.kinds, name) {
        Some(Value::Fixed(number)) => number.to_f64(),
        _ => 0.0,
    }
}

fn text<'a>(object: &'a Object, source: Source<'a>, name: &str) -> &'a str {
    match object.get(source.kinds, name) {
        Some(Value::Text(text)) => text,
        _ => "",
    }
}

fn look(object: &Object, source: Source, setting: &str, color: [f32; 4]) -> Look {
    let material = material(object, source, setting).ok().flatten();
    let color = if material.is_some() { [1.0; 4] } else { color };
    let worn = worn(material, source.assets);
    Look { worn, color }
}

fn bare(source: Source, color: [f32; 4]) -> Look {
    let worn = worn(None, source.assets);
    Look { worn, color }
}

fn kept(name: String, key: Key, make: impl FnOnce() -> Mesh) -> Arc<Mesh> {
    let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, mesh)) = made.get(&name).filter(|(known, _)| *known == key) {
        return mesh.clone();
    }
    if made.len() >= MOST_MADE {
        made.clear();
    }
    let mesh = Arc::new(make());
    made.insert(name, (key, mesh.clone()));
    mesh
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn minus(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|axis| a[axis] - b[axis])
}

fn unit(a: Vec3) -> Vec3 {
    let long = dot(a, a).sqrt();
    if long < 1e-9 {
        [0.0, 0.0, 1.0]
    } else {
        a.map(|part| part / long)
    }
}

fn beside(way: Vec3) -> Vec3 {
    let other = if way[2].abs() > 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    unit(cross(other, way))
}

struct Maker {
    part: Primitive,
    look: Look,
}

impl Maker {
    fn new(look: &Look) -> Maker {
        Maker {
            part: Primitive {
                material: look.worn.material.clone(),
                base_color: look.color,
                positions: Vec::new(),
                normals: Vec::new(),
                uvs: Vec::new(),
                colors: Vec::new(),
                indices: Vec::new(),
                normal_map: None,
            },
            look: look.clone(),
        }
    }

    fn corner(&mut self, at: Vec3, normal: Vec3, uv: [f64; 2]) -> u32 {
        self.part.positions.push(small(at));
        self.part.normals.push(small(normal));
        self.part.uvs.push(uv.map(|part| part as f32));
        self.part.positions.len() as u32 - 1
    }

    fn face(&mut self, middle: Vec3, normal: Vec3, across: Vec3, [wide, high]: [f64; 2]) {
        let up = cross(normal, across);
        let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[x, y]| {
            let at = along(along(middle, across, x * wide), up, y * high);
            let uv = [x * wide / PICTURE_CM, y * high / PICTURE_CM];
            self.corner(at, normal, uv)
        });
        let [a, b, c, d] = corners;
        self.part.indices.extend([a, b, c, a, c, d]);
    }

    fn block(&mut self, middle: Vec3, axes: [Vec3; 3], half: Vec3) {
        for axis in 0..3 {
            let (one, two) = ((axis + 1) % 3, (axis + 2) % 3);
            for side in [1.0, -1.0] {
                let normal = axes[axis].map(|part| part * side);
                let at = along(middle, normal, half[axis]);
                self.face(at, normal, axes[one], [half[one], half[two]]);
            }
        }
    }

    fn tube(&mut self, points: &[Vec3], radius: f64, round: usize, is_ring: bool) {
        let count = points.len();
        let way_at = |index: usize| {
            let (before, after) = if is_ring {
                ((index + count - 1) % count, (index + 1) % count)
            } else {
                (index.saturating_sub(1), (index + 1).min(count - 1))
            };
            unit(minus(points[after], points[before]))
        };
        let mut side = beside(way_at(0));
        let mut far = 0.0;
        let first = self.part.positions.len() as u32;
        let rings = if is_ring { count + 1 } else { count };
        for ring in 0..rings {
            let index = ring % count;
            let way = way_at(index);
            side = unit(along(side, way, -dot(side, way)));
            let other = cross(way, side);
            if ring > 0 {
                let step = minus(points[index], points[ring - 1]);
                far += dot(step, step).sqrt();
            }
            for part in 0..=round {
                let turn = part as f64 / round as f64;
                let (sin, cos) = (turn * TAU).sin_cos();
                let normal = along(side.map(|it| it * cos), other, sin);
                let at = along(points[index], normal, radius);
                let around = turn * (radius * TAU / PICTURE_CM).max(0.25);
                self.corner(at, normal, [around, far / PICTURE_CM]);
            }
        }
        let wide = round as u32 + 1;
        for ring in 0..rings as u32 - 1 {
            for part in 0..round as u32 {
                let a = first + ring * wide + part;
                let [b, c, d] = [a + 1, a + wide + 1, a + wide];
                self.part.indices.extend([a, b, c, a, c, d]);
            }
        }
    }

    fn done(mut self) -> Primitive {
        let part = &mut self.part;
        part.normal_map = self.look.worn.bumps.as_ref().map(|image| NormalMap {
            image: image.clone(),
            scale: 1.0,
            tangents: vertex_tangents(&part.positions, &part.normals, &part.uvs, &part.indices),
        });
        self.part
    }
}

fn mesh_of(name: &str, makers: Vec<Maker>) -> Mesh {
    Mesh {
        name: name.to_string(),
        primitives: makers.into_iter().map(Maker::done).collect(),
    }
}

fn far(at: Location) -> Vec3 {
    [at.x, at.y, at.z].map(Fx::to_f64)
}

fn links(maker: &mut Maker, points: &[Vec3], wide: f64, first: &mut usize) {
    let parts = points.windows(2);
    let long: f64 = parts
        .map(|two| dot(minus(two[1], two[0]), minus(two[1], two[0])).sqrt())
        .sum();
    let apart = (wide * LINKS_APART).max(long / MOST_LINKS);
    let mut next = apart / 2.0;
    let mut before = 0.0;
    for two in points.windows(2) {
        let step = minus(two[1], two[0]);
        let far = dot(step, step).sqrt();
        let way = unit(step);
        let (one, other) = (beside(way), cross(way, beside(way)));
        while next <= before + far {
            let middle = along(two[0], way, next - before);
            let side = if first.is_multiple_of(2) { one } else { other };
            let half = wide / 2.0 - wide * LINK_THICK;
            let straight = (apart / LINKS_APART * LINK_LONG) / 2.0 - wide / 2.0;
            let ring: Vec<Vec3> = (0..PARTS_OF_A_LINK)
                .map(|part| {
                    let turn = (part as f64 + 0.5) / PARTS_OF_A_LINK as f64 * TAU;
                    let (sin, cos) = turn.sin_cos();
                    let ahead = half * sin + straight * sin.signum();
                    along(along(middle, way, ahead), side, half * cos)
                })
                .collect();
            maker.tube(&ring, wide * LINK_THICK, ROUND_LINK, true);
            *first += 1;
            next += apart;
        }
        before += far;
    }
}

fn rope_mesh(look: &Look, pieces: &[Vec<Vec3>], thick: f64, is_chain: bool) -> Mesh {
    let mut maker = Maker::new(look);
    let mut first = 0;
    for points in pieces {
        if is_chain {
            links(&mut maker, points, thick, &mut first);
        } else {
            maker.tube(points, thick / 2.0, ROUND, false);
        }
    }
    mesh_of("rope", vec![maker])
}

fn track_mesh(looks: [&Look; 2], points: &[Vec3], gauge: f64) -> Mesh {
    let [mut rails, mut sleepers] = looks.map(Maker::new);
    let up = [0.0, 0.0, 1.0];
    let aside_of = |way: Vec3| unit([-way[1], way[0], 0.0]);
    let ways: Vec<Vec3> = points
        .windows(2)
        .map(|two| unit(minus(two[1], two[0])))
        .collect();
    let aside_at = |index: usize| {
        let before = ways[index.saturating_sub(1)];
        let after = ways[index.min(ways.len() - 1)];
        aside_of(std::array::from_fn(|axis| before[axis] + after[axis]))
    };
    let (mut next, mut before) = (SLEEPERS_APART / 2.0, 0.0);
    for (index, two) in points.windows(2).enumerate() {
        let way = ways[index];
        let step = minus(two[1], two[0]);
        let long = dot(step, step).sqrt();
        let sides = [aside_at(index), aside_at(index + 1)];
        for side in [1.0, -1.0] {
            let middle = side * (gauge + RAIL_WIDE) / 2.0;
            let from = along(two[0], sides[0], middle);
            let to = along(two[1], sides[1], middle);
            let run = minus(to, from);
            let ahead = unit(run);
            let right = aside_of(ahead);
            let above = unit(cross(ahead, right));
            let half = dot(run, run).sqrt() / 2.0;
            let at = along(along(from, ahead, half), above, RAIL_HIGH / 2.0);
            let size = [half + 0.4, RAIL_WIDE / 2.0, RAIL_HIGH / 2.0];
            rails.block(at, [ahead, right, above], size);
        }
        while next <= before + long {
            let right = aside_of(way);
            let above = unit(cross(way, right));
            let at = along(along(two[0], way, next - before), up, SLEEPER[2] - 1.5);
            let half = [SLEEPER[0], gauge / 2.0 + SLEEPER[1], SLEEPER[2]];
            sleepers.block(at, [way, right, above], half);
            next += SLEEPERS_APART;
        }
        before += long;
    }
    mesh_of("track", vec![rails, sleepers])
}

const STRAIGHT: [Vec3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn wheels(maker: &mut Maker, ahead: f64, aside: f64, radius: f64, thick: f64) {
    for (x, y) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let hub = [ahead * x, aside * y, radius];
        let ends = [-thick / 2.0, thick / 2.0].map(|out| along(hub, STRAIGHT[1], out));
        maker.tube(&ends, radius, 2 * ROUND, false);
        for (end, side) in ends.into_iter().zip([-1.0, 1.0]) {
            let normal = [0.0, side, 0.0];
            let middle = maker.corner(end, normal, [0.5, 0.5]);
            let rim: Vec<u32> = (0..=2 * ROUND)
                .map(|part| {
                    let (sin, cos) = (part as f64 / (2 * ROUND) as f64 * TAU).sin_cos();
                    let at = [end[0] + radius * cos, end[1], end[2] + radius * sin];
                    maker.corner(at, normal, [0.5 + cos / 2.0, 0.5 + sin / 2.0])
                })
                .collect();
            for two in rim.windows(2) {
                let (one, other) = if side > 0.0 {
                    (two[1], two[0])
                } else {
                    (two[0], two[1])
                };
                maker.part.indices.extend([middle, one, other]);
            }
        }
    }
    for x in [ahead, -ahead] {
        let axle = [[x, -aside, radius], [x, aside, radius]];
        maker.tube(&axle, 2.0, ROUND, false);
    }
}

fn size(object: &Object, source: Source) -> Vec3 {
    match object.get(source.kinds, "size") {
        Some(Value::Vector(size)) => size.map(Hundredths::to_f64),
        _ => [100.0; 3],
    }
}

fn cart_mesh(object: &Object, source: Source, gauge: f64) -> Mesh {
    let [long, wide, high] = size(object, source);
    let mut body = Maker::new(&look(object, source, "material", PAINT));
    let mut iron = Maker::new(&bare(source, IRON));
    let clear = (high / 3.0).min(14.0);
    let half = [long / 2.0, wide / 2.0];
    if text(object, source, "shape") == "flat" {
        let tall = (high - clear) / 2.0;
        let at = [0.0, 0.0, clear + tall];
        body.block(at, STRAIGHT, [half[0], half[1], tall]);
    } else {
        let thin = WALL / 2.0;
        let tall = (high - clear) / 2.0;
        let bed = [0.0, 0.0, clear + thin];
        body.block(bed, STRAIGHT, [half[0], half[1], thin]);
        for side in [1.0, -1.0] {
            let ahead = [(half[0] - thin) * side, 0.0, clear + tall];
            body.block(ahead, STRAIGHT, [thin, half[1], tall]);
            let aside = [0.0, (half[1] - thin) * side, clear + tall];
            body.block(aside, STRAIGHT, [half[0] - WALL, thin, tall]);
            let rim = [0.0, (half[1] + 0.5) * side, high - 3.0];
            iron.block(rim, STRAIGHT, [half[0] + 1.0, 1.5, 3.0]);
        }
    }
    for side in [1.0, -1.0] {
        let buffer = [(half[0] + 2.0) * side, 0.0, clear + 5.0];
        iron.block(buffer, STRAIGHT, [3.0, half[1] * 0.5, 4.0]);
    }
    let apart = ((gauge + RAIL_WIDE) / 2.0).min(half[1]);
    wheels(&mut iron, long * AXLES_AT, apart, clear * 0.9, 5.0);
    mesh_of("cart", vec![body, iron])
}

fn trolley_mesh(object: &Object, source: Source) -> Mesh {
    let [long, wide, high] = size(object, source);
    let deck = number(object, source, "deck_height");
    let wheel = number(object, source, "wheel_size") / 2.0;
    let half = [long / 2.0, wide / 2.0];
    let thick = 5.0_f64.min(deck / 2.0);
    let wheel = wheel.min((deck - thick).max(1.0));
    let mut body = Maker::new(&look(object, source, "material", TIMBER));
    let at = [0.0, 0.0, deck - thick / 2.0];
    body.block(at, STRAIGHT, [half[0], half[1], thick / 2.0]);
    let mut iron = Maker::new(&bare(source, IRON));
    if high - deck > 8.0 {
        let back = 2.0 - half[0];
        let corner = |side: f64, z: f64| [back, (half[1] - 2.0) * side, z];
        let low = deck - thick;
        let bow = [
            corner(1.0, low),
            corner(1.0, high - 6.0),
            [back, half[1] - 6.0, high - 2.0],
            [back, 6.0 - half[1], high - 2.0],
            corner(-1.0, high - 6.0),
            corner(-1.0, low),
        ];
        iron.tube(&bow, 1.8, ROUND, false);
    }
    wheels(&mut iron, half[0] * 0.7, half[1] - wheel / 2.0, wheel, 4.0);
    mesh_of("trolley", vec![body, iron])
}

fn bits(numbers: impl IntoIterator<Item = f64>) -> Vec<u64> {
    numbers.into_iter().map(f64::to_bits).collect()
}

fn gauge_near(source: Source, at: Vec3) -> f64 {
    let rails = source.level.objects();
    let rails = rails.filter(|it| it.base_kind(source.kinds) == tickora_project::RAIL);
    let away = |rail: &&Object| {
        let way = minus(crate::objects::place(rail), at);
        dot(way, way)
    };
    let nearest = rails.min_by(|one, other| away(one).total_cmp(&away(other)));
    nearest.map_or(60.0, |rail| number(rail, source, "gauge"))
}

pub(crate) fn tracks(source: Source) -> Vec<(ObjectId, MeshInstance)> {
    let tracks = tracks_of(source.level, source.kinds)
        .into_iter()
        .enumerate();
    let drawn = tracks.filter_map(|(index, track)| {
        let id = ObjectId::new(&track.id).ok()?;
        let object = source.level.object(&id)?;
        if source.hidden.contains(&id) {
            return None;
        }
        let rails = look(object, source, "rail_material", RUST);
        let sleepers = look(object, source, "sleeper_material", TIMBER);
        let gauge = number(object, source, "gauge");
        let from = far(*track.points.first()?);
        let points: Vec<Vec3> = track
            .points
            .iter()
            .map(|at| minus(far(*at), from))
            .collect();
        let key = Key {
            looks: vec![rails.clone(), sleepers.clone()],
            numbers: bits(points.iter().flatten().copied().chain([gauge])),
        };
        let name = format!("{} {index}", track.id);
        let mesh = kept(name, key, || {
            track_mesh([&rails, &sleepers], &points, gauge)
        });
        Some((id, MeshInstance::new(mesh, from)))
    });
    drawn.collect()
}

pub fn rigging(source: Source, objects: &Objects, world: &World) -> Vec<(ObjectId, MeshInstance)> {
    let mut drawn = Vec::new();
    for rope in objects.ropes(world) {
        let Some((id, object)) = known(source, &rope.id) else {
            continue;
        };
        let is_chain = text(object, source, "look") == "chain";
        let color = match object.get(source.kinds, "color") {
            Some(Value::Color(_)) if is_chain => IRON,
            Some(Value::Color([r, g, b])) => [*r as f32, *g as f32, *b as f32, 1.0],
            _ => IRON,
        };
        let look = look(object, source, "material", color);
        let thick = number(object, source, "thickness");
        let Some(first) = rope.pieces.iter().flatten().next().map(|at| far(*at)) else {
            continue;
        };
        let pieces: Vec<Vec<Vec3>> = rope
            .pieces
            .iter()
            .map(|piece| piece.iter().map(|at| minus(far(*at), first)).collect())
            .collect();
        let places = pieces.iter().flatten().flatten().copied();
        let counts = pieces.iter().map(|piece| piece.len() as f64);
        let more = [thick, f64::from(u8::from(is_chain))];
        let key = Key {
            looks: vec![look.clone()],
            numbers: bits(places.chain(counts).chain(more)),
        };
        let mesh = kept(rope.id, key, || rope_mesh(&look, &pieces, thick, is_chain));
        drawn.push((id, MeshInstance::new(mesh, first)));
    }
    for cart in objects.carts(world) {
        let Some((id, object)) = known(source, &cart.id) else {
            continue;
        };
        let is_trolley = object.base_kind(source.kinds) == TROLLEY;
        let gauge = gauge_near(source, crate::objects::place(object));
        let deck = number(object, source, "deck_height");
        let wheel = number(object, source, "wheel_size");
        let is_flat = text(object, source, "shape") == "flat";
        let more = [gauge, deck, wheel, f64::from(u8::from(is_flat))];
        let key = Key {
            looks: vec![look(object, source, "material", PAINT)],
            numbers: bits(size(object, source).into_iter().chain(more)),
        };
        let mesh = kept(cart.id, key, || {
            if is_trolley {
                trolley_mesh(object, source)
            } else {
                cart_mesh(object, source, gauge)
            }
        });
        let mut instance = MeshInstance::new(mesh, far(cart.at));
        let [pitch, yaw, roll] = cart.turn.map(Fx::to_f64);
        instance.rotation = Rotator::new(pitch, yaw, roll);
        drawn.push((id, instance));
    }
    drawn
}

fn known<'a>(source: Source<'a>, id: &str) -> Option<(ObjectId, &'a Object)> {
    let id = ObjectId::new(id).ok()?;
    let object = source.level.object(&id)?;
    (!source.hidden.contains(&id)).then_some((id, object))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tickora_assets::AssetSet;

    fn plain() -> Look {
        Look {
            worn: worn(None, &AssetSet::default()),
            color: IRON,
        }
    }

    fn faces_outward(mesh: &Mesh) -> bool {
        mesh.primitives.iter().all(|part| {
            part.indices.chunks_exact(3).all(|corners| {
                let [a, b, c] = [0, 1, 2].map(|k| {
                    let at = part.positions[corners[k] as usize];
                    at.map(f64::from)
                });
                let normal = part.normals[corners[0] as usize].map(f64::from);
                dot(cross(minus(b, a), minus(c, a)), normal) >= -1e-3
            })
        })
    }

    #[test]
    fn ropes_chains_and_tracks_are_whole_and_face_outward() {
        let hanging = [vec![[0.0; 3], [5.0, 0.0, -100.0], [0.0, 0.0, -200.0]]];
        let rope = rope_mesh(&plain(), &hanging, 3.0, false);
        assert_eq!(rope.triangle_count(), 2 * 2 * ROUND);
        let chain = rope_mesh(&plain(), &hanging, 4.0, true);
        let of_a_link = 2 * PARTS_OF_A_LINK * ROUND_LINK;
        let links = chain.triangle_count() / of_a_link;
        assert!((36..=39).contains(&links), "{links}");
        let track = [[0.0; 3], [200.0, 0.0, 0.0], [380.0, 60.0, 20.0]];
        let track = track_mesh([&plain(), &plain()], &track, 60.0);
        assert!(faces_outward(&rope) && faces_outward(&track));
        assert!(faces_outward(&chain));
        let (low, high) = track.bounds().unwrap();
        assert!(low[1] < -50.0 && high[2] > 20.0, "{low:?} {high:?}");
    }
}
