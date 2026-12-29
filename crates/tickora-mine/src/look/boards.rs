use tickora_render::MeshInstance;
use tickora_render::decal::Stain;

use super::chalk::depth_at;

pub(super) const CHALK: &str = "marks/chalk";
const BOARDED: [&str; 2] = ["look_wall_boards_", "look_lagging_"];
const INK_SHARE: f64 = 0.72;
const STEP_CM: f64 = 1.0;
const SAME_BOARD_CM: f64 = 1.2;
const BEFORE_THE_BOARD_CM: f64 = 6.0;
const NARROWEST_CM: f64 = 8.0;
const CORNERS: [f64; 3] = [-0.5, 0.0, 0.5];

type Corners = [[f64; 3]; 3];

pub(super) fn is_boarded(piece: &str) -> bool {
    BOARDED.iter().any(|start| piece.starts_with(start))
}

pub(super) fn on_one_board(mut stain: Stain, wall: &MeshInstance) -> Option<Stain> {
    let faces = seen_from_the_stain(&stain, wall);
    let [wide, high, _] = stain.bounds.size;
    let [left, right] = run(&faces, wide, |along| [along, 0.0])?;
    let across = f64::midpoint(left, right);
    let [low, top] = run(&faces, high, |along| [across, along])?;
    let up = f64::midpoint(low, top);
    let narrowest = (right - left).min(top - low);
    if narrowest < NARROWEST_CM {
        return None;
    }
    let ink = narrowest.min(INK_SHARE * wide.max(high));
    let depth = front(&faces, [across, up])?;
    let is_on_the_board = |at: [f64; 2]| {
        front(&faces, at).is_some_and(|other| (other - depth).abs() < 2.0 * SAME_BOARD_CM)
    };
    let whole = CORNERS.iter().all(|x| {
        let mut rows = CORNERS.iter();
        rows.all(|y| is_on_the_board([across + x * ink, up + y * ink]))
    });
    if !whole {
        return None;
    }
    let share = (ink / (INK_SHARE * wide.max(high))).min(1.0);
    let [aside, above, _] = stain.bounds.across_up_off();
    let centre = stain.bounds.centre;
    stain.bounds.centre = [0, 1, 2].map(|at| centre[at] + aside[at] * across + above[at] * up);
    stain.bounds.size[0] *= share;
    stain.bounds.size[1] *= share;
    Some(stain)
}

fn seen_from_the_stain(stain: &Stain, wall: &MeshInstance) -> Vec<Corners> {
    let axes = stain.bounds.across_up_off();
    let model = wall.model();
    let seen = |position: [f32; 3]| {
        let [x, y, z] = position.map(f64::from);
        let placed = model.apply([x, y, z, 1.0]);
        let away = [0, 1, 2].map(|axis| placed[axis] - stain.bounds.centre[axis]);
        let along = |axis: usize| {
            (0..3)
                .map(|part| axes[axis][part] * away[part])
                .sum::<f64>()
        };
        [along(2), along(0), along(1)]
    };
    let mut faces = Vec::new();
    for part in &wall.mesh.primitives {
        let points: Vec<[f64; 3]> = part.positions.iter().map(|at| seen(*at)).collect();
        let corners = part.indices.chunks_exact(3);
        faces.extend(corners.map(|face| [0, 1, 2].map(|at| points[face[at] as usize])));
    }
    faces
}

fn front(faces: &[Corners], at: [f64; 2]) -> Option<f64> {
    (faces.iter())
        .filter_map(|corners| depth_at(corners, at))
        .filter(|off| *off < BEFORE_THE_BOARD_CM)
        .reduce(f64::max)
}

