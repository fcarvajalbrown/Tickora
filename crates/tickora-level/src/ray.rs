use tickora_render::math::Vec3;
use tickora_render::{Mesh, MeshInstance};

const EDGE_SLACK: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ray {
    pub from: Vec3,
    pub step: Vec3,
}

pub(crate) fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn minus(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn along(from: Vec3, step: Vec3, times: f64) -> Vec3 {
    [0, 1, 2].map(|axis| from[axis] + step[axis] * times)
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

impl Ray {
    pub fn at(&self, times: f64) -> Vec3 {
        along(self.from, self.step, times)
    }

    pub fn seen_from(&self, instance: &MeshInstance) -> Ray {
        let axes = instance.rotation.axes();
        let inward = |v: Vec3| axes.map(|axis| dot(axis, v) / instance.scale);
        Ray {
            from: inward(minus(self.from, instance.location)),
            step: inward(self.step),
        }
    }

    pub fn meets_box(&self, (low, high): ([f32; 3], [f32; 3]), nearest: f64) -> bool {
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

    pub fn meets_triangle(&self, [a, b, c]: [Vec3; 3]) -> Option<f64> {
        let (first, second) = (minus(b, a), minus(c, a));
        let across = cross(self.step, second);
        let facing = dot(first, across);
        if facing == 0.0 {
            return None;
        }
        let from_corner = minus(self.from, a);
        let u = dot(from_corner, across) / facing;
        if !(-EDGE_SLACK..=1.0 + EDGE_SLACK).contains(&u) {
            return None;
        }
        let turned = cross(from_corner, first);
        let v = dot(self.step, turned) / facing;
        if v < -EDGE_SLACK || u + v > 1.0 + EDGE_SLACK {
            return None;
        }
        Some(dot(second, turned) / facing)
    }

    pub fn meets_mesh(&self, mesh: &Mesh, nearest: f64) -> Option<f64> {
        let mut closest: Option<f64> = None;
        for part in &mesh.primitives {
            for corners in part.indices.chunks_exact(3) {
                let corners =
                    [0, 1, 2].map(|corner| part.positions[corners[corner] as usize].map(f64::from));
                let met = self.meets_triangle(corners).filter(|t| *t >= nearest);
                if let Some(t) = met {
                    closest = Some(closest.map_or(t, |known| known.min(t)));
                }
            }
        }
        closest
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
    fn a_flat_box_is_met_and_one_behind_is_not() {
        let flat = ([100.0, -5.0, -5.0], [100.0, 5.0, 5.0]);
        assert!(towards(0.0, 0.0).meets_box(flat, 0.0));
        assert!(!towards(6.0, 0.0).meets_box(flat, 0.0));
        assert!(!towards(0.0, 0.0).meets_box(flat, 60.0));
    }
}
