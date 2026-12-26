use std::path::Path;
use std::sync::Arc;

use serde_json::Value;
use tickora_assets::AssetSet;
use tickora_core::rng::Rng;
use tickora_render::decal::cell_of;
use tickora_render::math::{Mat4, Vec3};
use tickora_render::{DecalBox, MeshInstance, Rotator, Stain};

const TRIES: usize = 30;
const DEEP_CM: f64 = 30.0;
const LEANS: f64 = std::f64::consts::FRAC_1_SQRT_2;

struct Rule {
    name: String,
    material: String,
    on: Vec<String>,
    faces: String,
    height: [f64; 2],
    each_square_metre: f64,
    width: [f64; 2],
    ratio: f64,
    turn: [f64; 2],
    opacity: [f64; 2],
    apart: f64,
    order: i16,
}

fn pair(value: &Value, otherwise: [f64; 2]) -> [f64; 2] {
    let part = |at: usize| value.get(at).and_then(Value::as_f64);
    part(0).zip(part(1)).map_or(otherwise, |(a, b)| [a, b])
}

fn rules(path: &Path) -> Result<Vec<Rule>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let told: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let rules = told["rules"].as_array().ok_or("no rules")?;
    let read = |rule: &Value| {
        let width = pair(&rule["width"], [50.0, 50.0]);
        let text = |name: &str| rule[name].as_str().unwrap_or_default().to_string();
        let names = rule["on"].as_array().into_iter().flatten();
        Rule {
            name: text("name"),
            material: text("material"),
            on: names
                .filter_map(|name| name.as_str().map(str::to_string))
                .collect(),
            faces: text("faces"),
            height: pair(&rule["height"], [-1e6, 1e6]),
            each_square_metre: rule["each_square_metre"].as_f64().unwrap_or(0.0),
            width,
            ratio: rule["ratio"].as_f64().unwrap_or(1.0),
            turn: pair(&rule["turn"], [0.0, 360.0]),
            opacity: pair(&rule["opacity"], [1.0, 1.0]),
            apart: rule["apart"]
                .as_f64()
                .unwrap_or((width[0] + width[1]) / 4.0),
            order: rule["order"].as_i64().unwrap_or(0) as i16,
        }
    };
    Ok(rules.iter().map(read).collect())
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    (0..3).map(|axis| a[axis] * b[axis]).sum()
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [0, 1, 2].map(|i| {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        a[j] * b[k] - a[k] * b[j]
    })
}

fn unit(v: Vec3) -> Vec3 {
    let length = dot(v, v).sqrt().max(1e-12);
    v.map(|part| part / length)
}

pub fn facing(normal: Vec3, turn: f64) -> Rotator {
    let [x, y, z] = normal;
    let pitch = z.clamp(-1.0, 1.0).acos().to_degrees();
    let yaw = (-y).atan2(-x).to_degrees();
    let flat = Rotator::new(pitch, yaw, 0.0).axes();
    let (sin, cos) = turn.to_radians().sin_cos();
    let forward = [0, 1, 2].map(|axis| flat[0][axis] * cos + flat[1][axis] * sin);
    let level = forward[0].hypot(forward[1]);
    let (pitch, yaw) = (forward[2].atan2(level), forward[1].atan2(forward[0]));
    let bare = Rotator::new(pitch.to_degrees(), yaw.to_degrees(), 0.0).axes();
    let roll = dot(flat[2], bare[1]).atan2(dot(flat[2], bare[2]));
    Rotator::new(pitch.to_degrees(), yaw.to_degrees(), roll.to_degrees())
}

struct Face {
    corners: [Vec3; 3],
    normals: [Vec3; 3],
    normal: Vec3,
    area: f64,
}

