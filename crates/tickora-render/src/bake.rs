use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use tickora_core::hash::StateHasher;

use crate::ambient::{COEFFICIENTS, COVERAGE_GAIN, Hemisphere, Irradiance, ProbeBox, basis};
use crate::camera::Rotator;
use crate::image::Image;
use crate::light::SpotShape;
use crate::math::Vec3;
use crate::mesh::Primitive;
use crate::portable::{power, sin_cos_degrees};
use crate::probes::{ProbeField, ProbeSet};
use crate::scene3::{PointLight, Scene3, SpotLight};
use crate::surface::{Drawn, LAYERS, layer_name, layer_weights};
use crate::tone::CONTENT_GAMMA;

pub const MIN_RAYS: u32 = 64;
pub const MAX_RAYS: u32 = 65_536;
pub const MAX_PASSES: u32 = 16;
pub const MAX_ALBEDO: f64 = 0.95;
pub const BAKER_VERSION: u32 = 2;

const GOLDEN_TURN: f64 = 0.618_033_988_749_894_9;
const LEAF_TRIANGLES: usize = 4;
const EDGE_TOLERANCE: f64 = 1e-9;
const LIFT_CM: f64 = 0.1;
const BURIED_SHARE: f64 = 0.25;
const PROJECTION: [f64; COEFFICIENTS] = [1.0, 2.0, 2.0, 2.0, 3.75, 3.75, 0.3125, 3.75, 0.9375];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bake {
    pub rays: u32,
    pub passes: u32,
    pub threads: usize,
}

impl Default for Bake {
    fn default() -> Self {
        Bake {
            rays: 1_024,
            passes: 3,
            threads: std::thread::available_parallelism().map_or(1, usize::from),
        }
    }
}

impl Bake {
    fn check(&self) -> Result<(), String> {
        if !(MIN_RAYS..=MAX_RAYS).contains(&self.rays) {
            return Err(format!("bake rays must be from {MIN_RAYS} to {MAX_RAYS}"));
        }
        if !(1..=MAX_PASSES).contains(&self.passes) {
            return Err(format!("bake passes must be from 1 to {MAX_PASSES}"));
        }
        if self.threads == 0 {
            return Err("bake threads must be at least 1".to_string());
        }
        Ok(())
    }
}

const RAYS_BETWEEN_LOOKS: usize = 64;

#[derive(Debug, Default)]
pub struct Progress {
    done: AtomicUsize,
    all: AtomicUsize,
    stopped: AtomicBool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Refused(String),
    Buried { probe: usize, reason: String },
    Stopped,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::Refused(reason) | Fault::Buried { reason, .. } => f.write_str(reason),
            Fault::Stopped => f.write_str("the bake was stopped"),
        }
    }
}

impl From<String> for Fault {
    fn from(reason: String) -> Self {
        Fault::Refused(reason)
    }
}

impl Progress {
    pub fn share(&self) -> f32 {
        let all = self.all.load(Ordering::Relaxed);
        let done = self.done.load(Ordering::Relaxed);
        if all == 0 {
            return 0.0;
        }
        (done as f32 / all as f32).min(1.0)
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    fn expect(&self, rays: usize) {
        self.all.store(rays, Ordering::Relaxed);
    }

    fn went_on(&self, rays: usize) -> Result<(), Fault> {
        self.done.fetch_add(rays, Ordering::Relaxed);
        if self.stopped.load(Ordering::Relaxed) {
            return Err(Fault::Stopped);
        }
        Ok(())
    }
}

fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scaled(a: Vec3, by: f64) -> Vec3 {
    a.map(|v| v * by)
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: Vec3) -> Option<Vec3> {
    let length = dot(a, a).sqrt();
    (length > 0.0).then(|| a.map(|v| v / length))
}

struct Triangle {
    corner: Vec3,
    edges: [Vec3; 2],
    normals: [Vec3; 3],
    face: Vec3,
    albedo: [f64; 3],
}

impl Triangle {
    fn corners(&self) -> [Vec3; 3] {
        [
            self.corner,
            add(self.corner, self.edges[0]),
            add(self.corner, self.edges[1]),
        ]
    }

    fn centre(&self) -> Vec3 {
        let third = scaled(add(self.edges[0], self.edges[1]), 1.0 / 3.0);
        add(self.corner, third)
    }

    fn meet(&self, origin: Vec3, direction: Vec3) -> Option<(f64, [f64; 2])> {
        let across = cross(direction, self.edges[1]);
        let determinant = dot(self.edges[0], across);
        if determinant == 0.0 {
            return None;
        }
        let away = sub(origin, self.corner);
        let u = dot(away, across) / determinant;
        if !(-EDGE_TOLERANCE..=1.0 + EDGE_TOLERANCE).contains(&u) {
            return None;
        }
        let along = cross(away, self.edges[0]);
        let v = dot(direction, along) / determinant;
        if v < -EDGE_TOLERANCE || u + v > 1.0 + EDGE_TOLERANCE {
            return None;
        }
        let distance = dot(self.edges[1], along) / determinant;
        (distance > 0.0).then_some((distance, [u, v]))
    }

