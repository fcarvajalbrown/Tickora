use crate::math::{Mat4, Vec3};

const SLACK_CM: f64 = 0.01;
const SLACK_SHARE: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Solid {
    centre: Vec3,
    half: Vec3,
}

impl Solid {
    pub(super) fn around(points: impl IntoIterator<Item = Vec3>) -> Option<Solid> {
        let mut points = points.into_iter();
        let first = points.next()?;
        let (low, high) = points.fold((first, first), |(low, high), point| {
            (
                [0, 1, 2].map(|axis| f64::min(low[axis], point[axis])),
                [0, 1, 2].map(|axis| f64::max(high[axis], point[axis])),
            )
        });
        Some(Solid {
            centre: [0, 1, 2].map(|axis| (low[axis] + high[axis]) / 2.0),
            half: [0, 1, 2].map(|axis| (high[axis] - low[axis]) / 2.0),
        })
    }

    pub(super) fn placed(&self, model: &Mat4) -> Solid {
        let rows = model.rows();
        let [x, y, z] = self.centre;
        let [centre @ .., _] = model.apply([x, y, z, 1.0]);
        let half = [0, 1, 2].map(|row| {
            let reach: f64 = (0..3)
                .map(|axis| rows[row][axis].abs() * self.half[axis])
                .sum();
            reach + SLACK_CM + SLACK_SHARE * (centre[row].abs() + reach)
        });
        Solid { centre, half }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Sight {
    planes: [[f64; 4]; 6],
}

impl Sight {
    pub(super) fn through(view_projection: &Mat4) -> Sight {
        let [x, y, z, w] = view_projection.rows();
        let sum = |a: [f64; 4], b: [f64; 4]| [0, 1, 2, 3].map(|at| a[at] + b[at]);
        let without = |a: [f64; 4], b: [f64; 4]| [0, 1, 2, 3].map(|at| a[at] - b[at]);
        Sight {
            planes: [
                sum(w, x),
                without(w, x),
                sum(w, y),
                without(w, y),
                z,
                without(w, z),
            ],
        }
    }

    pub(super) fn reaches(&self, solid: &Solid) -> bool {
        !self.planes.iter().any(|plane| {
            let nearest: f64 = (0..3)
                .map(|axis| plane[axis] * solid.centre[axis] + plane[axis].abs() * solid.half[axis])
                .sum();
            nearest + plane[3] < 0.0
        })
    }

    pub(super) fn meets(&self, corners: &[Vec3]) -> bool {
        !self.planes.iter().any(|plane| {
            corners.iter().all(|corner| {
                let side: f64 = (0..3).map(|axis| plane[axis] * corner[axis]).sum();
                side + plane[3] < 0.0
            })
        })
    }
}

pub(super) fn cone_corners(eye: Vec3, projection: &Mat4, reach: f64) -> [Vec3; 5] {
    let [across, up, _, ahead] = projection.rows();
    let per_unit = |row: [f64; 4]| {
        let squared = row[0] * row[0] + row[1] * row[1] + row[2] * row[2];
        [0, 1, 2].map(|axis| row[axis] / squared)
    };
    let (across, up) = (per_unit(across), per_unit(up));
    let corner = |side: f64, rise: f64| {
        [0, 1, 2].map(|axis| {
            eye[axis] + reach * (ahead[axis] + side * across[axis] + rise * up[axis])
        })
    };
    [
        eye,
        corner(-1.0, -1.0),
        corner(-1.0, 1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MeshInstance, PerspectiveCamera, Rotator, SpotLight};

    fn eye(yaw: f64) -> PerspectiveCamera {
        let turned = Rotator {
            yaw,
            ..Rotator::default()
        };
        PerspectiveCamera::new([100.0, 50.0, 20.0], turned, 90.0).unwrap()
    }

    fn cube(at: Vec3) -> Solid {
        let corners = [-10.0, 10.0].map(|v| [at[0] + v, at[1] + v, at[2] + v]);
        Solid::around(corners).unwrap()
    }

    #[test]
    fn what_is_ahead_is_seen_and_what_is_beside_or_behind_is_not() {
        let sight = Sight::through(&eye(0.0).view_projection(100, 100));
        assert!(sight.reaches(&cube([500.0, 50.0, 20.0])));
        assert!(sight.reaches(&cube([200.0, 155.0, 20.0])));
        assert!(!sight.reaches(&cube([200.0, 190.0, 20.0])));
        assert!(!sight.reaches(&cube([200.0, 50.0, 190.0])));
        assert!(!sight.reaches(&cube([50.0, 50.0, 20.0])));
        assert!(sight.reaches(&cube([100.0, 50.0, 20.0])));
        let turned = Sight::through(&eye(180.0).view_projection(100, 100));
        assert!(turned.reaches(&cube([0.0, 50.0, 20.0])));
        assert!(!turned.reaches(&cube([500.0, 50.0, 20.0])));
    }

    #[test]
    fn nothing_with_a_corner_on_the_picture_is_left_out() {
        let camera = eye(33.0);
        let view_projection = camera.view_projection(160, 90);
        let sight = Sight::through(&view_projection);
        let local = Solid::around([[-7.0, -3.0, -11.0], [5.0, 9.0, 2.0]]).unwrap();
        let mut seen = 0;
        for step in 0..4_000 {
            let spread = |by: usize| f64::from((step * by as i32) % 401 - 200);
            let mut placed = MeshInstance::new(
                std::sync::Arc::new(crate::Mesh {
                    name: String::new(),
                    primitives: Vec::new(),
                }),
                [spread(7) * 3.0, spread(13) * 3.0, spread(29)],
            );
            placed.rotation = Rotator {
                pitch: spread(3),
                yaw: spread(11),
                roll: spread(17),
            };
            placed.scale = 0.5 + spread(5).abs() / 50.0;
            let model = placed.model();
            let on_picture = (0..8).any(|bits| {
                let pick = |axis: usize, low: f64, high: f64| {
                    if bits & (1 << axis) == 0 { low } else { high }
                };
                let world = model.apply([
                    pick(0, -7.0, 5.0),
                    pick(1, -3.0, 9.0),
                    pick(2, -11.0, 2.0),
                    1.0,
                ]);
                let [x, y, z, w] = view_projection.apply(world);
                x.abs() <= w && y.abs() <= w && (0.0..=w).contains(&z)
            });
            if on_picture {
                seen += 1;
                assert!(sight.reaches(&local.placed(&model)), "step {step}");
            }
        }
        assert!(seen > 100, "{seen}");
    }

    #[test]
    fn a_lamp_matters_only_when_its_light_can_reach_the_picture() {
        let sight = Sight::through(&eye(0.0).view_projection(100, 100));
        let meets = |x: f64, yaw: f64, reach: f64| {
            let turned = Rotator {
                yaw,
                ..Rotator::default()
            };
            let mut spot = SpotLight::new([x, 50.0, 20.0], turned);
            spot.attenuation_radius = reach;
            let corners = cone_corners(spot.location, &spot.shadow_projection(), reach);
            sight.meets(&corners)
        };
        assert!(meets(500.0, 180.0, 300.0));
        assert!(meets(-200.0, 0.0, 400.0));
        assert!(!meets(-200.0, 0.0, 200.0));
        assert!(!meets(-200.0, 180.0, 400.0));
    }

    #[test]
    fn the_corners_of_a_cone_lie_on_the_edges_of_its_map() {
        let turned = Rotator {
            pitch: -20.0,
            yaw: 70.0,
            roll: 5.0,
        };
        let mut spot = SpotLight::new([3.0, 4.0, 5.0], turned);
        spot.attenuation_radius = 700.0;
        let projection = spot.shadow_projection();
        let corners = cone_corners(spot.location, &projection, 700.0);
        assert_eq!(corners[0], spot.location);
        for [x, y, z] in &corners[1..] {
            let clip = projection.apply([*x, *y, *z, 1.0]);
            assert!((clip[3] - 700.0).abs() < 1e-6);
            for value in [clip[0].abs(), clip[1].abs(), clip[2]] {
                assert!((value / clip[3] - 1.0).abs() < 1e-9, "{clip:?}");
            }
        }
    }
}
