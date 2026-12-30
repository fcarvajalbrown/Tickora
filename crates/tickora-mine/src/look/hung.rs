use std::f64::consts::TAU;
use std::sync::Arc;

use tickora_render::Mesh;
use tickora_render::mesh::Primitive;

use super::gallery::Normals;

pub(super) const ROUND_WITHIN_CM: f64 = 700.0;
const BULB_SIDES: u32 = 24;
const PICTURES_ROUND: f64 = 2.0;
const PICTURE_CM: f64 = 55.0;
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
    pub(super) bulb: Arc<Mesh>,
}

pub(super) fn round(old_bulb: &Mesh, normals: &Normals) -> Hung {
    let mut bulb = Mesh {
        name: "hung_bulb".to_string(),
        primitives: vec![turned(&old_bulb.primitives[0], &BULB_CM, BULB_SIDES)],
    };
    normals.dress(&mut bulb);
    Hung {
        bulb: Arc::new(bulb),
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
    use super::super::{assets, near};
    use super::*;

    const HALF_A_PIXEL_AT_ONE_METRE_CM: f64 = 0.045;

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
        for mesh in [&near::near().shade, &gallery.hung.bulb] {
            let corner = corner_cm(mesh);
            assert!(corner < HALF_A_PIXEL_AT_ONE_METRE_CM, "{corner}");
        }
        for old in [&gallery.lamp, &gallery.lamp_bulb] {
            assert!(corner_cm(old) > HALF_A_PIXEL_AT_ONE_METRE_CM);
        }
    }

    #[test]
    fn the_enamel_faces_the_bulb_and_is_darker_at_the_rim() {
        let lining = &near::near().shade_lining.primitives[0];
        for (at, normal) in lining.positions.iter().zip(&lining.normals) {
            assert!(at[0] * normal[0] + at[1] * normal[1] < 0.0);
        }
        let tone_at = |lowest: bool| {
            let ends = lining.positions.iter().map(|at| at[2]);
            let end = if lowest {
                ends.fold(f32::MAX, f32::min)
            } else {
                -10.0
            };
            let corners = lining.positions.iter().zip(&lining.colors);
            let near = corners.min_by(|one, other| {
                let away = |at: &[f32; 3]| (at[2] - end).abs();
                away(one.0).total_cmp(&away(other.0))
            });
            near.unwrap().1[0]
        };
        assert!(tone_at(false) > tone_at(true));
    }

    #[test]
    fn the_round_bulb_faces_out_and_is_cheap() {
        let gallery = &assets().gallery;
        let bulb = &gallery.hung.bulb;
        assert_eq!(
            winds_outwards(&bulb.primitives[0]),
            winds_outwards(&gallery.lamp.primitives[0])
        );
        assert!(bulb.triangle_count() < 1_100, "{}", bulb.triangle_count());
    }
}
