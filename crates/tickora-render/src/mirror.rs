use crate::camera::{NEAR_PLANE, PerspectiveCamera, Rotator};
use crate::glass::{cross, dot, less, unit};
use crate::math::{Mat4, Vec3};
use crate::mesh::Primitive;

pub(crate) const FLAT_CM: f64 = 0.1;
const LEAST_BEFORE_CM: f64 = 0.5;
const SAME_WAY: f64 = 1.0 - 1e-6;
const MOST_FACES: usize = 256;
const LEAST_SHARE: f64 = 0.1;
const STEEP: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Plane {
    pub normal: Vec3,
    pub along: f64,
}

impl Plane {
    pub(crate) fn before(&self, point: Vec3) -> f64 {
        dot(self.normal, point) - self.along
    }

    pub(crate) fn row(&self) -> [f64; 4] {
        let [x, y, z] = self.normal;
        [x, y, z, -self.along]
    }

    pub(crate) fn cut(&self) -> [f64; 4] {
        let [x, y, z] = self.normal;
        [x, y, z, -self.along - FLAT_CM]
    }

    pub(crate) fn is_same(&self, other: &Plane) -> bool {
        dot(self.normal, other.normal) > SAME_WAY && (self.along - other.along).abs() < FLAT_CM
    }

    pub(crate) fn is_level_at(&self, height: f64) -> bool {
        self.is_same(&Plane {
            normal: [0.0, 0.0, 1.0],
            along: height,
        })
    }

    fn turned(&self, direction: Vec3) -> Vec3 {
        let across = 2.0 * dot(self.normal, direction);
        [0, 1, 2].map(|axis| direction[axis] - across * self.normal[axis])
    }

    pub(crate) fn camera(&self, camera: &PerspectiveCamera) -> PerspectiveCamera {
        let across = 2.0 * self.before(camera.location);
        let [forward, _, up] = camera.rotation.axes();
        PerspectiveCamera {
            location: [0, 1, 2].map(|axis| camera.location[axis] - across * self.normal[axis]),
            rotation: rotator(self.turned(forward), self.turned(up)),
            fov: camera.fov,
        }
    }
}

fn rotator(forward: Vec3, up: Vec3) -> Rotator {
    let right = cross(up, forward);
    let level = forward[0].hypot(forward[1]);
    let pitch = forward[2].atan2(level);
    let (yaw, roll) = if level > STEEP {
        (forward[1].atan2(forward[0]), (-right[2]).atan2(up[2]))
    } else {
        (0.0, up[1].atan2(right[1]))
    };
    Rotator::new(pitch.to_degrees(), yaw.to_degrees(), roll.to_degrees())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Face {
    plane: Plane,
    corners: [Vec3; 4],
}

struct Found {
    plane: Plane,
    area: f64,
    points: Vec<Vec3>,
}

impl Found {
    fn face(&self) -> Option<Face> {
        let normal = self.plane.normal;
        let least = (0..3).min_by(|a, b| normal[*a].abs().total_cmp(&normal[*b].abs()))?;
        let mut axis = [0.0; 3];
        axis[least] = 1.0;
        let across = unit(cross(normal, axis))?;
        let up = cross(normal, across);
        let ends = |way: Vec3| {
            let places = self.points.iter().map(|point| dot(*point, way));
            places.fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), at| {
                (least.min(at), most.max(at))
            })
        };
        let ((left, right), (low, high)) = (ends(across), ends(up));
        let corner = |aside: f64, above: f64| {
            [0, 1, 2].map(|axis| {
                normal[axis] * self.plane.along + across[axis] * aside + up[axis] * above
            })
        };
        Some(Face {
            plane: self.plane,
            corners: [
                corner(left, low),
                corner(right, low),
                corner(right, high),
                corner(left, high),
            ],
        })
    }
}

pub(crate) fn faces(primitive: &Primitive) -> Vec<Face> {
    let mut found: Vec<Found> = Vec::new();
    let mut whole = 0.0;
    for corners in primitive.indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|at| corners[at] as usize);
        let place = |at: usize| primitive.positions[at].map(f64::from);
        let normal = |at: usize| primitive.normals[at].map(f64::from);
        let wound = cross(less(place(b), place(a)), less(place(c), place(a)));
        let Some(straight) = unit(wound) else {
            continue;
        };
        let outward: f64 = [a, b, c].map(|at| dot(straight, normal(at))).iter().sum();
        let straight = if outward < 0.0 {
            straight.map(|part| -part)
        } else {
            straight
        };
        let plane = Plane {
            normal: straight,
            along: dot(straight, place(a)),
        };
        let area = dot(wound, wound).sqrt() / 2.0;
        whole += area;
        let at = match found.iter().position(|it| it.plane.is_same(&plane)) {
            Some(at) => at,
            None if found.len() == MOST_FACES => return Vec::new(),
            None => {
                found.push(Found {
                    plane,
                    area: 0.0,
                    points: Vec::new(),
                });
                found.len() - 1
            }
        };
        found[at].area += area;
        found[at].points.extend([a, b, c].map(place));
    }
    let large = found.iter().filter(|it| it.area >= LEAST_SHARE * whole);
    large.filter_map(Found::face).collect()
}

