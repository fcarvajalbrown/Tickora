use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use crate::image::Image;
use crate::import::import;

pub const CENTIMETRES_PER_METRE: f32 = 100.0;
pub const UNPAINTED: [u8; 4] = [255; 4];

#[derive(Clone, Debug, PartialEq)]
pub struct Primitive {
    pub material: String,
    pub base_color: [f32; 4],
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[u8; 4]>,
    pub indices: Vec<u32>,
    pub normal_map: Option<NormalMap>,
}

impl Primitive {
    pub fn color_at(&self, corner: usize) -> [u8; 4] {
        self.colors.get(corner).copied().unwrap_or(UNPAINTED)
    }

    pub fn is_painted(&self) -> bool {
        !self.colors.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NormalMap {
    pub image: Arc<Image>,
    pub scale: f32,
    pub tangents: Vec<[f32; 4]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    pub name: String,
    pub primitives: Vec<Primitive>,
}

impl Mesh {
    pub fn load(path: &Path) -> Result<Mesh, String> {
        let bytes =
            std::fs::read(path).map_err(|e| format!("cannot read mesh {}: {e}", path.display()))?;
        let name = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        Mesh::from_glb(&name, &bytes).map_err(|e| format!("mesh {}: {e}", path.display()))
    }

    pub fn from_glb(name: &str, bytes: &[u8]) -> Result<Mesh, String> {
        let nowhere = |file: &str| Err(format!("{file:?} is another file"));
        let imported = import(name, bytes, &nowhere)?;
        if !imported.pictures.is_empty() {
            return Err("holds its own colour pictures; read it with import".to_string());
        }
        if imported.moving.is_some() {
            return Err("has a skeleton or animations; read it with import".to_string());
        }
        match imported.faults.into_iter().chain(imported.dropped).next() {
            Some(reason) => Err(reason),
            None => Ok(imported.mesh),
        }
    }

    pub fn bounds(&self) -> Option<([f32; 3], [f32; 3])> {
        let mut points = self.primitives.iter().flat_map(|p| p.positions.iter());
        let first = *points.next()?;
        Some(points.fold((first, first), |(low, high), point| {
            (
                [0, 1, 2].map(|i| low[i].min(point[i])),
                [0, 1, 2].map(|i| high[i].max(point[i])),
            )
        }))
    }

    pub fn triangle_count(&self) -> usize {
        self.primitives.iter().map(|p| p.indices.len() / 3).sum()
    }
}

pub fn gltf_to_unreal(point: [f32; 3]) -> [f32; 3] {
    [point[0], point[2], point[1]].map(|v| v * CENTIMETRES_PER_METRE)
}

pub(crate) fn gltf_direction_to_unreal(direction: [f32; 3]) -> [f32; 3] {
    [direction[0], direction[2], direction[1]]
}

pub fn vertex_tangents(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
    indices: &[u32],
) -> Vec<[f32; 4]> {
    let mut welded: BTreeMap<([u32; 6], bool), [[f64; 3]; 2]> = BTreeMap::new();
    let mut keys: Vec<Option<([u32; 6], bool)>> = vec![None; positions.len()];
    for triangle in indices.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|i| triangle[i] as usize);
        let edge = |to: usize| [0, 1, 2].map(|i| f64::from(positions[to][i] - positions[a][i]));
        let step = |to: usize| [0, 1].map(|i| f64::from(uvs[to][i] - uvs[a][i]));
        let (first, second) = (edge(b), edge(c));
        let ([u1, v1], [u2, v2]) = (step(b), step(c));
        let area = u1 * v2 - u2 * v1;
        if area.abs() < 1e-12 {
            continue;
        }
        let along_u = [0, 1, 2].map(|i| (first[i] * v2 - second[i] * v1) / area);
        let along_v = [0, 1, 2].map(|i| (second[i] * u1 - first[i] * u2) / area);
        for vertex in [a, b, c] {
            let normal = normals[vertex].map(f64::from);
            let mirrored = dot(cross(normal, along_u), along_v) > 0.0;
            let bits = [positions[vertex], normals[vertex]];
            let key = (
                [0, 1, 2, 3, 4, 5].map(|i| bits[i / 3][i % 3].to_bits()),
                mirrored,
            );
            let [sum_u, sum_v] = welded.entry(key).or_default();
            for i in 0..3 {
                sum_u[i] += along_u[i];
                sum_v[i] += along_v[i];
            }
            keys[vertex].get_or_insert(key);
        }
    }
    keys.iter()
        .zip(normals)
        .map(|(key, normal)| {
            let Some([along_u, along_v]) = key.and_then(|key| welded.get(&key)) else {
                return [0.0, 0.0, 0.0, 1.0];
            };
            let normal = normal.map(f64::from);
            let lean = dot(normal, *along_u);
            let flat = [0, 1, 2].map(|i| along_u[i] - normal[i] * lean);
            let length = dot(flat, flat).sqrt();
            let tangent = flat.map(|v| if length > 0.0 { v / length } else { 0.0 });
            let hand = if dot(cross(normal, tangent), *along_v) > 0.0 {
                -1.0
            } else {
                1.0
            };
            [
                tangent[0] as f32,
                tangent[1] as f32,
                tangent[2] as f32,
                hand,
            ]
        })
        .collect()
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(name: &str) -> Mesh {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/gen/render_fixtures/meshes")
            .join(format!("{name}.glb"));
        Mesh::load(&path).unwrap()
    }

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
    }

    fn primitive<'a>(mesh: &'a Mesh, material: &str) -> &'a Primitive {
        mesh.primitives
            .iter()
            .find(|p| p.material == material)
            .unwrap()
    }

    fn bounds(points: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
        let mut low = points[0];
        let mut high = points[0];
        for point in points {
            low = [0, 1, 2].map(|i| low[i].min(point[i]));
            high = [0, 1, 2].map(|i| high[i].max(point[i]));
        }
        (low, high)
    }

    #[test]
    fn meshkit_axes_land_on_unreal_axes_in_centimetres() {
        let marker = fixture("marker");
        assert_eq!(marker.name, "marker");
        assert_eq!(marker.triangle_count(), 24);
        let (low, high) = bounds(&primitive(&marker, "wall").positions);
        assert!(close(low, [-50.0, -25.0, -10.0]), "{low:?}");
        assert!(close(high, [50.0, 25.0, 10.0]), "{high:?}");
        let (low, high) = bounds(&primitive(&marker, "metal").positions);
        let centre = [0, 1, 2].map(|i| (low[i] + high[i]) / 2.0);
        assert!(close(centre, [100.0, -200.0, 300.0]), "{centre:?}");
    }

    #[test]
    fn winding_agrees_with_the_stored_normals() {
        for name in ["marker", "cube", "floor"] {
            for primitive in &fixture(name).primitives {
                for triangle in primitive.indices.chunks(3) {
                    let [a, b, c] = [0, 1, 2].map(|i| primitive.positions[triangle[i] as usize]);
                    let u = [0, 1, 2].map(|i| b[i] - a[i]);
                    let v = [0, 1, 2].map(|i| c[i] - a[i]);
                    let cross = [
                        u[1] * v[2] - u[2] * v[1],
                        u[2] * v[0] - u[0] * v[2],
                        u[0] * v[1] - u[1] * v[0],
                    ];
                    let normal = primitive.normals[triangle[0] as usize];
                    let along: f32 = (0..3).map(|i| cross[i] * normal[i]).sum();
                    assert!(
                        along > 0.0,
                        "{name} {}: {cross:?} vs {normal:?}",
                        primitive.material
                    );
                }
            }
        }
    }

    #[test]
    fn reads_material_names_and_colours() {
        let marker = fixture("marker");
        let names: Vec<&str> = marker
            .primitives
            .iter()
            .map(|p| p.material.as_str())
            .collect();
        assert_eq!(names, ["metal", "wall"]);
        let wall = primitive(&marker, "wall");
        let expected = [160.0f64, 125.0, 88.0, 255.0].map(|byte| (byte / 255.0).powf(2.2) as f32);
        let expected = [expected[0], expected[1], expected[2], 1.0];
        assert!(
            wall.base_color
                .iter()
                .zip(expected)
                .all(|(a, b)| (a - b).abs() < 1e-6)
        );
        assert!(wall.uvs.iter().any(|uv| uv != &[0.0, 0.0]));
    }

    #[test]
    fn cube_sits_on_the_floor_plane() {
        let (low, high) = fixture("cube").bounds().unwrap();
        assert!(close(low, [-50.0, -50.0, 0.0]), "{low:?}");
        assert!(close(high, [50.0, 50.0, 100.0]), "{high:?}");
    }

    #[test]
    fn tangents_follow_u_and_flip_their_hand_when_the_mapping_is_mirrored() {
        let positions = [
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 1.0, 1.0],
            [0.0, 0.0, 1.0],
        ];
        let normals = [[-1.0, 0.0, 0.0]; 4];
        let indices = [0, 1, 2, 0, 2, 3];
        let plain = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        let tangents = vertex_tangents(&positions, &normals, &plain, &indices);
        for [x, y, z, hand] in tangents {
            assert_eq!([x, y, z], [0.0, 1.0, 0.0]);
            let up = cross([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]).map(|v| v * f64::from(hand));
            assert_eq!(up, [0.0, 0.0, 1.0]);
        }
        let mirrored = plain.map(|[u, v]| [1.0 - u, v]);
        let tangents = vertex_tangents(&positions, &normals, &mirrored, &indices);
        for [x, y, z, hand] in tangents {
            assert_eq!([x, y, z], [0.0, -1.0, 0.0]);
            let up = cross([-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]).map(|v| v * f64::from(hand));
            assert_eq!(up, [0.0, 0.0, 1.0]);
        }
    }

    #[test]
    fn a_mapping_with_no_area_gives_no_tangent() {
        let positions = [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 1.0]];
        let normals = [[-1.0, 0.0, 0.0]; 3];
        let tangents = vertex_tangents(&positions, &normals, &[[0.5, 0.5]; 3], &[0, 1, 2]);
        assert_eq!(tangents, [[0.0, 0.0, 0.0, 1.0]; 3]);
    }

    #[test]
    fn a_mesh_without_a_normal_texture_has_no_normal_map() {
        for name in ["marker", "cube", "floor"] {
            assert!(
                fixture(name)
                    .primitives
                    .iter()
                    .all(|p| p.normal_map.is_none())
            );
        }
    }

    #[test]
    fn rejects_files_that_are_not_glb() {
        assert!(Mesh::from_glb("x", b"not a glb").is_err());
        assert!(Mesh::load(Path::new("no/such/file.glb")).is_err());
    }
}
