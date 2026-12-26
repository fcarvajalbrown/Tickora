use std::sync::Arc;

use meshoptimizer::{SIMPLIFY_ERROR_ABSOLUTE, SIMPLIFY_LOCK_BORDER, simplify_with_attributes};

use crate::camera::{NEAR_PLANE, PerspectiveCamera};
use crate::math::Vec3;
use crate::mesh::{Mesh, NormalMap, Primitive};
use crate::scene3::MeshInstance;

const MOST_LEVELS: u32 = 5;
const FEWEST_TRIANGLES: usize = 64;
const LARGEST_ERROR: f64 = 0.1;
const LEAST_SAVING: f64 = 0.25;
const SHADING: usize = 5;
const PAINT: usize = 4;
const WEIGHTS: [f32; SHADING + PAINT] = [0.5; SHADING + PAINT];
const ACCEPTED_PIXELS: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetailView {
    pub eye: Vec3,
    pub pixels: f64,
    pub accepted_pixels: f64,
}

impl DetailView {
    pub fn of(camera: &PerspectiveCamera, width: u32) -> Self {
        let half = (camera.fov.to_radians() / 2.0).tan();
        DetailView {
            eye: camera.location,
            pixels: f64::from(width) / (2.0 * half),
            accepted_pixels: ACCEPTED_PIXELS,
        }
    }
}

#[derive(Clone, Debug)]
struct Level {
    mesh: Arc<Mesh>,
    error_cm: f64,
}

#[derive(Clone, Debug)]
pub struct Detailed {
    levels: Vec<Level>,
    centre: Vec3,
    radius: f64,
}

impl Detailed {
    pub fn of(mesh: Arc<Mesh>) -> Result<Detailed, String> {
        let Some((low, high)) = mesh.bounds() else {
            return Err(format!("the mesh {:?} has no points", mesh.name));
        };
        let [low, high] = [low, high].map(|corner| corner.map(f64::from));
        let size = [0, 1, 2].map(|axis| high[axis] - low[axis]);
        let longest = size.iter().copied().fold(0.0, f64::max);
        let mut levels = vec![Level {
            mesh: mesh.clone(),
            error_cm: 0.0,
        }];
        for halvings in 1..=MOST_LEVELS {
            let Some(last) = levels.last() else {
                break;
            };
            let before = last.mesh.triangle_count();
            if before <= FEWEST_TRIANGLES {
                break;
            }
            let share = 0.5_f64.powi(halvings as i32);
            let (simpler, error) = simplified(&mesh, share, longest * LARGEST_ERROR)
                .map_err(|e| format!("cannot simplify the mesh {:?}: {e}", mesh.name))?;
            if simpler.triangle_count() as f64 > before as f64 * (1.0 - LEAST_SAVING) {
                break;
            }
            let error_cm = error.max(last.error_cm);
            levels.push(Level {
                mesh: Arc::new(simpler),
                error_cm,
            });
        }
        Ok(Detailed {
            levels,
            centre: [0, 1, 2].map(|axis| (low[axis] + high[axis]) / 2.0),
            radius: size.iter().map(|v| v * v).sum::<f64>().sqrt() / 2.0,
        })
    }

    pub fn levels(&self) -> impl Iterator<Item = (&Arc<Mesh>, f64)> {
        self.levels
            .iter()
            .map(|level| (&level.mesh, level.error_cm))
    }

    pub fn meshes(&self) -> Vec<Arc<Mesh>> {
        self.levels.iter().map(|level| level.mesh.clone()).collect()
    }

    pub fn dress(&self, instance: &mut MeshInstance, view: &DetailView) {
        let [x, y, z] = self.centre;
        let centre = instance.model().apply([x, y, z, 1.0]);
        let away = (0..3)
            .map(|axis| (centre[axis] - view.eye[axis]).powi(2))
            .sum::<f64>()
            .sqrt();
        let scale = instance.scale.abs();
        let distance = (away - self.radius * scale).max(NEAR_PLANE);
        let shows = |level: &&Level| {
            level.error_cm * scale * view.pixels / distance <= view.accepted_pixels
        };
        if let Some(level) = self.levels.iter().rev().find(shows) {
            instance.mesh = level.mesh.clone();
        }
    }
}