    fn normal(&self, [u, v]: [f64; 2]) -> Vec3 {
        let [a, b, c] = self.normals;
        let mixed = add(add(scaled(a, 1.0 - u - v), scaled(b, u)), scaled(c, v));
        unit(mixed).unwrap_or(self.face)
    }
}

fn mean_albedo(image: &Image) -> [f64; 3] {
    let mut counts = [[0_u32; 256]; 3];
    for texel in image.pixels.chunks_exact(4) {
        for (channel, count) in counts.iter_mut().enumerate() {
            count[usize::from(texel[channel])] += 1;
        }
    }
    let texels = f64::from(image.width) * f64::from(image.height);
    counts.map(|channel| {
        let sum: f64 = (0..256)
            .zip(channel)
            .map(|(byte, count)| power(f64::from(byte) / 255.0, CONTENT_GAMMA) * f64::from(count))
            .sum();
        sum / texels
    })
}

struct LayerAlbedos {
    each: [[f64; 3]; LAYERS],
    smoothness: f32,
}

fn layer_albedos(
    scene: &Scene3,
    means: &BTreeMap<&str, [f64; 3]>,
    material: &str,
) -> Option<LayerAlbedos> {
    let mixing = scene.material(material);
    (mixing.drawn == Drawn::Layers).then(|| LayerAlbedos {
        each: std::array::from_fn(|at| {
            let name = layer_name(material, at);
            let mean = means.get(name.as_str()).copied().unwrap_or([1.0; 3]);
            let tint = scene.material(&name).color;
            [0, 1, 2].map(|channel| mean[channel] * f64::from(tint[channel]))
        }),
        smoothness: mixing.smoothness,
    })
}

impl LayerAlbedos {
    fn mixed(&self, [red, green, blue, shade]: [f64; 4], color: [f32; 4]) -> [f64; 3] {
        let weights = layer_weights([red, green, blue], self.smoothness);
        [0, 1, 2].map(|channel| {
            let mixed: f64 = weights
                .iter()
                .zip(&self.each)
                .map(|(weight, albedo)| weight * albedo[channel])
                .sum();
            (mixed * shade * f64::from(color[channel])).clamp(0.0, MAX_ALBEDO)
        })
    }
}

fn mean_paint(part: &Primitive, corners: [usize; 3]) -> [f64; 4] {
    let paints = corners.map(|corner| part.color_at(corner));
    [0, 1, 2, 3].map(|at| {
        let sum: f64 = paints.iter().map(|paint| f64::from(paint[at])).sum();
        sum / 3.0 / 255.0
    })
}

fn triangles(scene: &Scene3) -> Vec<Triangle> {
    let means: BTreeMap<&str, [f64; 3]> = scene
        .textures
        .iter()
        .map(|(name, image)| (name.as_str(), mean_albedo(image)))
        .collect();
    let mut found = Vec::new();
    for instance in &scene.instances {
        let rows = instance.model_with(sin_cos_degrees).rows();
        let turn =
            |v: Vec3| [0, 1, 2].map(|row| dot([rows[row][0], rows[row][1], rows[row][2]], v));
        let place = |v: Vec3| add(turn(v), instance.location);
        for part in &instance.mesh.primitives {
            let mean = means
                .get(part.material.as_str())
                .copied()
                .unwrap_or([1.0; 3]);
            let color = instance.color.unwrap_or(part.base_color);
            let material = scene.material(&part.material);
            if material.drawn == Drawn::Glass {
                continue;
            }
            let unpainted = [0, 1, 2].map(|channel| {
                mean[channel] * f64::from(color[channel]) * f64::from(material.color[channel])
            });
            let layers = layer_albedos(scene, &means, &part.material);
            for corners in part.indices.chunks_exact(3) {
                let corners = [0, 1, 2].map(|at| corners[at] as usize);
                let albedo = match (&layers, part.is_painted()) {
                    (None, false) => unpainted.map(|value| value.clamp(0.0, MAX_ALBEDO)),
                    (None, true) => {
                        let share = f64::from(material.paint);
                        let paint = mean_paint(part, corners);
                        [0, 1, 2].map(|at| {
                            let seen = 1.0 + share * (paint[at] - 1.0);
                            (unpainted[at] * seen).clamp(0.0, MAX_ALBEDO)
                        })
                    }
                    (Some(layers), _) => layers.mixed(mean_paint(part, corners), color),
                };
                let [a, b, c] = corners.map(|at| place(part.positions[at].map(f64::from)));
                let normals = corners.map(|at| {
                    let turned = turn(part.normals[at].map(f64::from));
                    unit(turned).unwrap_or(turned)
                });
                let edges = [sub(b, a), sub(c, a)];
                let Some(wound) = unit(cross(edges[0], edges[1])) else {
                    continue;
                };
                let facing = dot(wound, add(add(normals[0], normals[1]), normals[2]));
                found.push(Triangle {
                    corner: a,
                    edges,
                    normals,
                    face: if facing < 0.0 {
                        scaled(wound, -1.0)
                    } else {
                        wound
                    },
                    albedo,
                });
            }
        }
    }
    found
}

enum Below {
    Triangles(Range<usize>),
    Nodes(usize, usize),
}

struct Node {
    low: Vec3,
    high: Vec3,
    below: Below,
}

struct Tree {
    triangles: Vec<Triangle>,
    order: Vec<usize>,
    nodes: Vec<Node>,
}

struct Hit {
    triangle: usize,
    distance: f64,
    across: [f64; 2],
}

struct Ray {
    origin: Vec3,
    direction: Vec3,
    inverse: Vec3,
}

impl Ray {
    fn new(origin: Vec3, direction: Vec3) -> Self {
        Ray {
            origin,
            direction,
            inverse: direction.map(f64::recip),
        }
    }

    fn enters(&self, node: &Node, limit: f64) -> Option<f64> {
        let (mut from, mut to) = (0.0_f64, limit);
        for axis in 0..3 {
            let a = (node.low[axis] - self.origin[axis]) * self.inverse[axis];
            let b = (node.high[axis] - self.origin[axis]) * self.inverse[axis];
            from = from.max(a.min(b));
            to = to.min(a.max(b));
        }
        (from <= to).then_some(from)
    }
}

impl Tree {
    fn new(triangles: Vec<Triangle>) -> Self {
        let mut tree = Tree {
            order: (0..triangles.len()).collect(),
            triangles,
            nodes: Vec::new(),
        };
        if !tree.triangles.is_empty() {
            let centres: Vec<Vec3> = tree.triangles.iter().map(Triangle::centre).collect();
            tree.split(&centres, 0..centres.len());
        }
        tree
    }

    fn split(&mut self, centres: &[Vec3], range: Range<usize>) -> usize {
        let mut low = [f64::INFINITY; 3];
        let mut high = [f64::NEG_INFINITY; 3];
        for &index in &self.order[range.clone()] {
            for corner in self.triangles[index].corners() {
                for axis in 0..3 {
                    low[axis] = low[axis].min(corner[axis]);
                    high[axis] = high[axis].max(corner[axis]);
                }
            }
        }
        let grown = 1e-6 * (1.0 + sub(high, low).into_iter().fold(0.0, f64::max));
        let node = self.nodes.len();
        self.nodes.push(Node {
            low: low.map(|v| v - grown),
            high: high.map(|v| v + grown),
            below: Below::Triangles(range.clone()),
        });
        if range.len() > LEAF_TRIANGLES {
            let size = sub(high, low);
            let longest = (0..3).fold(
                0,
                |best, axis| if size[axis] > size[best] { axis } else { best },
            );
            self.order[range.clone()].sort_by(|&a, &b| {
                centres[a][longest]
                    .total_cmp(&centres[b][longest])
                    .then(a.cmp(&b))
            });
            let middle = range.start + range.len() / 2;
            let left = self.split(centres, range.start..middle);
            let right = self.split(centres, middle..range.end);
            self.nodes[node].below = Below::Nodes(left, right);
        }
        node
    }

    fn nearest(&self, ray: &Ray, limit: f64) -> Option<Hit> {
        self.search(ray, limit, false)
    }

    fn blocked(&self, ray: &Ray, limit: f64) -> bool {
        self.search(ray, limit, true).is_some()
    }

    fn search(&self, ray: &Ray, limit: f64, any: bool) -> Option<Hit> {
        let mut best: Option<Hit> = None;
        let mut limit = limit;
        let mut waiting = Vec::with_capacity(64);
        if let Some(root) = self.nodes.first() {
            waiting.extend(ray.enters(root, limit).map(|from| (from, 0)));
        }
        while let Some((from, node)) = waiting.pop() {
            if from > limit {
                continue;
            }
            match &self.nodes[node].below {
                Below::Triangles(range) => {
                    for &triangle in &self.order[range.clone()] {
                        let met = self.triangles[triangle].meet(ray.origin, ray.direction);
                        if let Some((distance, across)) = met
                            && distance < limit
                        {
                            limit = distance;
                            best = Some(Hit {
                                triangle,
                                distance,
                                across,
                            });
                            if any {
                                return best;
                            }
                        }
                    }
                }
                Below::Nodes(left, right) => {
                    let near = |node: usize| {
                        ray.enters(&self.nodes[node], limit)
                            .map(|from| (from, node))
                    };
                    match (near(*left), near(*right)) {
                        (Some(a), Some(b)) if a.0 <= b.0 => waiting.extend([b, a]),
                        (a, b) => waiting.extend(a.into_iter().chain(b)),
                    }
                }
            }
        }
        best
    }
}

struct Source {
    location: Vec3,
    light: [f64; 3],
    radius: f64,
    falloff_pow: f64,
    cone: Option<Cone>,
}

struct Cone {
    forward: Vec3,
    cos_half: f64,
    falloff_pow: f64,
    near_plane: f64,
    square: Option<Square>,
}

struct Square {
    right: Vec3,
    up: Vec3,
    across: f64,
    upright: f64,
}

impl Square {
    fn of(light: &SpotLight) -> Self {
        let [_, right, up] = light.rotation.axes_with(sin_cos_degrees);
        let (sin, cos) = sin_cos_degrees(light.fov / 2.0);
        let half = sin / cos;
        Square {
            right,
            up,
            across: light.aspect * half,
            upright: half,
        }
    }

