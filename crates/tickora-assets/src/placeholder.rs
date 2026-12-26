use std::sync::{Arc, LazyLock};

use tickora_render::{Mesh, Primitive};

const NAME: &str = "placeholder";
const HALF_SIDE_CM: f32 = 50.0;
const SQUARES: usize = 4;
const LOUD: [f32; 4] = [4.0, 0.0, 4.0, 1.0];
const DARK: [f32; 4] = [0.02, 0.0, 0.02, 1.0];

static MESH: LazyLock<Arc<Mesh>> = LazyLock::new(|| Arc::new(cube()));

pub fn placeholder() -> Arc<Mesh> {
    MESH.clone()
}

fn cube() -> Mesh {
    let part = |name: &str, base_color| Primitive {
        material: format!("{NAME} {name}"),
        base_color,
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        indices: Vec::new(),
        colors: Vec::new(),
        normal_map: None,
    };
    let mut parts = [part("dark", DARK), part("loud", LOUD)];
    for side in 0..6 {
        for square in 0..SQUARES * SQUARES {
            let (column, row) = (square % SQUARES, square / SQUARES);
            add_square(&mut parts[(column + row + side) % 2], side, [column, row]);
        }
    }
    Mesh {
        name: NAME.to_string(),
        primitives: parts.into(),
    }
}

fn add_square(part: &mut Primitive, side: usize, square: [usize; 2]) {
    let axis = side % 3;
    let outward = if side < 3 { 1.0 } else { -1.0 };
    let first = part.positions.len() as u32;
    for corner in [[0, 0], [1, 0], [1, 1], [0, 1]] {
        let [u, v] = [0, 1].map(|i| {
            let step = (square[i] + corner[i]) as f32 / SQUARES as f32;
            (step * 2.0 - 1.0) * HALF_SIDE_CM
        });
        let mut position = [0.0; 3];
        position[axis] = outward * HALF_SIDE_CM;
        position[(axis + 1) % 3] = u;
        position[(axis + 2) % 3] = v;
        position[2] += HALF_SIDE_CM;
        let mut normal = [0.0; 3];
        normal[axis] = outward;
        part.positions.push(position);
        part.normals.push(normal);
        part.uvs.push([0.0, 0.0]);
    }
    let corners = if outward > 0.0 {
        [0, 1, 2, 0, 2, 3]
    } else {
        [0, 2, 1, 0, 3, 2]
    };
    part.indices.extend(corners.map(|corner| first + corner));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_placeholder_is_a_closed_metre_cube_on_the_floor_that_faces_outward() {
        let mesh = placeholder();
        assert_eq!(
            mesh.bounds(),
            Some(([-50.0, -50.0, 0.0], [50.0, 50.0, 100.0]))
        );
        assert_eq!(mesh.triangle_count(), 6 * SQUARES * SQUARES * 2);
        for part in &mesh.primitives {
            for corners in part.indices.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|i| part.positions[corners[i] as usize]);
                let [u, v] = [b, c].map(|to| [0, 1, 2].map(|i| to[i] - a[i]));
                let cross = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                let normal = part.normals[corners[0] as usize];
                assert!((0..3).map(|i| cross[i] * normal[i]).sum::<f32>() > 0.0);
            }
        }
    }
}
