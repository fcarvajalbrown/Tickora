use std::f64::consts::TAU;
use std::sync::Arc;

use tickora_render::Mesh;
use tickora_render::mesh::Primitive;

use super::gallery::Normals;

pub(super) const ROUND_WITHIN_CM: f64 = 700.0;
const SHADE_SIDES: u32 = 48;
const BULB_SIDES: u32 = 24;
const PICTURES_ROUND: f64 = 2.0;
const PICTURE_CM: f64 = 55.0;
const SHADE_CM: [[f64; 2]; 11] = [
    [2.6, -0.8],
    [3.4, -6.0],
    [7.9, -11.2],
    [16.9, -17.7],
    [17.6, -18.0],
    [18.0, -18.6],
    [17.8, -19.1],
    [17.3, -19.3],
    [16.8, -19.1],
    [16.5, -18.6],
    [16.7, -18.1],
];
const LINING_CM: [[f64; 2]; 7] = [
    [15.3, -18.7],
    [13.4, -17.2],
    [10.2, -14.7],
    [6.5, -11.6],
    [4.5, -9.1],
    [2.3, -6.3],
    [1.9, -1.6],
];
const BULB_CM: [[f64; 2]; 14] = [
    [1.3, -0.9],
    [1.35, -2.0],
    [1.5, -2.9],
    [1.9, -3.8],
    [2.5, -4.7],
    [3.0, -5.6],
    [3.25, -6.5],
    [3.3, -7.2],
    [3.1, -8.2],
    [2.65, -9.1],
    [2.05, -9.8],
    [1.35, -10.25],
    [0.65, -10.45],
    [0.0, -10.5],
];

pub(super) struct Hung {
    pub(super) shade: Arc<Mesh>,
    pub(super) lining: Arc<Mesh>,
    pub(super) bulb: Arc<Mesh>,
}

pub(super) fn round(old_shade: &Mesh, old_bulb: &Mesh, normals: &Normals) -> Hung {
    let made = |name: &str, old: &Mesh, profile: &[[f64; 2]], sides: u32| {
        let mut mesh = Mesh {
            name: name.to_string(),
            primitives: vec![turned(&old.primitives[0], profile, sides)],
        };
        normals.dress(&mut mesh);
        Arc::new(mesh)
    };
    Hung {
        shade: made("hung_shade", old_shade, &SHADE_CM, SHADE_SIDES),
        lining: made("hung_lining", old_bulb, &LINING_CM, SHADE_SIDES),
        bulb: made("hung_bulb", old_bulb, &BULB_CM, BULB_SIDES),
    }
}

fn turned(like: &Primitive, profile: &[[f64; 2]], sides: u32) -> Primitive {
    let mut made = Primitive {
        material: like.material.clone(),
        base_color: like.base_color,
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        colors: Vec::new(),
        indices: Vec::new(),
        normal_map: None,
    };
    let mut along = 0.0;
    for (row, &[out, high]) in profile.iter().enumerate() {
        let [before, after] = [row.max(1) - 1, (row + 1).min(profile.len() - 1)];
        let [across, down] = [0, 1].map(|i| profile[after][i] - profile[before][i]);
        let long = across.hypot(down).max(1e-9);
        if row > 0 {
            along += (out - profile[row - 1][0]).hypot(high - profile[row - 1][1]);
        }
        for side in 0..=sides {
            let part = f64::from(side) / f64::from(sides);
            let (sin, cos) = (TAU * part).sin_cos();
            made.positions
                .push([out * cos, out * sin, high].map(|v| v as f32));
            let facing = [-down / long * cos, -down / long * sin, across / long];
            made.normals.push(facing.map(|v| v as f32));
            made.uvs
                .push([part * PICTURES_ROUND, along / PICTURE_CM].map(|v| v as f32));
        }
    }
    let row_of = sides + 1;
    let flips = !winds_outwards(like);
    for row in 0..profile.len() as u32 - 1 {
        for side in 0..sides {
            let near = row * row_of + side;
            let far = near + row_of;
            for [a, b, c] in [[near, far, far + 1], [near, far + 1, near + 1]] {
                let face = if flips { [a, c, b] } else { [a, b, c] };
                made.indices.extend(face);
            }
        }
    }
    made
}

