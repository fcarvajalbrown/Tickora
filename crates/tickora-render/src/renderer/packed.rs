use std::ops::Range;

use crate::math::{Mat4, Vec3};
use crate::mesh::Primitive;
use crate::scene3::{self, Material, MeshInstance};

pub(super) const POSITION_BYTES: u64 = 12;
pub(super) const SHADING_BYTES: u64 = 24;
pub(super) const INDEX_BYTES: u64 = 4;
pub(super) const PLACED_BYTES: u64 = 144;
pub(super) const CASTER_BYTES: u64 = 112;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Shape {
    pub vertices: u64,
    pub indices: u64,
    pub bumped: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Parts {
    pub positions: Range<u64>,
    pub shading: Range<u64>,
    pub tangents: Range<u64>,
    pub indices: Range<u64>,
}

impl Shape {
    pub(super) fn of(primitive: &Primitive, lines: bool) -> Shape {
        Shape {
            vertices: primitive.positions.len() as u64,
            indices: if lines {
                scene3::edge_indices(&primitive.indices).len() as u64
            } else {
                primitive.indices.len() as u64
            },
            bumped: primitive.normal_map.is_some(),
        }
    }

    pub(super) fn parts(&self, start: u64) -> Parts {
        let shading = start + self.vertices * POSITION_BYTES;
        let tangents = shading + self.vertices * SHADING_BYTES;
        let bumped = u64::from(self.bumped);
        let indices = tangents + bumped * self.vertices * scene3::TANGENT_SIZE;
        Parts {
            positions: start..shading,
            shading: shading..tangents,
            tangents: tangents..indices,
            indices: indices..indices + self.indices * INDEX_BYTES,
        }
    }
}

fn put(bytes: &mut Vec<u8>, values: impl IntoIterator<Item = f32>) {
    for value in values {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
}

fn put_whole<const FLOATS: usize>(bytes: &mut Vec<u8>, values: &[[f32; FLOATS]]) {
    for value in values {
        bytes.extend_from_slice(value.map(f32::to_le_bytes).as_flattened());
    }
}

pub(super) fn mesh_bytes(primitive: &Primitive, lines: bool) -> Vec<u8> {
    let whole = Shape::of(primitive, lines).parts(0).indices.end;
    let mut bytes = Vec::with_capacity(whole as usize);
    put_whole(&mut bytes, &primitive.positions);
    for at in 0..primitive.positions.len() {
        let ([nx, ny, nz], [u, v]) = (primitive.normals[at], primitive.uvs[at]);
        let mut corner = [[0; 4]; SHADING_BYTES as usize / 4];
        corner[..5].copy_from_slice(&[nx, ny, nz, u, v].map(f32::to_le_bytes));
        corner[5] = primitive.color_at(at);
        bytes.extend_from_slice(corner.as_flattened());
    }
    if let Some(map) = &primitive.normal_map {
        put_whole(&mut bytes, &map.tangents);
    }
    let edges;
    let indices = if lines {
        edges = scene3::edge_indices(&primitive.indices);
        &edges
    } else {
        &primitive.indices
    };
    for index in indices {
        bytes.extend_from_slice(&index.to_le_bytes());
    }
    bytes
}

fn model_rows(model: &Mat4) -> impl Iterator<Item = f32> {
    let [x, y, z, _] = model.rows();
    [x, y, z].into_iter().flatten().map(|value| value as f32)
}

pub(super) fn placed_bytes(
    bytes: &mut Vec<u8>,
    instance: &MeshInstance,
    model: &Mat4,
    primitive: &Primitive,
    material: &Material,
) {
    let size = instance.scale.abs();
    let bump = primitive.normal_map.as_ref().map_or(0.0, |map| map.scale);
    let bump = if size > 0.0 {
        (f64::from(bump) / size) as f32
    } else {
        0.0
    };
    let hand = if instance.scale < 0.0 { -1.0 } else { 1.0 };
    put(bytes, model_rows(model));
    put(bytes, instance.color.unwrap_or(primitive.base_color));
    bytes.extend_from_slice(&material.bytes());
    put(bytes, [bump, hand, material.depth, 0.0]);
}

pub(super) fn caster_bytes(bytes: &mut Vec<u8>, model: &Mat4, light: &Mat4, lamp: Vec3) {
    let mut from_the_lamp = model.rows();
    for (row, at) in from_the_lamp.iter_mut().zip(lamp) {
        row[3] -= at;
    }
    let [x, y, z] = lamp;
    let mut rows = light.rows();
    for (row, at_the_lamp) in rows.iter_mut().zip(light.apply([x, y, z, 1.0])) {
        row[3] = at_the_lamp;
    }
    put(bytes, model_rows(&Mat4::from_rows(from_the_lamp)));
    put(bytes, rows.into_iter().flatten().map(|value| value as f32));
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::light::shadow_depth;
    use crate::mesh::NormalMap;
    use crate::{Image, Mesh, Rotator, SpotLight};

    fn floats(bytes: &[u8]) -> Vec<f32> {
        bytes
            .chunks_exact(4)
            .map(|four| f32::from_le_bytes([four[0], four[1], four[2], four[3]]))
            .collect()
    }

    fn leaf() -> Primitive {
        Primitive {
            material: "leaf".to_string(),
            base_color: [0.1, 0.2, 0.3, 1.0],
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            indices: vec![0, 1, 2, 0, 2, 3],
            colors: Vec::new(),
            normal_map: Some(NormalMap {
                image: Arc::new(Image::new(1, 1, vec![128, 128, 255, 255]).unwrap()),
                scale: 0.5,
                tangents: vec![[1.0, 0.0, 0.0, -1.0]; 4],
            }),
        }
    }

    #[test]
    fn the_parts_of_a_mesh_follow_each_other_and_cover_its_bytes() {
        for lines in [false, true] {
            for (bumped, painted) in [(false, false), (false, true), (true, false), (true, true)] {
                let mut primitive = leaf();
                if painted {
                    primitive.colors = vec![[0; 4], [10, 20, 30, 40], [0; 4], [0; 4]];
                }
                if !bumped {
                    primitive.normal_map = None;
                }
                let bytes = mesh_bytes(&primitive, lines);
                let shape = Shape::of(&primitive, lines);
                let parts = shape.parts(100);
                assert_eq!(parts.positions.start, 100);
                assert_eq!(parts.positions.end, parts.shading.start);
                assert_eq!(parts.shading.end, parts.tangents.start);
                assert_eq!(parts.tangents.end, parts.indices.start);
                assert_eq!(parts.indices.end, 100 + bytes.len() as u64);
                assert_eq!(parts.tangents.is_empty(), !bumped);
                assert_eq!(shape.indices, if lines { 10 } else { 6 });
                let from = parts.shading.start as usize - 100;
                let second = &bytes[from + SHADING_BYTES as usize..][..SHADING_BYTES as usize];
                assert_eq!(floats(second)[..5], [0.0, 0.0, 1.0, 1.0, 0.0]);
                let wanted = if painted { [10, 20, 30, 40] } else { [255; 4] };
                assert_eq!(second[20..], wanted);
            }
        }
    }

    #[test]
    fn a_placed_mesh_carries_its_place_colour_material_and_bump() {
        let mesh = Arc::new(Mesh {
            name: "leaf".to_string(),
            primitives: vec![leaf()],
        });
        let mut instance = MeshInstance::new(mesh.clone(), [10.0, 20.0, 30.0]);
        instance.rotation = Rotator {
            yaw: 90.0,
            ..Rotator::default()
        };
        instance.scale = -2.0;
        let material = Material {
            specular: [0.4, 0.5, 0.6],
            ..Material::default()
        };
        let model = instance.model();
        let mut bytes = Vec::new();
        placed_bytes(
            &mut bytes,
            &instance,
            &model,
            &mesh.primitives[0],
            &material,
        );
        assert_eq!(bytes.len() as u64, PLACED_BYTES);
        let values = floats(&bytes);
        assert_eq!([values[3], values[7], values[11]], [10.0, 20.0, 30.0]);
        assert_eq!(values[4], -2.0);
        assert_eq!(values[12..16], [0.1, 0.2, 0.3, 1.0]);
        assert_eq!(values[16..19], [0.4, 0.5, 0.6]);
        assert_eq!(values[32..34], [0.25, -1.0]);
        instance.scale = 0.0;
        instance.color = Some([1.0; 4]);
        let mut flat = Vec::new();
        placed_bytes(
            &mut flat,
            &instance,
            &instance.model(),
            &mesh.primitives[0],
            &material,
        );
        assert_eq!(floats(&flat)[12..16], [1.0; 4]);
        assert_eq!(floats(&flat)[32..34], [0.0, 1.0]);
        let mut caster = Vec::new();
        caster_bytes(&mut caster, &model, &Mat4::IDENTITY, [0.0; 3]);
        assert_eq!(caster.len() as u64, CASTER_BYTES);
        assert_eq!(caster[..48], bytes[..48]);
    }

    #[test]
    fn a_caster_far_from_the_middle_of_the_level_keeps_the_depth_of_its_lamp() {
        let mut spot = SpotLight::new([-1_800.0, -250.0, 50.0], Rotator::default());
        spot.attenuation_radius = 600.0;
        let model = Mat4::from_rows([
            [1.0, 0.0, 0.0, -1_500.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]);
        let projection = spot.shadow_projection();
        let mut bytes = Vec::new();
        caster_bytes(&mut bytes, &model, &projection, spot.location);
        let values = floats(&bytes);
        let world = [values[3], values[7], values[11], 1.0];
        let along = |row: &[f32]| row.iter().zip(world).map(|(a, b)| a * b).sum::<f32>();
        let depth = along(&values[20..24]) / along(&values[24..28]);
        let wanted = shadow_depth(300.0, spot.near_plane, spot.attenuation_radius);
        assert!(
            (f64::from(depth) - wanted).abs() < 1.2e-7,
            "{depth} {wanted}"
        );
    }
}