    fn off_centre(&self, from_light: Vec3, ahead: f64) -> f64 {
        let x = dot(from_light, self.right) / (ahead * self.across);
        let y = dot(from_light, self.up) / (ahead * self.upright);
        (x * x + y * y).sqrt()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LightSet {
    pub name: String,
    pub lights: Vec<usize>,
    pub spots: Vec<usize>,
    pub open: bool,
}

impl LightSet {
    pub fn everything(name: &str, scene: &Scene3) -> Self {
        LightSet {
            name: name.to_string(),
            lights: (0..scene.lights.len()).collect(),
            spots: (0..scene.spots.len()).collect(),
            open: true,
        }
    }
}

fn glow(color: [f32; 3], intensity: f32) -> [f64; 3] {
    color.map(|v| f64::from(v) * f64::from(intensity))
}

impl Source {
    fn point(light: &PointLight) -> Self {
        Source {
            location: light.location,
            light: glow(light.color, light.intensity),
            radius: light.attenuation_radius,
            falloff_pow: f64::from(light.falloff_pow),
            cone: None,
        }
    }

    fn spot(light: &SpotLight) -> Self {
        Source {
            location: light.location,
            light: glow(light.color, light.intensity),
            radius: light.attenuation_radius,
            falloff_pow: f64::from(light.falloff_pow),
            cone: Some(Cone {
                forward: light.rotation.axes_with(sin_cos_degrees)[0],
                cos_half: sin_cos_degrees(light.fov / 2.0).1,
                falloff_pow: f64::from(light.spot_falloff_pow),
                near_plane: light.near_plane,
                square: (light.shape == SpotShape::Square).then(|| Square::of(light)),
            }),
        }
    }

    fn strength(&self, point: Vec3, normal: Vec3, tree: &Tree) -> f64 {
        let to_light = sub(self.location, point);
        let distance = dot(to_light, to_light).sqrt();
        if distance >= self.radius || distance <= LIFT_CM {
            return 0.0;
        }
        let direction = scaled(to_light, 1.0 / distance);
        let lambert = dot(normal, direction);
        if lambert <= 0.0 {
            return 0.0;
        }
        let falloff = power(1.0 - distance / self.radius, self.falloff_pow);
        let (shape, clear) = match &self.cone {
            None => (1.0, 0.0),
            Some(cone) => {
                let cos_theta = -dot(direction, cone.forward);
                let edge = match &cone.square {
                    Some(_) if cos_theta <= 0.0 => return 0.0,
                    Some(square) => square.off_centre(scaled(direction, -1.0), cos_theta),
                    None if cos_theta <= cone.cos_half => return 0.0,
                    None => ((1.0 - cos_theta) / (1.0 - cone.cos_half)).max(0.0).sqrt(),
                };
                if edge >= 1.0 {
                    return 0.0;
                }
                (
                    power(1.0 - edge, cone.falloff_pow),
                    cone.near_plane / cos_theta,
                )
            }
        };
        let strength = lambert * falloff * shape;
        let reach = distance - LIFT_CM - clear;
        if strength > 0.0 && reach > 0.0 {
            let from = add(point, scaled(normal, LIFT_CM));
            if tree.blocked(&Ray::new(from, direction), reach) {
                return 0.0;
            }
        }
        strength
    }
}

struct Bounce {
    shares: [f64; COEFFICIENTS],
    facing: [f64; COEFFICIENTS],
    open: [f64; 3],
    albedo: [f64; 3],
    reached: Range<usize>,
}

type Sums = [[f64; 3]; COEFFICIENTS];

struct Sight {
    direct: Vec<Sums>,
    bounces: Vec<Bounce>,
    reached: Vec<(usize, f64)>,
}

impl Sight {
    fn bounced(&self, bounce: &Bounce, lights: &[Irradiance], open: bool) -> [f64; 3] {
        let mut sum = [0.0; 3];
        let mut total = 0.0;
        for &(probe, weight) in &self.reached[bounce.reached.clone()] {
            total += weight;
            let mut light = [0.0; 3];
            for (term, share) in lights[probe].0.iter().zip(bounce.facing) {
                for (light, value) in light.iter_mut().zip(term) {
                    *light += f64::from(*value) * share;
                }
            }
            for (sum, light) in sum.iter_mut().zip(light) {
                *sum += light * weight;
            }
        }
        let outside = if open { bounce.open } else { [0.0; 3] };
        if total == 0.0 {
            return outside;
        }
        let coverage = (COVERAGE_GAIN * total).min(1.0);
        [0, 1, 2].map(|channel| {
            let covered = (sum[channel] / total).max(0.0);
            outside[channel] + (covered - outside[channel]) * coverage
        })
    }
}

fn gather(sums: &mut Sums, shares: &[f64; COEFFICIENTS], light: [f64; 3]) {
    for (sum, share) in sums.iter_mut().zip(shares) {
        for (sum, light) in sum.iter_mut().zip(light) {
            *sum += light * share;
        }
    }
}

fn ray_directions(count: u32) -> Vec<Vec3> {
    (0..count)
        .map(|index| {
            let index = f64::from(index);
            let up = 1.0 - (2.0 * index + 1.0) / f64::from(count);
            let turn = index * GOLDEN_TURN;
            let (sin, cos) = sin_cos_degrees(360.0 * (turn - turn.floor()));
            let flat = (1.0 - up * up).sqrt();
            [flat * cos, flat * sin, up]
        })
        .collect()
}

fn in_parallel<T: Send>(count: usize, threads: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = threads.min(count).max(1);
    let mut done: Vec<std::vec::IntoIter<T>> = std::thread::scope(|scope| {
        let work = &work;
        let running: Vec<_> = (0..threads)
            .map(|first| {
                scope.spawn(move || {
                    (first..count)
                        .step_by(threads)
                        .map(work)
                        .collect::<Vec<T>>()
                })
            })
            .collect();
        running
            .into_iter()
            .map(|thread| match thread.join() {
                Ok(results) => results.into_iter(),
                Err(panic) => std::panic::resume_unwind(panic),
            })
            .collect()
    });
    (0..count)
        .filter_map(|index| done[index % threads].next())
        .collect()
}

fn check(scene: &Scene3, boxes: &[ProbeBox], settings: &Bake) -> Result<(), String> {
    settings.check()?;
    scene.check_lights()?;
    scene.indirect.check()?;
    if scene.ambient.iter().any(|v| !v.is_finite() || *v < 0.0) {
        return Err("ambient must be finite and at least 0".to_string());
    }
    if let Some(at) = scene.spots.iter().position(|spot| spot.gobo.is_some()) {
        return Err(format!("spot light {at} has a gobo, which cannot be baked"));
    }
    for (index, bounds) in boxes.iter().enumerate() {
        bounds.check().map_err(|e| format!("probe {index}: {e}"))?;
    }
    Ok(())
}

fn check_sets(scene: &Scene3, sets: &[LightSet]) -> Result<(), String> {
    for set in sets {
        let name = &set.name;
        if let Some(at) = set.lights.iter().find(|at| **at >= scene.lights.len()) {
            return Err(format!(
                "light set {name:?} names point light {at}, which the scene lacks"
            ));
        }
        if let Some(at) = set.spots.iter().find(|at| **at >= scene.spots.len()) {
            return Err(format!(
                "light set {name:?} names spot light {at}, which the scene lacks"
            ));
        }
    }
    Ok(())
}

pub fn portable_axes(rotation: Rotator) -> [Vec3; 3] {
    rotation.axes_with(sin_cos_degrees)
}

pub fn input_hash(scene: &Scene3, boxes: &[ProbeBox], settings: Bake) -> Result<u64, String> {
    check(scene, boxes, &settings)?;
    let mut hasher = StateHasher::new();
    for value in [BAKER_VERSION, settings.rays, settings.passes] {
        hasher.write_u32(value);
    }
    let mut put = |values: &[f64]| {
        hasher.write_u64(values.len() as u64);
        for value in values {
            hasher.write_u64((value + 0.0).to_bits());
        }
    };
    for triangle in triangles(scene) {
        put(triangle.corners().as_flattened());
        put(triangle.normals.as_flattened());
        put(&triangle.albedo);
    }
    let sources = scene.lights.iter().map(Source::point);
    for source in sources.chain(scene.spots.iter().map(Source::spot)) {
        put(&source.location);
        put(&source.light);
        put(&[source.radius, source.falloff_pow]);
        if let Some(cone) = source.cone {
            put(&cone.forward);
            put(&[cone.cos_half, cone.falloff_pow, cone.near_plane]);
        }
    }
    let hemisphere = &scene.indirect.hemisphere;
    for color in [scene.ambient, hemisphere.sky, hemisphere.ground] {
        put(&color.map(f64::from));
    }
    for bounds in boxes {
        put(&bounds.centre.map(f64::from));
        put(&bounds.half.map(f64::from));
        put(&bounds.probe_offset.map(f64::from));
        put(&[f64::from(bounds.bevel)]);
    }
    Ok(hasher.finish())
}

pub fn sets_hash(
    scene: &Scene3,
    boxes: &[ProbeBox],
    sets: &[LightSet],
    settings: Bake,
) -> Result<u64, String> {
    check_sets(scene, sets)?;
    let mut hasher = StateHasher::new();
    hasher.write_u64(input_hash(scene, boxes, settings)?);
    hasher.write_u64(sets.len() as u64);
    for set in sets {
        hasher.write_u64(set.name.len() as u64);
        for byte in set.name.bytes() {
            hasher.write_u32(u32::from(byte));
        }
        hasher.write_u32(u32::from(set.open));
        for members in [&set.lights, &set.spots] {
            hasher.write_u64(members.len() as u64);
            for member in members {
                hasher.write_u64(*member as u64);
            }
        }
    }
    Ok(hasher.finish())
}

pub fn bake(scene: &Scene3, boxes: &[ProbeBox], settings: Bake) -> Result<Vec<Irradiance>, String> {
    let all = LightSet::everything("all", scene);
    let mut baked = bake_sets(scene, boxes, &[all], settings)?;
    Ok(baked.remove(0))
}

pub fn bake_field(
    scene: &Scene3,
    boxes: &[ProbeBox],
    sets: &[LightSet],
    settings: Bake,
) -> Result<ProbeField, String> {
    bake_watched(scene, boxes, sets, settings, &Progress::default())
        .map_err(|fault| fault.to_string())
}

pub fn bake_watched(
    scene: &Scene3,
    boxes: &[ProbeBox],
    sets: &[LightSet],
    settings: Bake,
    progress: &Progress,
) -> Result<ProbeField, Fault> {
    let hash = sets_hash(scene, boxes, sets, settings)?;
    let baked = work_out(scene, boxes, sets, settings, progress)?;
    let sets = sets
        .iter()
        .zip(baked)
        .map(|(set, lights)| ProbeSet {
            name: set.name.clone(),
            lights,
        })
        .collect();
    Ok(ProbeField::new(hash, boxes.to_vec(), sets)?)
}

pub fn bake_sets(
    scene: &Scene3,
    boxes: &[ProbeBox],
    sets: &[LightSet],
    settings: Bake,
) -> Result<Vec<Vec<Irradiance>>, String> {
    work_out(scene, boxes, sets, settings, &Progress::default()).map_err(|fault| fault.to_string())
}

fn work_out(
    scene: &Scene3,
    boxes: &[ProbeBox],
    sets: &[LightSet],
    settings: Bake,
    progress: &Progress,
) -> Result<Vec<Vec<Irradiance>>, Fault> {
    check(scene, boxes, &settings)?;
    check_sets(scene, sets)?;
    let tree = Tree::new(triangles(scene));
    let hemisphere: Hemisphere = scene.indirect.hemisphere;
    let points: Vec<Source> = scene.lights.iter().map(Source::point).collect();
    let spots: Vec<Source> = scene.spots.iter().map(Source::spot).collect();
    let used = |sources: usize, members: fn(&LightSet) -> &Vec<usize>| {
        let mut used = vec![false; sources];
        for set in sets {
            for member in members(set) {
                used[*member] = true;
            }
        }
        used
    };
    let points_used = used(points.len(), |set| &set.lights);
    let spots_used = used(spots.len(), |set| &set.spots);
    let rays: Vec<(Vec3, [f64; COEFFICIENTS])> = ray_directions(settings.rays)
        .into_iter()
        .map(|direction| {
            let mut shares = basis(direction);
            for (share, scale) in shares.iter_mut().zip(PROJECTION) {
                *share *= scale / f64::from(settings.rays);
            }
            (direction, shares)
        })
        .collect();
    progress.expect(boxes.len() * rays.len());
    let look = |probe: usize| -> Result<Sight, Fault> {
        let origin = boxes[probe].probe_location();
        let mut sight = Sight {
            direct: vec![Sums::default(); sets.len()],
            bounces: Vec::new(),
            reached: Vec::new(),
        };
        let mut backs = 0;
        let mut point_strengths = vec![0.0; points.len()];
        let mut spot_strengths = vec![0.0; spots.len()];
        for (number, &(direction, shares)) in rays.iter().enumerate() {
            if number.is_multiple_of(RAYS_BETWEEN_LOOKS) {
                progress.went_on(RAYS_BETWEEN_LOOKS)?;
            }
            let Some(hit) = tree.nearest(&Ray::new(origin, direction), f64::INFINITY) else {
                let sky = hemisphere.light(direction);
                for (set, direct) in sets.iter().zip(&mut sight.direct) {
                    if set.open {
                        gather(direct, &shares, sky);
                    }
                }
                continue;
            };
            let triangle = &tree.triangles[hit.triangle];
            if dot(triangle.face, direction) > 0.0 {
                backs += 1;
                continue;
            }
            let point = add(origin, scaled(direction, hit.distance));
            let normal = triangle.normal(hit.across);
            let albedo = triangle.albedo;
            let strengths = |sources: &[Source], used: &[bool], strengths: &mut [f64]| {
                for ((source, used), strength) in sources.iter().zip(used).zip(strengths) {
                    *strength = if *used {
                        source.strength(point, normal, &tree)
                    } else {
                        0.0
                    };
                }
            };
            strengths(&points, &points_used, &mut point_strengths);
            strengths(&spots, &spots_used, &mut spot_strengths);
            for (set, direct) in sets.iter().zip(&mut sight.direct) {
                let mut light = if set.open {
                    scene.ambient.map(f64::from)
                } else {
                    [0.0; 3]
                };
                let members = set
                    .lights
                    .iter()
                    .map(|at| (&points[*at], point_strengths[*at]));
                let spot_members = set
                    .spots
                    .iter()
                    .map(|at| (&spots[*at], spot_strengths[*at]));
                for (source, strength) in members.chain(spot_members) {
                    for (light, color) in light.iter_mut().zip(source.light) {
                        *light += color * strength;
                    }
                }
                let seen = [0, 1, 2].map(|channel| light[channel] * albedo[channel]);
                gather(direct, &shares, seen);
            }
            let first = sight.reached.len();
            for (index, bounds) in boxes.iter().enumerate() {
                let weight = bounds.weight(point);
                if weight > 0.0 {
                    sight.reached.push((index, weight));
                }
            }
            sight.bounces.push(Bounce {
                shares,
                facing: basis(normal),
                open: hemisphere.light(normal),
                albedo,
                reached: first..sight.reached.len(),
            });
        }
        if f64::from(backs) > BURIED_SHARE * f64::from(settings.rays) {
            let [x, y, z] = origin;
            return Err(Fault::Buried {
                probe,
                reason: format!(
                    "probe {probe} at {x} {y} {z} is inside something: {backs} of {} rays meet the back of a surface",
                    settings.rays
                ),
            });
        }
        Ok(sight)
    };
    let sights = in_parallel(boxes.len(), settings.threads, look)
        .into_iter()
        .collect::<Result<Vec<Sight>, Fault>>()?;
    let baked = sets
        .iter()
        .enumerate()
        .map(|(at, set)| {
            let mut lights = vec![Irradiance::default(); boxes.len()];
            for _ in 0..settings.passes {
                let before = &lights;
                let after = in_parallel(boxes.len(), settings.threads, |probe| {
                    let sight = &sights[probe];
                    let mut sums = sight.direct[at];
                    for bounce in &sight.bounces {
                        let light = sight.bounced(bounce, before, set.open);
                        let seen = [0, 1, 2].map(|channel| light[channel] * bounce.albedo[channel]);
                        gather(&mut sums, &bounce.shares, seen);
                    }
                    Irradiance(sums.map(|term| term.map(|v| v as f32 + 0.0)))
                });
                lights = after;
            }
            lights
        })
        .collect();
    Ok(baked)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::ambient::Hemisphere;
    use crate::camera::PerspectiveCamera;
    use crate::light;
    use crate::mesh::{Mesh, Primitive};
    use crate::probes::{ProbeField, ProbeSet};
    use crate::scene3::{GoboRef, Material, MeshInstance};

    const FEW: Bake = Bake {
        rays: 1_024,
        passes: 1,
        threads: 2,
    };

    fn quad(material: &str, corners: [[f32; 3]; 4], normal: [f32; 3]) -> MeshInstance {
        MeshInstance::new(
            Arc::new(Mesh {
                name: material.to_string(),
                primitives: vec![Primitive {
                    material: material.to_string(),
                    base_color: [1.0; 4],
                    positions: corners.to_vec(),
                    normals: vec![normal; 4],
                    uvs: vec![[0.0; 2]; 4],
                    indices: vec![0, 1, 2, 0, 2, 3],
                    colors: Vec::new(),
                    normal_map: None,
                }],
            }),
            [0.0; 3],
        )
    }

    fn side(axis: usize, at: f32, facing: f32, reach: f32) -> MeshInstance {
        let corner = |a: f32, b: f32| {
            let mut corner = [0.0; 3];
            corner[axis] = at;
            corner[(axis + 1) % 3] = a;
            corner[(axis + 2) % 3] = b;
            corner
        };
        let mut normal = [0.0; 3];
        normal[axis] = facing;
        quad(
            "wall",
            [
                corner(-reach, -reach),
                corner(reach, -reach),
                corner(reach, reach),
                corner(-reach, reach),
            ],
            normal,
        )
    }

    fn closed_box(reach: f32, color: [f32; 4]) -> Vec<MeshInstance> {
        (0..3)
            .flat_map(|axis| {
                [
                    side(axis, -reach, 1.0, reach),
                    side(axis, reach, -1.0, reach),
                ]
            })
            .map(|mut wall| {
                wall.color = Some(color);
                wall
            })
            .collect()
    }

    fn scene(instances: Vec<MeshInstance>) -> Scene3 {
        Scene3 {
            background: [0, 0, 0, 255],
            ambient: [0.0; 3],
            exposure: 1.0,
            white_point: 11.2,
            instances,
            lights: Vec::new(),
            spots: Vec::new(),
            textures: BTreeMap::new(),
            gobos: BTreeMap::new(),
            materials: BTreeMap::new(),
            sampling: Default::default(),
            fog: Default::default(),
            fog_areas: Vec::new(),
            emitters: Vec::new(),
            waters: Vec::new(),
            indirect: Default::default(),
            ssao: Default::default(),
            post: Default::default(),
            tick: 0,
            camera: PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap(),
        }
    }

    fn bulb(location: Vec3) -> PointLight {
        PointLight {
            location,
            color: [1.0, 0.5, 0.25],
            intensity: 2.0,
            attenuation_radius: 600.0,
            falloff_pow: 1.5,
            specular_color: None,
            cast_specular: true,
            affected_by_ssao: false,
        }
    }

    fn around(centre: [f32; 3]) -> ProbeBox {
        ProbeBox::new(centre, [250.0; 3], 50.0)
    }

    fn close(value: f64, wanted: f64, by: f64) {
        assert!((value - wanted).abs() <= by, "{value} {wanted}");
    }

    const NORMALS: [Vec3; 5] = [
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
        [1.0, 0.0, 0.0],
        [0.0, -1.0, 0.0],
        [0.6, 0.0, 0.8],
    ];

    #[test]
    fn an_empty_scene_returns_the_hemisphere() {
        let mut scene = scene(Vec::new());
        scene.indirect.hemisphere = Hemisphere {
            sky: [0.3; 3],
            ground: [0.3; 3],
        };
        let flat = bake(&scene, &[around([0.0; 3])], FEW).unwrap()[0];
        for normal in NORMALS {
            close(flat.light(normal)[1], 0.3, 1e-4);
        }
        scene.indirect.hemisphere.ground = [0.1; 3];
        let bent = bake(&scene, &[around([0.0; 3])], FEW).unwrap()[0];
        for normal in NORMALS {
            close(
                bent.light(normal)[0],
                0.2 + 0.1 * 2.0 / 3.0 * normal[2],
                1e-4,
            );
        }
    }

    #[test]
    fn one_lamp_in_a_closed_box_matches_an_integral_over_the_walls() {
        let reach = 200.0;
        let lamp = bulb([60.0, -30.0, 90.0]);
        let mut scene = scene(closed_box(reach as f32, [0.5, 0.5, 0.5, 1.0]));
        scene.lights = vec![lamp];
        let probe = [-40.0, 20.0, -10.0];
        let settings = Bake {
            rays: 16_384,
            ..FEW
        };
        let baked = bake(&scene, &[around(probe.map(|v: f64| v as f32))], settings).unwrap()[0];
        let mut wanted = [0.0; COEFFICIENTS];
        let steps = 160;
        let cell = 2.0 * reach / f64::from(steps);
        for axis in 0..3 {
            for facing in [-1.0, 1.0] {
                for index in 0..steps * steps {
                    let at = |step: i32| (f64::from(step) + 0.5) * cell - reach;
                    let mut point = [0.0; 3];
                    point[axis] = -facing * reach;
                    point[(axis + 1) % 3] = at(index % steps);
                    point[(axis + 2) % 3] = at(index / steps);
                    let to_lamp = sub(lamp.location, point);
                    let distance = dot(to_lamp, to_lamp).sqrt();
                    let lambert = (to_lamp[axis] * facing / distance).max(0.0);
                    let falloff = light::distance_falloff(distance, 600.0, 1.5);
                    let seen = 0.5 * 2.0 * lambert * falloff;
                    let away = sub(point, probe);
                    let far = dot(away, away).sqrt();
                    let solid = cell * cell * (away[axis] * facing).abs() / (far * far * far);
                    let shares = basis(scaled(away, 1.0 / far));
                    for (at, share) in shares.into_iter().enumerate() {
                        wanted[at] += seen * share * PROJECTION[at] * solid;
                    }
                }
            }
        }
        let largest = wanted[0] / (4.0 * std::f64::consts::PI);
        for (term, wanted) in baked.0.iter().zip(wanted) {
            let wanted = wanted / (4.0 * std::f64::consts::PI);
            close(f64::from(term[0]), wanted, 0.02 * largest);
            close(f64::from(term[2]), wanted * 0.25, 0.005 * largest);
        }
    }

    #[test]
    fn painted_corners_and_layers_give_back_the_light_of_their_colour() {
        let half = 128.0 / 255.0;
        let baked = |change: &dyn Fn(&mut Scene3)| {
            let mut scene = scene(closed_box(200.0, [1.0, 1.0, 1.0, 1.0]));
            scene.lights = vec![bulb([60.0, -30.0, 90.0])];
            change(&mut scene);
            bake(&scene, &[around([0.0; 3])], FEW).unwrap()[0].light([0.0, 0.0, 1.0])
        };
        let paint = |scene: &mut Scene3, color: [u8; 4]| {
            for instance in &mut scene.instances {
                for part in &mut Arc::make_mut(&mut instance.mesh).primitives {
                    part.colors = vec![color; part.positions.len()];
                }
            }
        };
        let grey = baked(&|scene| {
            for instance in &mut scene.instances {
                instance.color = Some([half, half, half, 1.0]);
            }
        });
        let painted = baked(&|scene| paint(scene, [128, 128, 128, 0]));
        let layered = baked(&|scene| {
            paint(scene, [0, 255, 0, 255]);
            let name = scene.instances[0].mesh.primitives[0].material.clone();
            let mixing = Material::default().layered(0.25);
            scene.materials.insert(name.clone(), mixing);
            let dark = Material {
                color: [half; 3],
                ..Material::default()
            };
            scene.materials.insert(layer_name(&name, 1), dark);
        });
        for found in [painted, layered] {
            for channel in 0..3 {
                assert!(
                    (found[channel] - grey[channel]).abs() < 1e-5 * grey[channel].abs().max(1.0)
                );
            }
        }
        assert!(baked(&|_| {})[0] > 1.5 * grey[0]);
    }

    #[test]
    fn more_passes_close_in_on_the_endless_bounce() {
        let mut scene = scene(closed_box(200.0, [0.5, 0.5, 0.5, 1.0]));
        scene.ambient = [1.0; 3];
        let boxes = [around([0.0; 3])];
        for (passes, wanted) in [(1, 0.5), (2, 0.75), (3, 0.875), (12, 1.0)] {
            let settings = Bake { passes, ..FEW };
            let light = bake(&scene, &boxes, settings).unwrap()[0].light([0.0, 0.0, 1.0]);
            close(light[0], wanted, 1e-3);
        }
    }

    #[test]
    fn a_wall_stops_the_light() {
        let mut scene = scene(closed_box(200.0, [0.5, 0.5, 0.5, 1.0]));
        scene.lights = vec![bulb([-100.0, 0.0, 0.0])];
        let boxes = [around([100.0, 0.0, 0.0])];
        let open = bake(&scene, &boxes, FEW).unwrap()[0];
        scene
            .instances
            .extend([side(0, 10.0, 1.0, 200.0), side(0, -10.0, -1.0, 200.0)]);
        let shut = bake(&scene, &boxes, FEW).unwrap()[0];
        assert!(open.0[0][0] > 0.1);
        assert_eq!(shut, Irradiance::default());
    }

    #[test]
    fn a_pane_of_glass_lets_the_light_through() {
        let mut scene = scene(closed_box(200.0, [0.5, 0.5, 0.5, 1.0]));
        scene.lights = vec![bulb([-100.0, 0.0, 0.0])];
        let boxes = [around([100.0, 0.0, 0.0])];
        let open = bake(&scene, &boxes, FEW).unwrap()[0];
        let mut pane = side(0, 10.0, 1.0, 200.0);
        let mut mesh = Mesh::clone(&pane.mesh);
        mesh.primitives[0].material = "pane".to_string();
        pane.mesh = Arc::new(mesh);
        scene.instances.push(pane);
        assert_ne!(bake(&scene, &boxes, FEW).unwrap()[0], open);
        let glass = crate::Material::glass(0.5);
        scene.materials.insert("pane".to_string(), glass);
        assert_eq!(bake(&scene, &boxes, FEW).unwrap()[0], open);
    }

    #[test]
    fn a_spot_ignores_what_is_nearer_than_its_near_plane() {
        let mut scene = scene(closed_box(200.0, [0.5, 0.5, 0.5, 1.0]));
        let mut spot = SpotLight::new([0.0, 0.0, 150.0], Rotator::new(-90.0, 0.0, 0.0));
        spot.near_plane = 10.0;
        scene.spots = vec![spot];
        let boxes = [around([0.0; 3])];
        let lit = bake(&scene, &boxes, FEW).unwrap()[0];
        assert!(lit.0[0][0] > 0.01);
        let mut shade = side(2, 145.0, -1.0, 30.0);
        shade.color = Some([0.0, 0.0, 0.0, 1.0]);
        scene.instances.push(shade);
        let glass = bake(&scene, &boxes, FEW).unwrap()[0];
        close(f64::from(glass.0[0][0]), f64::from(lit.0[0][0]), 1e-3);
        scene.instances[6] = side(2, 120.0, -1.0, 90.0);
        let shaded = bake(&scene, &boxes, FEW).unwrap()[0];
        assert_eq!(shaded.0[0][0], 0.0);
    }

    #[test]
    fn a_buried_probe_is_an_error_that_names_it() {
        let scene = scene(closed_box(200.0, [1.0; 4]));
        let boxes = [around([0.0; 3]), around([0.0, 0.0, -230.0])];
        let error = bake(&scene, &boxes, FEW).unwrap_err();
        assert!(
            error.starts_with("probe 1 at 0 0 -230 is inside"),
            "{error}"
        );
        let moved = ProbeBox {
            probe_offset: [0.0, 0.0, 60.0],
            ..boxes[1]
        };
        assert!(bake(&scene, &[boxes[0], moved], FEW).is_ok());
    }

    #[test]
    fn the_tree_finds_the_same_triangle_as_a_full_search() {
        let mut scene = scene(closed_box(200.0, [1.0; 4]));
        for index in 0..60 {
            let place = f64::from(index);
            let mut wall = side((index % 3) as usize, 0.0, 1.0, 9.0);
            wall.location = [
                (place * 37.0) % 360.0 - 180.0,
                (place * 59.0) % 360.0 - 180.0,
                (place * 83.0) % 360.0 - 180.0,
            ];
            wall.rotation = Rotator::new(place * 7.0, place * 11.0, place * 13.0);
            scene.instances.push(wall);
        }
        let tree = Tree::new(triangles(&scene));
        for direction in ray_directions(3_000) {
            let ray = Ray::new([3.0, 4.0, 5.0], direction);
            let wanted = tree
                .triangles
                .iter()
                .filter_map(|triangle| triangle.meet(ray.origin, direction))
                .map(|(distance, _)| distance)
                .fold(f64::INFINITY, f64::min);
            let hit = tree.nearest(&ray, f64::INFINITY).unwrap();
            assert_eq!(hit.distance, wanted);
        }
    }

    #[test]
    fn the_light_falls_off_as_the_renderer_draws_it() {
        let empty = Tree::new(Vec::new());
        let bulb = bulb([0.0, 0.0, 300.0]);
        let mut spot = SpotLight::new([0.0, 0.0, 300.0], Rotator::new(-80.0, 30.0, 0.0));
        spot.attenuation_radius = 700.0;
        spot.falloff_pow = 1.7;
        spot.spot_falloff_pow = 0.6;
        spot.fov = 75.0;
        let forward = spot.rotation.axes()[0];
        for step in 0..200 {
            let point = [f64::from(step) * 2.0, f64::from(step % 17) * 8.0, 0.0];
            let to_light = sub([0.0, 0.0, 300.0], point);
            let distance = dot(to_light, to_light).sqrt();
            let direction = scaled(to_light, 1.0 / distance);
            let up = [0.0, 0.0, 1.0];
            close(
                Source::point(&bulb).strength(point, up, &empty),
                direction[2] * bulb.falloff(distance),
                1e-12,
            );
            let cone = light::spot_cone(-dot(direction, forward), 75.0, f64::from(0.6_f32));
            let falloff = light::distance_falloff(distance, 700.0, f64::from(1.7_f32));
            close(
                Source::spot(&spot).strength(point, up, &empty),
                direction[2] * cone * falloff,
                1e-12,
            );
        }
    }

    fn two_rooms() -> (Scene3, Vec<ProbeBox>) {
        let mut scene = scene(closed_box(300.0, [0.9, 0.7, 0.5, 1.0]));
        let mut crate_side = side(0, 0.0, 1.0, 80.0);
        crate_side.location = [40.0, 60.0, -200.0];
        crate_side.rotation = Rotator::new(17.0, 33.0, -8.0);
        crate_side.scale = 1.3;
        scene.instances.push(crate_side);
        let texels = (0..64_u8).flat_map(|at| [at * 4, 255 - at, 90 + at, 255]);
        scene.textures.insert(
            "wall".to_string(),
            Arc::new(Image::new(8, 8, texels.collect()).unwrap()),
        );
        let mut spot = SpotLight::new([-120.0, 40.0, 250.0], Rotator::new(-71.0, 12.0, 5.0));
        spot.intensity = 9.0;
        spot.falloff_pow = 1.3;
        spot.spot_falloff_pow = 0.7;
        spot.attenuation_radius = 800.0;
        scene.spots = vec![spot];
        scene.lights = vec![bulb([150.0, -170.0, 40.0])];
        scene.ambient = [0.01, 0.02, 0.03];
        let boxes = vec![
            around([-150.0, 0.0, 0.0]),
            around([150.0, 0.0, 0.0]),
            around([0.0, 150.0, 100.0]),
        ];
        (scene, boxes)
    }

    fn file(settings: Bake) -> Vec<u8> {
        let (scene, boxes) = two_rooms();
        let lights = bake(&scene, &boxes, settings).unwrap();
        let hash = input_hash(&scene, &boxes, settings).unwrap();
        let set = ProbeSet {
            name: "lamps".to_string(),
            lights,
        };
        ProbeField::new(hash, boxes, vec![set]).unwrap().write()
    }

    #[test]
    fn the_file_is_the_same_on_every_machine_and_thread_count() {
        let settings = Bake {
            rays: 512,
            passes: 3,
            threads: 1,
        };
        let one = file(settings);
        for threads in [2, 3, 7] {
            assert!(
                file(Bake {
                    threads,
                    ..settings
                }) == one,
                "{threads}"
            );
        }
        let mut hasher = StateHasher::new();
        hasher.write_bytes(&one);
        assert_eq!(
            (one.len(), hasher.finish()),
            (493, 12_718_751_579_410_497_045)
        );
    }

    #[test]
    fn the_input_hash_follows_what_the_bake_reads() {
        let (scene, boxes) = two_rooms();
        let hash = |change: fn(&mut Scene3, &mut Vec<ProbeBox>, &mut Bake)| {
            let (mut scene, mut boxes, mut settings) = (scene.clone(), boxes.clone(), FEW);
            change(&mut scene, &mut boxes, &mut settings);
            input_hash(&scene, &boxes, settings).unwrap()
        };
        let same = hash(|_, _, _| {});
        assert_eq!(hash(|_, _, bake| bake.threads = 9), same);
        assert_eq!(hash(|scene, _, _| scene.exposure = 3.0), same);
        for changed in [
            hash(|scene, _, _| scene.instances[2].location[0] += 1.0),
            hash(|scene, _, _| scene.lights[0].intensity = 1.0),
            hash(|scene, _, _| scene.spots[0].fov = 50.0),
            hash(|scene, _, _| scene.textures.clear()),
            hash(|scene, _, _| scene.ambient[1] = 0.5),
            hash(|scene, _, _| scene.indirect.hemisphere.sky[0] = 0.5),
            hash(|_, boxes, _| boxes[1].bevel = 9.0),
            hash(|_, _, bake| bake.rays = 100),
        ] {
            assert_ne!(changed, same);
        }
    }

    #[test]
    fn mistakes_are_errors() {
        let boxes = [around([0.0; 3])];
        let good = scene(Vec::new());
        for settings in [
            Bake { rays: 1, ..FEW },
            Bake { passes: 0, ..FEW },
            Bake { threads: 0, ..FEW },
        ] {
            assert!(bake(&good, &boxes, settings).is_err());
        }
        let mut gobo = good.clone();
        let mut spot = SpotLight::new([0.0; 3], Rotator::default());
        spot.gobo = Some(GoboRef::still("fan"));
        gobo.spots = vec![spot];
        assert!(bake(&gobo, &boxes, FEW).unwrap_err().contains("gobo"));
        let mut broken = good.clone();
        broken.lights = vec![bulb([f64::NAN; 3])];
        assert!(bake(&broken, &boxes, FEW).is_err());
        let flat = ProbeBox::new([0.0; 3], [0.0; 3], 1.0);
        assert!(bake(&good, &[flat], FEW).is_err());
        assert_eq!(bake(&good, &[], FEW).unwrap(), []);
    }

    fn lamps_in_a_box() -> (Scene3, Vec<ProbeBox>) {
        let mut scene = scene(closed_box(300.0, [0.6, 0.5, 0.4, 1.0]));
        scene.lights = vec![bulb([120.0, 0.0, 100.0]), bulb([-150.0, 60.0, -40.0])];
        let mut spot = SpotLight::new([0.0, 0.0, 250.0], Rotator::new(-90.0, 0.0, 0.0));
        spot.intensity = 6.0;
        spot.attenuation_radius = 700.0;
        spot.fov = 120.0;
        spot.shape = SpotShape::Square;
        scene.spots = vec![spot];
        let boxes = vec![
            ProbeBox::new([-150.0, 0.0, 0.0], [200.0, 320.0, 320.0], 80.0),
            ProbeBox::new([150.0, 0.0, 0.0], [200.0, 320.0, 320.0], 80.0),
        ];
        (scene, boxes)
    }

    fn alone(name: &str, lights: &[usize], spots: &[usize]) -> LightSet {
        LightSet {
            name: name.to_string(),
            lights: lights.to_vec(),
            spots: spots.to_vec(),
            open: false,
        }
    }

    #[test]
    fn sets_of_single_lamps_add_up_to_all_lamps_at_once() {
        let (scene, boxes) = lamps_in_a_box();
        let settings = Bake { passes: 3, ..FEW };
        let whole = bake(&scene, &boxes, settings).unwrap();
        let sets = [
            alone("a", &[0], &[]),
            alone("b", &[1], &[]),
            alone("c", &[], &[0]),
        ];
        let parts = bake_sets(&scene, &boxes, &sets, settings).unwrap();
        for (probe, whole) in whole.iter().enumerate() {
            let most = whole
                .0
                .as_flattened()
                .iter()
                .fold(0.0_f32, |a, b| a.max(b.abs()));
            assert!(most > 0.01);
            for (at, wanted) in whole.0.as_flattened().iter().enumerate() {
                let sum: f32 = parts
                    .iter()
                    .map(|set| set[probe].0.as_flattened()[at])
                    .sum();
                close(f64::from(sum), f64::from(*wanted), f64::from(most) * 1e-5);
            }
            for set in &parts {
                assert!(set[probe].0[0][0] > 0.0);
            }
        }
        let one_thread = Bake {
            threads: 1,
            ..settings
        };
        assert_eq!(bake_sets(&scene, &boxes, &sets, one_thread).unwrap(), parts);
    }

    #[test]
    fn a_set_that_is_not_open_takes_no_ambient_and_no_sky() {
        let (mut scene, boxes) = lamps_in_a_box();
        scene.instances.truncate(3);
        let lit = bake_sets(&scene, &boxes, &[alone("a", &[0], &[])], FEW).unwrap();
        scene.ambient = [0.2; 3];
        scene.indirect.hemisphere = Hemisphere {
            sky: [0.5; 3],
            ground: [0.1; 3],
        };
        let sets = [alone("a", &[0], &[]), LightSet::everything("all", &scene)];
        let both = bake_sets(&scene, &boxes, &sets, FEW).unwrap();
        assert_eq!(both[0], lit[0]);
        assert!(both[1][0].0[0][0] > both[0][0].0[0][0] + 0.05);
    }

    #[test]
    fn a_square_spot_lights_what_the_renderer_lights() {
        let mut spot = SpotLight::new([10.0, -20.0, 250.0], Rotator::new(-70.0, 30.0, 0.0));
        spot.fov = 110.0;
        spot.spot_falloff_pow = 0.5;
        spot.shape = SpotShape::Square;
        spot.attenuation_radius = 900.0;
        spot.falloff_pow = 0.5;
        let source = Source::spot(&spot);
        let tree = Tree::new(Vec::new());
        let matrix = spot.view_projection();
        let up = [0.0, 0.0, 1.0];
        let mut lit = 0;
        for step in 0..400 {
            let point = [
                f64::from(step % 20) * 40.0 - 400.0,
                f64::from(step / 20) * 40.0 - 400.0,
                0.0,
            ];
            let to_light = sub(spot.location, point);
            let distance = dot(to_light, to_light).sqrt();
            let lambert = dot(up, scaled(to_light, 1.0 / distance)).max(0.0);
            let wanted = lambert
                * light::distance_falloff(distance, spot.attenuation_radius, 0.5)
                * light::spot_square(&matrix, point, 0.5);
            let found = source.strength(point, up, &tree);
            close(found, wanted, 1e-9);
            lit += usize::from(found > 0.0);
        }
        assert!(lit > 40 && lit < 360, "{lit}");
    }

    #[test]
    fn a_field_names_its_sets_and_its_hash_follows_them() {
        let (scene, boxes) = lamps_in_a_box();
        let sets = [alone("a", &[0], &[]), alone("b", &[1], &[0])];
        let field = bake_field(&scene, &boxes, &sets, FEW).unwrap();
        assert_eq!(field.set_names().collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(
            field.input_hash(),
            sets_hash(&scene, &boxes, &sets, FEW).unwrap()
        );
        let other = [alone("a", &[0], &[0]), alone("b", &[1], &[])];
        assert_ne!(
            field.input_hash(),
            sets_hash(&scene, &boxes, &other, FEW).unwrap()
        );
        assert_eq!(ProbeField::read(&field.write()).unwrap(), field);
        let both = field.lit(0, &[(0, 1.0), (1, 0.5)]);
        let named = field.probe(0, &[("a", 1.0), ("b", 0.5)]).unwrap();
        assert_eq!(both, named);
        assert!(bake_sets(&scene, &boxes, &[alone("a", &[2], &[])], FEW).is_err());
        assert!(bake_sets(&scene, &boxes, &[alone("a", &[], &[1])], FEW).is_err());
    }

    #[test]
    fn a_watched_bake_gives_the_same_file_tells_its_share_and_can_be_stopped() {
        let (scene, boxes) = lamps_in_a_box();
        let sets = [LightSet::everything("all", &scene)];
        let progress = Progress::default();
        assert_eq!(progress.share(), 0.0);
        let watched = bake_watched(&scene, &boxes, &sets, FEW, &progress).unwrap();
        assert_eq!(watched, bake_field(&scene, &boxes, &sets, FEW).unwrap());
        assert_eq!(progress.share(), 1.0);
        let stopped = Progress::default();
        stopped.stop();
        let fault = bake_watched(&scene, &boxes, &sets, FEW, &stopped).unwrap_err();
        assert_eq!(fault, Fault::Stopped);
    }
}