fn winds_outwards(part: &Primitive) -> bool {
    let outwards = part.indices.chunks_exact(3).map(|face| {
        let [a, b, c] = [0, 1, 2].map(|corner| part.positions[face[corner] as usize]);
        let [u, v] = [b, c].map(|to| [0, 1, 2].map(|i| to[i] - a[i]));
        let normal = part.normals[face[0] as usize];
        (u[1] * v[2] - u[2] * v[1]) * normal[0]
            + (u[2] * v[0] - u[0] * v[2]) * normal[1]
            + (u[0] * v[1] - u[1] * v[0]) * normal[2]
    });
    outwards.sum::<f32>() > 0.0
}

#[cfg(test)]
mod tests {
    use super::super::assets;
    use super::*;

    const HALF_A_PIXEL_AT_ONE_METRE_CM: f64 = 0.045;
    const KIT_RIM_CM: [f64; 2] = [17.5, -18.8];
    const KIT_INSIDE_CM: [[f64; 2]; 4] = [[17.0, -18.8], [16.0, -18.0], [7.3, -11.5], [2.9, -6.0]];

    fn corner_cm(mesh: &Mesh) -> f64 {
        let widest = mesh.primitives[0].positions.iter();
        let ring = widest.fold([0.0_f64; 2], |[most, high], at| {
            let out = f64::from(at[0]).hypot(f64::from(at[1]));
            if out > most + 1e-3 {
                [out, f64::from(at[2])]
            } else {
                [most, high]
            }
        });
        let mut turns: Vec<f64> = (mesh.primitives[0].positions.iter())
            .filter(|at| (f64::from(at[2]) - ring[1]).abs() < 1e-3)
            .filter(|at| f64::from(at[0]).hypot(f64::from(at[1])) > ring[0] - 1e-2)
            .map(|at| f64::from(at[1]).atan2(f64::from(at[0])))
            .collect();
        turns.sort_by(f64::total_cmp);
        let round = turns[0] + TAU;
        turns.push(round);
        let widest = (turns.windows(2).map(|pair| pair[1] - pair[0])).fold(0.0, f64::max);
        ring[0] * (1.0 - (widest / 2.0).cos())
    }

    #[test]
    fn a_hanging_lamp_shows_no_corner_at_one_metre() {
        let gallery = &assets().gallery;
        for mesh in [&gallery.hung.shade, &gallery.hung.bulb] {
            let corner = corner_cm(mesh);
            assert!(corner < HALF_A_PIXEL_AT_ONE_METRE_CM, "{corner}");
        }
        for old in [&gallery.lamp, &gallery.lamp_bulb] {
            assert!(corner_cm(old) > HALF_A_PIXEL_AT_ONE_METRE_CM);
        }
    }

    #[test]
    fn the_enamel_inside_a_shade_lies_before_the_kits_own_and_faces_the_bulb() {
        for [out, high] in LINING_CM.iter().filter(|at| at[1] < -6.0) {
            let piece = KIT_INSIDE_CM
                .windows(2)
                .find(|pair| (pair[0][1]..=pair[1][1]).contains(high))
                .unwrap();
            let part = (high - piece[0][1]) / (piece[1][1] - piece[0][1]);
            let kit = piece[0][0] + (piece[1][0] - piece[0][0]) * part;
            assert!(*out < kit - 0.3, "{out} at {high}, the kit's is {kit}");
        }
        let lining = &assets().gallery.hung.lining.primitives[0];
        for (at, normal) in lining.positions.iter().zip(&lining.normals) {
            assert!(at[0] * normal[0] + at[1] * normal[1] < 0.0);
        }
    }

    #[test]
    fn the_round_shade_hides_the_rim_of_the_kits_own_and_faces_out() {
        let gallery = &assets().gallery;
        let [out, high] = KIT_RIM_CM;
        let bead = &SHADE_CM[4..];
        let end = |axis: usize, start: f64, of: fn(f64, f64) -> f64| {
            bead.iter().map(|at| at[axis]).fold(start, of)
        };
        assert!(end(0, 0.0, f64::max) > out);
        assert!(end(1, 0.0, f64::min) < high);
        for mesh in [&gallery.hung.shade, &gallery.hung.bulb] {
            let part = &mesh.primitives[0];
            assert_eq!(
                winds_outwards(part),
                winds_outwards(&gallery.lamp.primitives[0])
            );
            assert!(mesh.triangle_count() < 1_100, "{}", mesh.triangle_count());
        }
    }
}