fn simplified(mesh: &Mesh, share: f64, most_error: f64) -> Result<(Mesh, f64), String> {
    let mut worst: f64 = 0.0;
    let mut primitives = Vec::with_capacity(mesh.primitives.len());
    for primitive in &mesh.primitives {
        if primitive.indices.is_empty() {
            primitives.push(primitive.clone());
            continue;
        }
        let positions = primitive.positions.as_flattened();
        let told = SHADING + if primitive.is_painted() { PAINT } else { 0 };
        let shading: Vec<f32> = (0..primitive.positions.len())
            .flat_map(|at| {
                let [x, y, z] = primitive.normals[at];
                let [u, v] = primitive.uvs[at];
                let [r, g, b, a] = primitive.color_at(at).map(|part| f32::from(part) / 255.0);
                [x, y, z, u, v, r, g, b, a].into_iter().take(told)
            })
            .collect();
        let wanted = (primitive.indices.len() as f64 / 3.0 * share).ceil() as usize * 3;
        let mut indices = vec![0; primitive.indices.len()];
        let mut error = 0.0;
        let count = simplify_with_attributes(
            &mut indices,
            &primitive.indices,
            primitive.indices.len(),
            positions,
            primitive.positions.len(),
            3 * size_of::<f32>(),
            &shading,
            told * size_of::<f32>(),
            &WEIGHTS[..told],
            told,
            None,
            wanted.min(primitive.indices.len()),
            most_error as f32,
            SIMPLIFY_LOCK_BORDER | SIMPLIFY_ERROR_ABSOLUTE,
            Some(&mut error),
        )
        .map_err(|e| e.to_string())?;
        worst = worst.max(f64::from(error));
        primitives.push(only_used(primitive, &indices[..count]));
    }
    let simpler = Mesh {
        name: mesh.name.clone(),
        primitives,
    };
    Ok((simpler, worst))
}