impl Face {
    pub(crate) fn level(corners: [Vec3; 4]) -> Face {
        Face {
            plane: Plane {
                normal: [0.0, 0.0, 1.0],
                along: corners[0][2],
            },
            corners,
        }
    }

    pub(crate) fn seen(
        &self,
        model: &Mat4,
        camera: &PerspectiveCamera,
        projection: &Mat4,
    ) -> Option<Seen> {
        let place = |[x, y, z]: Vec3| {
            let [at @ .., _] = model.apply([x, y, z, 1.0]);
            at
        };
        let corners = self.corners.map(place);
        let normal = unit(less(place(self.plane.normal), place([0.0; 3])))?;
        let plane = Plane {
            normal,
            along: dot(normal, corners[0]),
        };
        if plane.before(camera.location) < LEAST_BEFORE_CM {
            return None;
        }
        Some(Seen {
            plane,
            corners,
            part: Part::of(&corners, projection)?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Seen {
    pub plane: Plane,
    pub corners: [Vec3; 4],
    pub part: Part,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Part {
    pub least: [f64; 2],
    pub most: [f64; 2],
}

impl Part {
    fn of(corners: &[Vec3; 4], projection: &Mat4) -> Option<Part> {
        let clips = corners.map(|[x, y, z]| projection.apply([x, y, z, 1.0]));
        let mut before: Vec<[f64; 4]> = Vec::with_capacity(6);
        for (at, one) in clips.iter().enumerate() {
            let next = &clips[(at + 1) % clips.len()];
            let (here, there) = (one[3] - NEAR_PLANE, next[3] - NEAR_PLANE);
            if here >= 0.0 {
                before.push(*one);
            }
            if (here >= 0.0) != (there >= 0.0) {
                let share = here / (here - there);
                before.push([0, 1, 2, 3].map(|part| one[part] + share * (next[part] - one[part])));
            }
        }
        let places = before
            .iter()
            .map(|clip| [0.5 + 0.5 * clip[0] / clip[3], 0.5 - 0.5 * clip[1] / clip[3]]);
        let nothing = Part {
            least: [f64::INFINITY; 2],
            most: [f64::NEG_INFINITY; 2],
        };
        let part = places.fold(nothing, |part, at| {
            part.with(&Part {
                least: at,
                most: at,
            })
        });
        let shown = Part {
            least: part.least.map(|side| side.max(0.0)),
            most: part.most.map(|side| side.min(1.0)),
        };
        (shown.least[0] < shown.most[0] && shown.least[1] < shown.most[1]).then_some(shown)
    }

    pub(crate) fn with(&self, other: &Part) -> Part {
        Part {
            least: [0, 1].map(|axis| self.least[axis].min(other.least[axis])),
            most: [0, 1].map(|axis| self.most[axis].max(other.most[axis])),
        }
    }

    pub(crate) fn area(&self) -> f64 {
        (self.most[0] - self.least[0]) * (self.most[1] - self.least[1])
    }

    pub(crate) fn mirrored(&self) -> Part {
        Part {
            least: [1.0 - self.most[0], self.least[1]],
            most: [1.0 - self.least[0], self.most[1]],
        }
    }

    pub(crate) fn narrowed(&self, projection: &Mat4) -> Mat4 {
        let [across, up, depth, ahead] = projection.rows();
        let row = |own: [f64; 4], low: f64, high: f64| {
            let (middle, half) = ((low + high) / 2.0, (high - low) / 2.0);
            [0, 1, 2, 3].map(|at| (own[at] - middle * ahead[at]) / half)
        };
        let aside = [self.least[0], self.most[0]].map(|at| 2.0 * at - 1.0);
        let above = [self.most[1], self.least[1]].map(|at| 1.0 - 2.0 * at);
        Mat4::from_rows([
            row(across, aside[0], aside[1]),
            row(up, above[0], above[1]),
            depth,
            ahead,
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WALL: Plane = Plane {
        normal: [-1.0, 0.0, 0.0],
        along: -200.0,
    };

    fn primitive(positions: Vec<[f32; 3]>, normal: [f32; 3], indices: Vec<u32>) -> Primitive {
        Primitive {
            material: "mirror".to_string(),
            base_color: [1.0; 4],
            normals: vec![normal; positions.len()],
            uvs: vec![[0.0; 2]; positions.len()],
            positions,
            indices,
            colors: Vec::new(),
            normal_map: None,
        }
    }

    fn sheet() -> Primitive {
        let corner = |y: f32, z: f32| [0.0, y, z];
        primitive(
            vec![
                corner(-50.0, -30.0),
                corner(50.0, -30.0),
                corner(50.0, 30.0),
                corner(-50.0, 30.0),
            ],
            [-1.0, 0.0, 0.0],
            vec![0, 1, 2, 0, 2, 3],
        )
    }

    fn moved(ahead: f64) -> Mat4 {
        Mat4::from_rows([
            [1.0, 0.0, 0.0, ahead],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }

    fn close(one: f64, other: f64) -> bool {
        (one - other).abs() < 1e-6
    }

    #[test]
    fn a_rotator_is_found_again_from_two_of_its_directions() {
        for pitch in [-90.0, -89.0, -30.0, 0.0, 45.0, 90.0] {
            for yaw in [-170.0, -45.0, 0.0, 90.0, 179.0] {
                for roll in [-120.0, 0.0, 15.0, 170.0] {
                    let axes = Rotator::new(pitch, yaw, roll).axes();
                    let found = rotator(axes[0], axes[2]).axes();
                    for (one, other) in axes.iter().flatten().zip(found.iter().flatten()) {
                        assert!((one - other).abs() < 1e-4, "{pitch} {yaw} {roll}");
                    }
                }
            }
        }
    }

    #[test]
    fn what_lies_on_the_mirror_is_seen_at_the_flipped_place_from_behind_it() {
        for turn in [
            Rotator::new(-12.0, 25.0, 0.0),
            Rotator::new(8.0, -20.0, 6.0),
        ] {
            let camera = PerspectiveCamera::new([20.0, 35.0, 10.0], turn, 80.0).unwrap();
            let behind = WALL.camera(&camera);
            assert!(close(behind.location[0], 380.0));
            let (own, its) = (
                camera.view_projection(160, 90),
                behind.view_projection(160, 90),
            );
            for (y, z) in [(0.0, 0.0), (60.0, -20.0), (-35.0, 40.0)] {
                let (one, other) = (own.apply([200.0, y, z, 1.0]), its.apply([200.0, y, z, 1.0]));
                assert!(close(one[0], -other[0]), "{one:?} {other:?}");
                assert!(close(one[1], other[1]) && close(one[3], other[3]));
            }
        }
    }

    #[test]
    fn the_flat_sides_of_a_mesh_are_found_and_a_round_one_has_none() {
        let found = faces(&sheet());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].plane.normal, [-1.0, 0.0, 0.0]);
        let mut wound_the_other_way = sheet();
        wound_the_other_way.indices.reverse();
        assert_eq!(faces(&wound_the_other_way)[0].plane, found[0].plane);
        let around = 64_u32;
        let mut positions = Vec::new();
        for at in 0..=around {
            let turn = std::f32::consts::TAU * at as f32 / around as f32;
            positions.extend([-1.0_f32, 1.0].map(|z| [turn.cos() * 9.0, turn.sin() * 9.0, z]));
        }
        let strip = |at: u32| [0, 1, 2, 1, 3, 2].map(|corner| at * 2 + corner);
        let round = primitive(
            positions,
            [1.0, 0.0, 0.0],
            (0..around).flat_map(strip).collect(),
        );
        assert!(faces(&round).is_empty());
    }

    #[test]
    fn a_mirror_is_seen_from_its_front_and_only_where_it_is_on_the_picture() {
        let face = faces(&sheet())[0];
        let ahead = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
        let seen = |camera: &PerspectiveCamera, at: f64| {
            face.seen(&moved(at), camera, &camera.view_projection(100, 100))
        };
        let part = seen(&ahead, 100.0).unwrap().part;
        assert!(close(part.least[0], 0.25) && close(part.most[0], 0.75));
        assert!(close(part.least[1], 0.35) && close(part.most[1], 0.65));
        assert!(close(part.area(), 0.15));
        assert_eq!(seen(&ahead, -100.0), None);
        let beyond = PerspectiveCamera::new([300.0, 0.0, 0.0], Rotator::new(0.0, 180.0, 0.0), 90.0);
        assert_eq!(seen(&beyond.unwrap(), 100.0), None);
        let along = PerspectiveCamera::new([90.0, 0.0, 0.0], Rotator::new(0.0, 90.0, 0.0), 90.0);
        let part = seen(&along.unwrap(), 100.0).unwrap().part;
        assert!(part.most[0] <= 1.0 && part.least[0] >= 0.0 && part.area() > 0.0);
    }

    #[test]
    fn a_narrowed_view_fills_its_picture_with_the_part() {
        let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
        let whole = camera.view_projection(100, 100);
        let part = Part {
            least: [0.5, 0.25],
            most: [0.75, 0.5],
        };
        let narrow = part.narrowed(&whole);
        for (y, z, wanted) in [(0.0, 0.0, [-1.0, -1.0]), (50.0, 50.0, [1.0, 1.0])] {
            let clip = narrow.apply([100.0, y, z, 1.0]);
            assert!(close(clip[0] / clip[3], wanted[0]) && close(clip[1] / clip[3], wanted[1]));
        }
        assert_eq!(part.mirrored().least, [0.25, 0.25]);
        assert_eq!(part.mirrored().mirrored(), part);
    }
}