fn faces(instances: &[MeshInstance], rule: &Rule) -> Vec<Face> {
    let mut found = Vec::new();
    for instance in instances {
        let model: Mat4 = instance.model();
        for primitive in &instance.mesh.primitives {
            if !rule.on.is_empty() && !rule.on.contains(&primitive.material) {
                continue;
            }
            let put = |v: [f32; 3], w: f64| -> Vec3 {
                let [x, y, z] = v.map(f64::from);
                let [x, y, z, _] = model.apply([x, y, z, w]);
                [x, y, z]
            };
            for triangle in primitive.indices.chunks(3) {
                let at = [0, 1, 2].map(|i| triangle[i] as usize);
                let corners = at.map(|at| put(primitive.positions[at], 1.0));
                let normals = at.map(|at| unit(put(primitive.normals[at], 0.0)));
                let edge = |to: usize| [0, 1, 2].map(|i| corners[to][i] - corners[0][i]);
                let face = cross(edge(1), edge(2));
                let area = dot(face, face).sqrt() / 2.0;
                let mean = [0, 1, 2].map(|i| normals.iter().map(|n| n[i]).sum::<f64>());
                let normal = unit(face);
                let normal = if dot(normal, mean) < 0.0 {
                    normal.map(|part| -part)
                } else {
                    normal
                };
                let fits = match rule.faces.as_str() {
                    "up" => normal[2] > LEANS,
                    "down" => normal[2] < -LEANS,
                    "side" => normal[2].abs() < LEANS,
                    _ => true,
                };
                let middle = corners.iter().map(|corner| corner[2]).sum::<f64>() / 3.0;
                if fits && (rule.height[0]..=rule.height[1]).contains(&middle) {
                    found.push(Face {
                        corners,
                        normals,
                        normal,
                        area,
                    });
                }
            }
        }
    }
    found
}

pub fn stains(
    instances: &[MeshInstance],
    marks: &Path,
    assets: &AssetSet,
) -> Result<Vec<Stain>, String> {
    let mut stains = Vec::new();
    for (number, rule) in rules(marks)?.into_iter().enumerate() {
        let mut rng = Rng::new(5, number as u64);
        let mut share = move || f64::from(rng.next_u32()) / 4_294_967_296.0;
        let look = assets
            .decals
            .get(&rule.material)
            .ok_or(format!("no sheet {}", rule.material))?;
        let faces = faces(instances, &rule);
        let mut all = 0.0;
        let up_to: Vec<f64> = faces
            .iter()
            .map(|face| {
                all += face.area;
                all
            })
            .collect();
        let wanted = (all / 10_000.0 * rule.each_square_metre).round() as usize;
        let mut placed: Vec<Vec3> = Vec::new();
        for _ in 0..wanted * TRIES {
            if placed.len() == wanted {
                break;
            }
            let part = share() * all;
            let at = up_to.partition_point(|sum| *sum < part);
            let Some(face) = faces.get(at) else {
                continue;
            };
            let (mut a, mut b) = (share(), share());
            if a + b > 1.0 {
                (a, b) = (1.0 - a, 1.0 - b);
            }
            let mix = |of: &[Vec3; 3]| {
                [0, 1, 2].map(|i| of[0][i] * (1.0 - a - b) + of[1][i] * a + of[2][i] * b)
            };
            let centre = mix(&face.corners);
            let near = |other: &Vec3| {
                let away = [0, 1, 2].map(|i| centre[i] - other[i]);
                dot(away, away).sqrt() < rule.apart
            };
            if placed.iter().any(near) {
                continue;
            }
            placed.push(centre);
            let between = |[low, high]: [f64; 2], part: f64| low + (high - low) * part;
            let width = between(rule.width, share());
            let normal = unit(mix(&face.normals));
            let normal = if dot(normal, face.normal) > 0.5 {
                normal
            } else {
                face.normal
            };
            let bounds = DecalBox {
                centre,
                rotation: facing(normal, between(rule.turn, share())),
                size: [width, width * rule.ratio, DEEP_CM],
            };
            let [columns, rows] = look.cells;
            let cell = (share() * f64::from(columns * rows)) as u32;
            stains.push(Stain {
                cell: cell_of(look.cells, cell),
                opacity: look.opacity * between(rule.opacity, share()) as f32,
                bumps: look.bumps,
                order: rule.order,
                onto: (!rule.on.is_empty()).then(|| Arc::from(rule.on.as_slice())),
                ..Stain::new(&rule.material, look.paints, bounds)
            });
        }
        println!("{}: {} stains", rule.name, placed.len());
    }
    Ok(stains)
}