fn only_used(primitive: &Primitive, indices: &[u32]) -> Primitive {
    let mut places: Vec<Option<u32>> = vec![None; primitive.positions.len()];
    let mut used: Vec<usize> = Vec::new();
    let indices = indices
        .iter()
        .map(|&index| {
            *places[index as usize].get_or_insert_with(|| {
                used.push(index as usize);
                used.len() as u32 - 1
            })
        })
        .collect();
    Primitive {
        material: primitive.material.clone(),
        base_color: primitive.base_color,
        positions: used.iter().map(|&at| primitive.positions[at]).collect(),
        normals: used.iter().map(|&at| primitive.normals[at]).collect(),
        uvs: used.iter().map(|&at| primitive.uvs[at]).collect(),
        colors: match primitive.is_painted() {
            true => used.iter().map(|&at| primitive.colors[at]).collect(),
            false => Vec::new(),
        },
        indices,
        normal_map: primitive.normal_map.as_ref().map(|map| NormalMap {
            image: map.image.clone(),
            scale: map.scale,
            tangents: used.iter().map(|&at| map.tangents[at]).collect(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rotator;

    const SIDE: u32 = 32;

    fn sheet(height: impl Fn(f32, f32) -> f32) -> Arc<Mesh> {
        let row = SIDE + 1;
        let points: Vec<[f32; 2]> = (0..row * row)
            .map(|at| [(at % row) as f32, (at / row) as f32])
            .collect();
        let indices = (0..SIDE * SIDE)
            .map(|at| at / SIDE * row + at % SIDE)
            .flat_map(|at| [at, at + 1, at + row, at + 1, at + row + 1, at + row])
            .collect();
        Arc::new(Mesh {
            name: "sheet".to_string(),
            primitives: vec![Primitive {
                material: "rock".to_string(),
                base_color: [1.0; 4],
                positions: points.iter().map(|&[x, y]| [x, y, height(x, y)]).collect(),
                normals: vec![[0.0, 0.0, 1.0]; points.len()],
                uvs: points.iter().map(|p| p.map(|v| v / SIDE as f32)).collect(),
                indices,
                colors: Vec::new(),
                normal_map: Some(NormalMap {
                    image: Arc::new(crate::Image::new(1, 1, vec![128, 128, 255, 255]).unwrap()),
                    scale: 1.0,
                    tangents: vec![[1.0, 0.0, 0.0, 1.0]; points.len()],
                }),
            }],
        })
    }

    fn rough() -> Arc<Mesh> {
        sheet(|x, y| (x * 0.7).sin() * (y * 0.9).cos())
    }

    #[test]
    fn each_level_has_fewer_triangles_and_no_smaller_error() {
        let detailed = Detailed::of(rough()).unwrap();
        let levels: Vec<_> = detailed.levels().collect();
        assert!(levels.len() >= 3, "{}", levels.len());
        assert_eq!((levels[0].0.triangle_count(), levels[0].1), (2_048, 0.0));
        for pair in levels.windows(2) {
            assert!(pair[1].0.triangle_count() < pair[0].0.triangle_count());
            assert!(pair[1].1 >= pair[0].1);
        }
        for (mesh, _) in levels {
            let part = &mesh.primitives[0];
            assert_eq!(part.material, "rock");
            assert_eq!(part.normals.len(), part.positions.len());
            assert_eq!(part.uvs.len(), part.positions.len());
            let map = part.normal_map.as_ref().unwrap();
            assert_eq!(map.tangents.len(), part.positions.len());
            let most = part.indices.iter().max().unwrap();
            assert_eq!(*most as usize, part.positions.len() - 1);
        }
    }

    #[test]
    fn the_border_stays_so_that_neighbours_still_meet() {
        let detailed = Detailed::of(rough()).unwrap();
        let on_border = |p: &[f32; 3]| p[..2].iter().any(|v| *v == 0.0 || *v == SIDE as f32);
        for (mesh, _) in detailed.levels() {
            let border = mesh.primitives[0].positions.iter().filter(|p| on_border(p));
            assert_eq!(border.count() as u32, 4 * SIDE);
        }
    }

    #[test]
    fn far_away_and_small_things_get_a_simpler_mesh() {
        let detailed = Detailed::of(rough()).unwrap();
        let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
        let view = DetailView::of(&camera, 1920);
        assert!((view.pixels - 960.0).abs() < 1e-9);
        let seen = |x: f64, scale: f64, view: &DetailView| {
            let mut instance = MeshInstance::new(rough(), [x, 0.0, 0.0]);
            instance.scale = scale;
            detailed.dress(&mut instance, view);
            instance.mesh.triangle_count()
        };
        let simplest = detailed.levels().last().unwrap().0.triangle_count();
        assert_eq!(seen(1.0, 1.0, &view), 2_048);
        assert_eq!(seen(1_000_000.0, 1.0, &view), simplest);
        let near_to_far = [50.0, 200.0, 1_000.0, 10_000.0, 100_000.0];
        let counts = near_to_far.map(|x| seen(x, 1.0, &view));
        assert!(
            counts.windows(2).all(|pair| pair[1] <= pair[0]),
            "{counts:?}"
        );
        assert!(seen(1_000.0, 100.0, &view) >= seen(1_000.0, 0.1, &view));
        let exact = DetailView {
            accepted_pixels: 0.0,
            ..view
        };
        assert_eq!(seen(1_000_000.0, 1.0, &exact), 2_048);
    }

    #[test]
    fn a_small_mesh_keeps_its_one_level_and_an_empty_one_is_refused() {
        let mut small = Mesh::clone(&rough());
        small.primitives[0].indices.truncate(3 * FEWEST_TRIANGLES);
        assert_eq!(Detailed::of(Arc::new(small)).unwrap().levels().count(), 1);
        let nothing = Mesh {
            name: "nothing".to_string(),
            primitives: Vec::new(),
        };
        let refused = Detailed::of(Arc::new(nothing)).err().unwrap();
        assert!(refused.contains("nothing"), "{refused}");
    }
}