fn run(faces: &[Corners], reach: f64, at: impl Fn(f64) -> [f64; 2]) -> Option<[f64; 2]> {
    let start = front(faces, at(0.0))?;
    let end = |way: f64| {
        let (mut last, mut along) = (start, 0.0);
        while along < reach {
            match front(faces, at(way * (along + STEP_CM))) {
                Some(off) if (off - last).abs() < SAME_BOARD_CM => last = off,
                _ => break,
            }
            along += STEP_CM;
        }
        way * along
    };
    Some([end(-1.0), end(1.0)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tickora_render::decal::{DecalBox, Paints};
    use tickora_render::marks::off_surface;
    use tickora_render::{Mesh, Primitive, Rotator};

    const ROCK_BEHIND_CM: f32 = -8.0;

    fn plate(out: f32, [left, right]: [f32; 2], [low, top]: [f32; 2]) -> Primitive {
        Primitive {
            material: "look_timber".to_string(),
            base_color: [1.0; 4],
            positions: vec![
                [out, left, low],
                [out, right, low],
                [out, right, top],
                [out, left, top],
            ],
            normals: vec![[1.0, 0.0, 0.0]; 4],
            uvs: vec![[0.0; 2]; 4],
            colors: Vec::new(),
            indices: vec![0, 1, 2, 0, 2, 3],
            normal_map: None,
        }
    }

    fn wall(boards: Vec<Primitive>) -> MeshInstance {
        let behind = plate(ROCK_BEHIND_CM, [-150.0, 150.0], [0.0, 250.0]);
        let mesh = Mesh {
            name: "look_wall_boards_a".to_string(),
            primitives: [boards, vec![behind]].concat(),
        };
        MeshInstance::new(Arc::new(mesh), [0.0; 3])
    }

    fn cross(centre: [f64; 3], wide: f64) -> Stain {
        let bounds = DecalBox {
            centre,
            rotation: off_surface([1.0, 0.0, 0.0], 0.0),
            size: [wide, wide, 20.0],
        };
        Stain::new(CHALK, Paints::Covers, bounds)
    }

    fn ink([middle, size]: [f64; 2]) -> [f64; 2] {
        let half = size * INK_SHARE / 2.0;
        [middle - half, middle + half]
    }

    #[test]
    fn a_mark_over_a_gap_moves_onto_one_upright_board_and_fits_it() {
        let boards = vec![
            plate(0.0, [-21.0, -1.0], [0.0, 250.0]),
            plate(0.5, [1.0, 21.0], [0.0, 250.0]),
        ];
        let stain = cross([0.5, 4.0, 140.0], 30.0);
        let kept = on_one_board(stain, &wall(boards)).unwrap();
        let [left, right] = ink([kept.bounds.centre[1], kept.bounds.size[0]]);
        assert!(left >= 0.0 && right <= 22.0, "{left} {right}");
        assert!(right - left > 15.0, "{left} {right}");
        assert!((kept.bounds.centre[2] - 140.0).abs() < 1e-6);
    }

    #[test]
    fn a_mark_over_a_gap_moves_onto_one_level_board() {
        let boards = vec![
            plate(0.0, [-150.0, 150.0], [100.0, 118.0]),
            plate(0.0, [-150.0, 150.0], [121.0, 139.0]),
        ];
        let stain = cross([0.0, 10.0, 123.0], 26.0);
        let kept = on_one_board(stain, &wall(boards)).unwrap();
        let [low, top] = ink([kept.bounds.centre[2], kept.bounds.size[1]]);
        assert!(low >= 120.0 && top <= 140.0, "{low} {top}");
    }

    #[test]
    fn a_mark_that_fits_its_board_keeps_its_size_and_a_splinter_takes_none() {
        let broad = vec![plate(0.0, [-30.0, 30.0], [0.0, 250.0])];
        let stain = cross([0.0, 0.0, 140.0], 24.0);
        let kept = on_one_board(stain.clone(), &wall(broad)).unwrap();
        assert_eq!(kept.bounds.size, stain.bounds.size);
        let splinter = vec![plate(0.0, [-3.0, 3.0], [0.0, 250.0])];
        assert!(on_one_board(stain, &wall(splinter)).is_none());
    }

    #[test]
    fn a_turned_wall_is_measured_where_it_stands() {
        let mut turned = wall(vec![plate(0.0, [-10.0, 10.0], [0.0, 250.0])]);
        turned.rotation = Rotator::new(0.0, 90.0, 0.0);
        turned.location = [300.0, 600.0, 0.0];
        let mut stain = cross([306.0, 600.0, 140.0], 30.0);
        stain.bounds.rotation = off_surface([0.0, 1.0, 0.0], 0.0);
        let kept = on_one_board(stain, &turned).unwrap();
        let [low, high] = ink([kept.bounds.centre[0], kept.bounds.size[0]]);
        assert!(low >= 289.0 && high <= 311.0, "{low} {high}");
    }

    #[test]
    fn only_walls_of_boards_and_lagging_are_measured() {
        assert!(is_boarded("look_wall_boards_c") && is_boarded("look_lagging_old_half_a"));
        assert!(!is_boarded("look_set_new_a") && !is_boarded("look_wall_brick_a"));
    }
}
