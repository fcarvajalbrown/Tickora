use tickora_render::math::Vec3;
use tickora_render::{Mesh, MeshInstance, Primitive};

const EDGE_SLACK: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub from: Vec3,
    pub step: Vec3,
}

pub fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn minus(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn along(from: Vec3, step: Vec3, times: f64) -> Vec3 {
    [0, 1, 2].map(|axis| from[axis] + step[axis] * times)
}

pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn triangle_normal(corners: [Vec3; 3]) -> Vec3 {
    cross(minus(corners[1], corners[0]), minus(corners[2], corners[1]))
}

impl Ray {
    pub fn at(&self, times: f64) -> Vec3 {
        along(self.from, self.step, times)
    }

    pub(crate) fn seen_from(&self, instance: &MeshInstance) -> Ray {
        let axes = instance.rotation.axes();
        let inward = |v: Vec3| axes.map(|axis| dot(axis, v) / instance.scale);
        Ray {
            from: inward(minus(self.from, instance.location)),
            step: inward(self.step),
        }
    }

    pub fn meets_plane(&self, point: Vec3, normal: Vec3) -> Option<Vec3> {
        let approach = dot(normal, self.step);
        let times = dot(normal, minus(point, self.from)) / approach;
        (approach != 0.0 && times > 0.0).then(|| self.at(times))
    }

    pub(crate) fn meets_box(&self, (low, high): ([f32; 3], [f32; 3]), nearest: f64) -> bool {
        let (mut entry, mut exit) = (nearest, f64::INFINITY);
        for axis in 0..3 {
            let sides = [low[axis], high[axis]].map(|side| f64::from(side) - self.from[axis]);
            if self.step[axis] == 0.0 {
                if sides[0] > 0.0 || sides[1] < 0.0 {
                    return false;
                }
                continue;
            }
            let [one, other] = sides.map(|side| side / self.step[axis]);
            entry = entry.max(one.min(other));
            exit = exit.min(one.max(other));
        }
        entry <= exit + EDGE_SLACK * exit.abs()
    }

    pub(crate) fn meets_triangle(&self, corners: [Vec3; 3]) -> Option<f64> {
        let sides = [0, 1, 2].map(|i| minus(corners[(i + 1) % 3], corners[i]));
        let normal = triangle_normal(corners);
        let approach = dot(normal, self.step);
        if approach == 0.0 {
            return None;
        }
        let times = dot(normal, minus(corners[0], self.from)) / approach;
        let met = self.at(times);
        let slack = EDGE_SLACK * dot(normal, normal);
        let inside = [0, 1, 2]
            .iter()
            .all(|&i| dot(normal, cross(sides[i], minus(met, corners[i]))) >= -slack);
        inside.then_some(times)
    }

    fn meetings(&self, mesh: &Mesh, nearest: f64) -> impl Iterator<Item = (f64, [Vec3; 3])> {
        let parts = mesh.primitives.iter();
        parts.flat_map(move |part| self.meetings_of(part, nearest))
    }

    fn meetings_of(
        &self,
        part: &Primitive,
        nearest: f64,
    ) -> impl Iterator<Item = (f64, [Vec3; 3])> {
        part.indices
            .chunks_exact(3)
            .filter_map(|corners| {
                let corners =
                    [0, 1, 2].map(|corner| part.positions[corners[corner] as usize].map(f64::from));
                Some((self.meets_triangle(corners)?, corners))
            })
            .filter(move |(times, _)| *times >= nearest)
    }

    pub(crate) fn meets_part<'a>(&self, mesh: &'a Mesh, nearest: f64) -> Option<(f64, &'a str)> {
        let parts = mesh.primitives.iter().filter_map(|part| {
            let times = self.meetings_of(part, nearest).map(|(times, _)| times);
            Some((times.min_by(f64::total_cmp)?, part.material.as_str()))
        });
        parts.min_by(|(one, _), (other, _)| one.total_cmp(other))
    }

    pub(crate) fn meets_mesh(&self, mesh: &Mesh, nearest: f64) -> Option<f64> {
        let times = self.meetings(mesh, nearest).map(|(times, _)| times);
        times.min_by(f64::total_cmp)
    }

    pub(crate) fn meets_side(&self, mesh: &Mesh, nearest: f64) -> Option<(f64, Vec3)> {
        self.meetings(mesh, nearest)
            .min_by(|(one, _), (other, _)| one.total_cmp(other))
            .map(|(times, corners)| (times, triangle_normal(corners)))
    }

    pub(crate) fn meets_mesh_before(&self, mesh: &Mesh, nearest: f64, farthest: f64) -> bool {
        self.meetings(mesh, nearest)
            .any(|(times, _)| times < farthest)
    }

    pub(crate) fn meets_ball_before(&self, centre: Vec3, radius: f64, farthest: f64) -> bool {
        let to_centre = minus(centre, self.from);
        let length = dot(self.step, self.step);
        let nearest = dot(to_centre, self.step) / length;
        let off = minus(centre, self.at(nearest));
        dot(off, off) <= radius * radius && nearest - radius / length.sqrt() < farthest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CORNERS: [Vec3; 3] = [[100.0, 0.0, 0.0], [100.0, 10.0, 0.0], [100.0, 0.0, 10.0]];

    fn towards(y: f64, z: f64) -> Ray {
        Ray {
            from: [0.0, y, z],
            step: [2.0, 0.0, 0.0],
        }
    }

    #[test]
    fn a_triangle_is_met_from_both_sides_and_on_its_edges() {
        assert_eq!(towards(2.0, 2.0).meets_triangle(CORNERS), Some(50.0));
        assert_eq!(towards(5.0, 5.0).meets_triangle(CORNERS), Some(50.0));
        assert_eq!(towards(6.0, 6.0).meets_triangle(CORNERS), None);
        assert_eq!(towards(-0.1, 2.0).meets_triangle(CORNERS), None);
        let back = Ray {
            from: [200.0, 2.0, 2.0],
            step: [-1.0, 0.0, 0.0],
        };
        assert_eq!(back.meets_triangle(CORNERS), Some(100.0));
        let beside = Ray {
            from: [100.0, -5.0, 2.0],
            step: [0.0, 1.0, 0.0],
        };
        assert_eq!(beside.meets_triangle(CORNERS), None);
    }

    #[test]
    fn a_tilted_triangle_is_met_inside_and_not_past_any_side() {
        let corners: [Vec3; 3] = [[3.0, -4.0, 1.0], [9.0, 5.0, -2.0], [-1.0, 6.0, 8.0]];
        let towards = |shares: Vec3| {
            let target =
                [0, 1, 2].map(|axis| (0..3).map(|i| shares[i] * corners[i][axis]).sum::<f64>());
            let from = [40.0, -30.0, 50.0];
            Ray {
                from,
                step: minus(target, from),
            }
        };
        for one in -4..=14 {
            for two in -4..=14 {
                let shares = [
                    f64::from(one) / 10.0 + 0.003,
                    f64::from(two) / 10.0 + 0.003,
                    f64::from(10 - one - two) / 10.0 - 0.006,
                ];
                let met = towards(shares).meets_triangle(corners);
                assert_eq!(
                    met.is_some(),
                    shares.iter().all(|&share| share > 0.0),
                    "{shares:?}"
                );
                assert!(met.is_none_or(|times| (times - 1.0).abs() < 1e-9));
            }
        }
    }

    #[test]
    fn a_plane_is_met_only_ahead() {
        let ahead = towards(3.0, 4.0).meets_plane([50.0, 9.0, 9.0], [1.0, 0.0, 0.0]);
        assert_eq!(ahead, Some([50.0, 3.0, 4.0]));
        let behind = towards(3.0, 4.0).meets_plane([-50.0, 9.0, 9.0], [1.0, 0.0, 0.0]);
        assert_eq!(behind, None);
        let beside = towards(3.0, 4.0).meets_plane([50.0, 9.0, 9.0], [0.0, 1.0, 0.0]);
        assert_eq!(beside, None);
    }

    #[test]
    fn a_flat_box_is_met_and_one_behind_is_not() {
        let flat = ([100.0, -5.0, -5.0], [100.0, 5.0, 5.0]);
        assert!(towards(0.0, 0.0).meets_box(flat, 0.0));
        assert!(!towards(6.0, 0.0).meets_box(flat, 0.0));
        assert!(!towards(0.0, 0.0).meets_box(flat, 60.0));
    }
}
