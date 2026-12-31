use crate::math::{Mat4, Vec3};
use crate::mesh::Primitive;

pub(crate) const MOST_PANES: usize = 64;
const THIN_SHARE: f64 = 0.125;
const DOUBLED_CM: f64 = 0.01;
const LEANING: f64 = 0.5;
const SLACK_CM: f64 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Faces {
    Once,
    Doubled,
    Around { outward: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Plane {
    normal: Vec3,
    along: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shape {
    low: Vec3,
    high: Vec3,
    plane: Option<Plane>,
    pub faces: Faces,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pane {
    pub corners: [Vec3; 8],
    plane: Option<Plane>,
    is_before: bool,
    away: f64,
}

pub(crate) fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn less(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn more(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn long(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

pub(crate) fn unit(a: Vec3) -> Option<Vec3> {
    let length = long(a);
    (length > 1e-12).then(|| a.map(|part| part / length))
}

struct Leaning {
    first: Option<Vec3>,
    sum: Vec3,
    area: f64,
    along_the_normals: f64,
}

impl Leaning {
    fn of(primitive: &Primitive) -> Leaning {
        let mut found = Leaning {
            first: None,
            sum: [0.0; 3],
            area: 0.0,
            along_the_normals: 0.0,
        };
        for corners in primitive.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|at| corners[at] as usize);
            let place = |at: usize| primitive.positions[at].map(f64::from);
            let normal = |at: usize| primitive.normals[at].map(f64::from);
            let wound = cross(less(place(b), place(a)), less(place(c), place(a)));
            found.first = found.first.or_else(|| unit(wound));
            found.sum = more(found.sum, wound);
            found.area += long(wound);
            found.along_the_normals += dot(wound, more(normal(a), more(normal(b), normal(c))));
        }
        found
    }
}

impl Shape {
    pub(crate) fn of(primitive: &Primitive) -> Option<Shape> {
        let points = || primitive.positions.iter().map(|it| it.map(f64::from));
        let start = points().next().filter(|_| primitive.indices.len() >= 3)?;
        let (low, high) = points().fold((start, start), |(low, high), point| {
            (
                [0, 1, 2].map(|axis| f64::min(low[axis], point[axis])),
                [0, 1, 2].map(|axis| f64::max(high[axis], point[axis])),
            )
        });
        let leaning = Leaning::of(primitive);
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let across = |normal: Vec3| {
            let ends = points().map(|point| dot(point, normal));
            ends.fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), at| {
                (least.min(at), most.max(at))
            })
        };
        let (normal, (least, most)) = leaning
            .first
            .into_iter()
            .chain(axes)
            .map(|normal| (normal, across(normal)))
            .min_by(|(_, one), (_, other)| (one.1 - one.0).total_cmp(&(other.1 - other.0)))?;
        let thick = most - least;
        let is_thin = thick <= THIN_SHARE * long(less(high, low));
        let faces = if is_thin && long(leaning.sum) > LEANING * leaning.area {
            Faces::Once
        } else if thick <= DOUBLED_CM {
            Faces::Doubled
        } else {
            Faces::Around {
                outward: leaning.along_the_normals >= 0.0,
            }
        };
        Some(Shape {
            low,
            high,
            plane: is_thin.then_some(Plane {
                normal,
                along: (least + most) / 2.0,
            }),
            faces,
        })
    }
}

impl Plane {
    fn before(&self, point: Vec3) -> f64 {
        dot(self.normal, point) - self.along
    }
}

impl Pane {
    pub(crate) fn placed(shape: &Shape, model: &Mat4, eye: Vec3) -> Pane {
        let place = |[x, y, z]: Vec3| {
            let [at @ .., _] = model.apply([x, y, z, 1.0]);
            at
        };
        let corners = std::array::from_fn(|bits| {
            place([0, 1, 2].map(|axis| {
                if bits & (1 << axis) == 0 {
                    shape.low[axis]
                } else {
                    shape.high[axis]
                }
            }))
        });
        let middle = place([0, 1, 2].map(|axis| (shape.low[axis] + shape.high[axis]) / 2.0));
        let plane = shape.plane.and_then(|plane| {
            let on_it = place(plane.normal.map(|part| part * plane.along));
            let normal = unit(less(place(plane.normal), place([0.0; 3])))?;
            Some(Plane {
                normal,
                along: dot(normal, on_it),
            })
        });
        let side = plane.map_or(0.0, |plane| plane.before(eye));
        Pane {
            corners,
            plane: plane.filter(|_| side.abs() > SLACK_CM),
            is_before: side > 0.0,
            away: long(less(middle, eye)),
        }
    }

    fn towards_the_eye(&self, plane: &Plane, point: Vec3) -> f64 {
        let before = plane.before(point);
        if self.is_before { before } else { -before }
    }

    fn is_behind(&self, other: &Pane) -> Option<bool> {
        let plane = self.plane?;
        let sides = other.corners.map(|it| self.towards_the_eye(&plane, it));
        let nearer = sides.iter().all(|side| *side >= -SLACK_CM);
        let farther = sides.iter().all(|side| *side <= SLACK_CM);
        (nearer != farther).then_some(nearer)
    }

    fn covers(&self, other: &Pane) -> bool {
        let own = self.is_behind(other).map(|behind| !behind);
        let its = other.is_behind(self);
        match (own, its) {
            (Some(one), Some(two)) => one && two,
            (one, two) => one.or(two).unwrap_or(false),
        }
    }

    pub(crate) fn is_farther_than(&self, point: Vec3, away: f64) -> bool {
        match &self.plane {
            Some(plane) => self.towards_the_eye(plane, point) >= 0.0,
            None => away < self.away,
        }
    }
}

pub(crate) fn farthest_first(panes: &[Pane]) -> Vec<usize> {
    let mut nearest: Vec<usize> = (0..panes.len()).collect();
    nearest.sort_by(|one, other| panes[*one].away.total_cmp(&panes[*other].away));
    nearest.truncate(MOST_PANES);
    let mut left = nearest;
    left.reverse();
    let covers: Vec<Vec<bool>> = left
        .iter()
        .map(|one| {
            let others = left.iter();
            others
                .map(|other| one != other && panes[*one].covers(&panes[*other]))
                .collect()
        })
        .collect();
    let mut waiting: Vec<usize> = (0..left.len()).collect();
    let mut sorted = Vec::with_capacity(left.len());
    while !waiting.is_empty() {
        let is_free = |one: usize| !waiting.iter().any(|other| covers[one][*other]);
        let next = waiting.iter().position(|one| is_free(*one)).unwrap_or(0);
        sorted.push(left[waiting.remove(next)]);
    }
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MeshInstance, Rotator};
    use std::sync::Arc;

    const EYE: Vec3 = [0.0; 3];

    fn part(positions: Vec<[f32; 3]>, normals: Vec<[f32; 3]>, indices: Vec<u32>) -> Primitive {
        Primitive {
            material: "pane".to_string(),
            base_color: [1.0; 4],
            uvs: vec![[0.0; 2]; positions.len()],
            positions,
            normals,
            indices,
            colors: Vec::new(),
            normal_map: None,
        }
    }

    fn sheet(across: f32, up: f32) -> Primitive {
        part(
            vec![
                [0.0, -across, -up],
                [0.0, across, -up],
                [0.0, across, up],
                [0.0, -across, up],
            ],
            vec![[-1.0, 0.0, 0.0]; 4],
            vec![0, 1, 2, 0, 2, 3],
        )
    }

    fn block(half: [f32; 3]) -> Primitive {
        let (mut positions, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
        for axis in 0..3 {
            let (one, two) = ((axis + 1) % 3, (axis + 2) % 3);
            for side in [-1.0_f32, 1.0] {
                let first = positions.len() as u32;
                for (a, b) in [(-side, -1.0), (side, -1.0), (side, 1.0), (-side, 1.0)] {
                    let mut at = [0.0; 3];
                    at[axis] = side * half[axis];
                    at[one] = a * half[one];
                    at[two] = b * half[two];
                    positions.push(at);
                    let mut normal = [0.0; 3];
                    normal[axis] = side;
                    normals.push(normal);
                }
                indices.extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
            }
        }
        part(positions, normals, indices)
    }

    fn placed(primitive: &Primitive, at: Vec3, yaw: f64) -> Pane {
        let mesh = crate::Mesh {
            name: "pane".to_string(),
            primitives: Vec::new(),
        };
        let mut instance = MeshInstance::new(Arc::new(mesh), at);
        instance.rotation = Rotator::new(0.0, yaw, 0.0);
        Pane::placed(&Shape::of(primitive).unwrap(), &instance.model(), EYE)
    }

    #[test]
    fn a_sheet_a_doubled_sheet_and_a_body_are_told_apart() {
        let single = sheet(50.0, 50.0);
        assert_eq!(Shape::of(&single).unwrap().faces, Faces::Once);
        let mut doubled = single.clone();
        doubled.indices.extend([0, 2, 1, 0, 3, 2]);
        assert_eq!(Shape::of(&doubled).unwrap().faces, Faces::Doubled);
        let slab = Shape::of(&block([1.0, 50.0, 50.0])).unwrap();
        assert_eq!(slab.faces, Faces::Around { outward: true });
        assert!(slab.plane.is_some());
        let mut inside_out = block([4.0, 4.0, 12.0]);
        assert!(Shape::of(&inside_out).unwrap().plane.is_none());
        inside_out.indices.reverse();
        let faces = Shape::of(&inside_out).unwrap().faces;
        assert_eq!(faces, Faces::Around { outward: false });
        assert_eq!(Shape::of(&part(Vec::new(), Vec::new(), Vec::new())), None);
    }

    #[test]
    fn a_leaning_sheet_has_a_plane_of_its_own() {
        let mut leaning = sheet(50.0, 50.0);
        for position in &mut leaning.positions {
            position[0] = position[1];
        }
        let plane = Shape::of(&leaning).unwrap().plane.unwrap();
        assert!(plane.normal[0].abs() > 0.7 && plane.normal[2].abs() < 1e-9);
    }

    #[test]
    fn a_long_pane_beside_the_eye_does_not_cover_the_small_one_ahead() {
        let long = placed(&sheet(400.0, 50.0), [350.0, 60.0, 0.0], 90.0);
        let small = placed(&sheet(20.0, 20.0), [340.0, 0.0, 0.0], 0.0);
        assert!(small.away < long.away);
        assert_eq!(farthest_first(&[small, long]), [1, 0]);
        let beyond = placed(&sheet(20.0, 20.0), [200.0, 90.0, 0.0], 0.0);
        assert!(beyond.away < long.away);
        assert_eq!(farthest_first(&[long, beyond]), [1, 0]);
    }

    #[test]
    fn turned_panes_with_boxes_that_overlap_keep_their_order() {
        for yaw in [0.0, 45.0, -45.0] {
            let turned = |away: f64| {
                let ahead = f64::to_radians(yaw);
                let at = [300.0 + away * ahead.cos(), away * ahead.sin(), 0.0];
                placed(&sheet(120.0, 80.0), at, yaw)
            };
            let (near, far) = (turned(0.0), turned(15.0));
            assert!(near.covers(&far) && !far.covers(&near), "{yaw}");
            assert_eq!(farthest_first(&[near, far]), [1, 0]);
            assert_eq!(farthest_first(&[far, near]), [0, 1]);
        }
    }

    #[test]
    fn a_bottle_is_before_or_behind_a_pane_by_the_side_it_stands_on() {
        let bottle = block([4.0, 4.0, 12.0]);
        let pane = placed(&block([0.5, 200.0, 100.0]), [300.0, 150.0, 0.0], 0.0);
        let behind = placed(&bottle, [310.0, 0.0, 0.0], 30.0);
        let before = placed(&bottle, [285.0, 200.0, 0.0], 30.0);
        assert!(behind.away < pane.away && before.away > pane.away);
        assert_eq!(farthest_first(&[pane, behind, before]), [1, 0, 2]);
        assert!(pane.is_farther_than([299.0, 0.0, 0.0], 299.0));
        assert!(!pane.is_farther_than([301.0, 0.0, 0.0], 301.0));
        assert!(before.is_farther_than([200.0, 0.0, 0.0], 200.0));
    }

    #[test]
    fn only_the_nearest_panes_are_kept() {
        let pane = |at: usize| placed(&sheet(20.0, 20.0), [100.0 + at as f64, 0.0, 0.0], 0.0);
        let many: Vec<Pane> = (0..MOST_PANES + 6).map(pane).collect();
        let sorted = farthest_first(&many);
        let wanted: Vec<usize> = (0..MOST_PANES).rev().collect();
        assert_eq!(sorted, wanted);
    }
}
