use crate::camera::{NEAR_PLANE, PerspectiveCamera};
use crate::glass::{cross, less};
use crate::math::{Mat4, Vec3};
use crate::mesh::{Mesh, Primitive};
use crate::mirror::Seen;
use crate::scene::ViewMode;
use crate::scene3::{MeshInstance, Scene3};
use crate::surface::Drawn;

const WIDER: f64 = 1.05;
const MOST_SCREENS: usize = 32;
const SLACK_CM: f64 = 0.01;
const SLACK_SHARE: f64 = 1e-6;
const BOX_CORNERS_CM: f64 = 1e-3;
const TRIANGLES_OF_A_BOX: usize = 12;
const ALWAYS_BEFORE: usize = 4;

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

    pub(super) fn of(primitive: &Primitive) -> Option<Solid> {
        let points = primitive.positions.iter().map(|p| p.map(f64::from));
        Solid::around(points).filter(|_| !primitive.indices.is_empty())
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
    screens: Vec<Screen>,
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
            screens: Vec::new(),
        }
    }

    pub(super) fn of(
        scene: &Scene3,
        camera: &PerspectiveCamera,
        (width, height): (u32, u32),
        view_mode: ViewMode,
    ) -> Sight {
        let projection = camera.view_projection(width, height);
        let view = Sight::through(&projection);
        if view_mode == ViewMode::Wireframe {
            return view;
        }
        view.behind(screens(
            scene,
            camera.location,
            near_corner(&projection, NEAR_PLANE),
        ))
    }

    pub(super) fn in_a_mirror(
        scene: &Scene3,
        camera: &PerspectiveCamera,
        (width, height): (u32, u32),
        seen: &Seen,
    ) -> Sight {
        let whole = camera.view_projection(width, height);
        let mut view = Sight::through(&seen.part.mirrored().narrowed(&whole));
        let plane = seen.plane.cut();
        view.planes[ALWAYS_BEFORE] = plane;
        let clear = near_corner(&whole, NEAR_PLANE);
        view.behind(screens_among(scene, camera.location, clear, |instance| {
            instance
                .hides
                .and_then(Solid::around)
                .map(|sides| sides.placed(&instance.model()))
                .is_some_and(|sides| least_inside(&plane, &sides) >= 0.0)
        }))
    }

    pub(super) fn behind(self, screens: Vec<Screen>) -> Sight {
        Sight { screens, ..self }
    }

    pub(super) fn reaches(&self, solid: &Solid) -> bool {
        !self
            .planes
            .iter()
            .any(|plane| farthest_inside(plane, solid) < 0.0)
            && !self.screens.iter().any(|screen| screen.hides(solid))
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

fn farthest_inside(plane: &[f64; 4], solid: &Solid) -> f64 {
    let side: f64 = (0..3)
        .map(|axis| plane[axis] * solid.centre[axis] + plane[axis].abs() * solid.half[axis])
        .sum();
    side + plane[3]
}

fn least_inside(plane: &[f64; 4], solid: &Solid) -> f64 {
    let side: f64 = (0..3)
        .map(|axis| plane[axis] * solid.centre[axis] - plane[axis].abs() * solid.half[axis])
        .sum();
    side + plane[3]
}

#[derive(Clone, Debug)]
pub(super) struct Screen {
    planes: Vec<[f64; 4]>,
    size: f64,
}

impl Screen {
    pub(super) fn of(instance: &MeshInstance, eye: Vec3, clear: f64) -> Option<Screen> {
        let sides = instance.hides?;
        let rows = instance.model().rows();
        let squared = instance.scale * instance.scale;
        if squared <= 0.0 || (0..3).any(|axis| sides[0][axis] >= sides[1][axis]) {
            return None;
        }
        let from = [0, 1, 2].map(|row| eye[row] - rows[row][3]);
        let eye = [0, 1, 2]
            .map(|axis| (0..3).map(|row| rows[row][axis] * from[row]).sum::<f64>() / squared);
        let gap = [0, 1, 2]
            .map(|axis| f64::max(sides[0][axis] - eye[axis], eye[axis] - sides[1][axis]).max(0.0));
        let distance = gap.iter().map(|v| v * v).sum::<f64>().sqrt() * squared.sqrt();
        if distance <= clear {
            return None;
        }
        let faces = [0, 1, 2].map(|axis| {
            if eye[axis] < sides[0][axis] {
                Some(0)
            } else if eye[axis] > sides[1][axis] {
                Some(1)
            } else {
                None
            }
        });
        let mut local: Vec<([f64; 3], f64)> = Vec::new();
        for (axis, face) in faces.iter().enumerate() {
            let Some(face) = *face else {
                continue;
            };
            let inward = if face == 0 { 1.0 } else { -1.0 };
            let mut normal = [0.0; 3];
            normal[axis] = inward;
            local.push((normal, -inward * sides[face][axis]));
            for other in (0..3).filter(|other| *other != axis) {
                for side in (0..2).filter(|side| faces[other] != Some(*side)) {
                    let mut normal = [0.0; 3];
                    normal[axis] = eye[other] - sides[side][other];
                    normal[other] = sides[face][axis] - eye[axis];
                    let middle = (sides[0][other] + sides[1][other]) / 2.0;
                    if normal[other] * (middle - sides[side][other]) < 0.0 {
                        normal = normal.map(|v| -v);
                    }
                    let along: f64 = (0..3).map(|at| normal[at] * eye[at]).sum();
                    local.push((normal, -along));
                }
            }
        }
        let planes = local
            .into_iter()
            .map(|(normal, offset)| {
                let turned = [0, 1, 2].map(|row| {
                    (0..3)
                        .map(|axis| rows[row][axis] * normal[axis])
                        .sum::<f64>()
                        / squared
                });
                let moved: f64 = (0..3).map(|row| turned[row] * rows[row][3]).sum();
                [turned[0], turned[1], turned[2], offset - moved]
            })
            .collect();
        let across: f64 = (0..3)
            .map(|axis| (sides[1][axis] - sides[0][axis]).powi(2))
            .sum();
        Some(Screen {
            planes,
            size: across * squared / (distance * distance),
        })
    }

    pub(super) fn hides(&self, solid: &Solid) -> bool {
        self.planes
            .iter()
            .all(|plane| least_inside(plane, solid) >= 0.0)
    }
}

fn is_seen_through(scene: &Scene3, instance: &MeshInstance) -> bool {
    let mut primitives = instance.mesh.primitives.iter();
    primitives.any(|part| scene.material(&part.material).drawn == Drawn::Glass)
}

pub(super) fn screens(scene: &Scene3, eye: Vec3, clear: f64) -> Vec<Screen> {
    screens_among(scene, eye, clear, |_| true)
}

fn screens_among(
    scene: &Scene3,
    eye: Vec3,
    clear: f64,
    counts: impl Fn(&MeshInstance) -> bool,
) -> Vec<Screen> {
    let hiding = scene.instances.iter().filter(|it| it.hides.is_some());
    let mut screens: Vec<Screen> = hiding
        .filter(|instance| !is_seen_through(scene, instance))
        .filter(|instance| counts(instance))
        .filter_map(|instance| Screen::of(instance, eye, clear))
        .collect();
    screens.sort_by(|one, other| other.size.total_cmp(&one.size));
    screens.truncate(MOST_SCREENS);
    screens
}

pub(super) fn is_a_box(mesh: &Mesh) -> Option<[Vec3; 2]> {
    let [part] = &mesh.primitives[..] else {
        return None;
    };
    if part.indices.len() != 3 * TRIANGLES_OF_A_BOX {
        return None;
    }
    let Solid { centre, half } = Solid::of(part)?;
    let is_corner = |point: &[f32; 3]| {
        (0..3).all(|axis| {
            let away = (f64::from(point[axis]) - centre[axis]).abs();
            (away - half[axis]).abs() < BOX_CORNERS_CM
        })
    };
    let skin: f64 = part
        .indices
        .chunks_exact(3)
        .map(|corners| {
            let [a, b, c] = [0, 1, 2].map(|at| part.positions[corners[at] as usize].map(f64::from));
            let wound = cross(less(b, a), less(c, a));
            wound.iter().map(|side| side * side).sum::<f64>().sqrt() / 2.0
        })
        .sum();
    let [x, y, z] = half;
    let wanted = 8.0 * (x * y + y * z + z * x);
    let is_whole = part.positions.iter().all(is_corner) && (skin - wanted).abs() < wanted * 1e-3;
    is_whole.then(|| [-1.0, 1.0].map(|side| [0, 1, 2].map(|at| centre[at] + side * half[at])))
}

pub(super) fn near_corner(projection: &Mat4, near: f64) -> f64 {
    let [across, up, ..] = projection.rows();
    let spread = |row: [f64; 4]| 1.0 / (row[0] * row[0] + row[1] * row[1] + row[2] * row[2]);
    near * (1.0 + spread(across) + spread(up)).sqrt()
}

pub(super) fn cone_corners(eye: Vec3, projection: &Mat4, reach: f64) -> [Vec3; 5] {
    let [across, up, _, ahead] = projection.rows();
    let per_unit = |row: [f64; 4]| {
        let squared = row[0] * row[0] + row[1] * row[1] + row[2] * row[2];
        [0, 1, 2].map(|axis| row[axis] / squared)
    };
    let (across, up) = (per_unit(across), per_unit(up));
    let reach = reach * WIDER;
    let corner = |side: f64, rise: f64| {
        [0, 1, 2].map(|axis| {
            eye[axis] + reach * (ahead[axis] + WIDER * (side * across[axis] + rise * up[axis]))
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
    fn the_corners_of_a_cone_lie_a_little_outside_its_map() {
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
            assert!((clip[3] - 700.0 * WIDER).abs() < 1e-6);
            for value in [clip[0].abs(), clip[1].abs()] {
                assert!((value / clip[3] - WIDER).abs() < 1e-9, "{clip:?}");
            }
        }
    }

    fn wall(at: Vec3, turned: Rotator, scale: f64) -> MeshInstance {
        let nothing = crate::Mesh {
            name: String::new(),
            primitives: Vec::new(),
        };
        let mut wall = MeshInstance::new(std::sync::Arc::new(nothing), at);
        wall.rotation = turned;
        wall.scale = scale;
        wall.hides = Some([[-10.0, -100.0, -80.0], [10.0, 100.0, 80.0]]);
        wall
    }

    #[test]
    fn a_wall_hides_what_is_behind_it_and_nothing_beside_or_before_it() {
        let screen = Screen::of(
            &wall([200.0, 0.0, 0.0], Rotator::default(), 1.0),
            [0.0; 3],
            20.0,
        );
        let screen = screen.unwrap();
        assert!(screen.hides(&cube([400.0, 0.0, 0.0])));
        assert!(screen.hides(&cube([400.0, 170.0, 0.0])));
        assert!(!screen.hides(&cube([400.0, 220.0, 0.0])));
        assert!(!screen.hides(&cube([400.0, 0.0, 180.0])));
        assert!(!screen.hides(&cube([100.0, 0.0, 0.0])));
        assert!(!screen.hides(&cube([190.0, 0.0, 0.0])));
        assert!(!screen.hides(&cube([-400.0, 0.0, 0.0])));
    }

    #[test]
    fn a_wall_touching_the_eye_or_without_thickness_hides_nothing() {
        let near = |x: f64| {
            Screen::of(
                &wall([x, 0.0, 0.0], Rotator::default(), 1.0),
                [0.0; 3],
                20.0,
            )
        };
        assert!(near(0.0).is_none());
        assert!(near(25.0).is_none());
        assert!(near(31.0).is_some());
        let mut flat = wall([200.0, 0.0, 0.0], Rotator::default(), 1.0);
        flat.hides = Some([[0.0, -10.0, -10.0], [0.0, 10.0, 10.0]]);
        assert!(Screen::of(&flat, [0.0; 3], 20.0).is_none());
        flat.hides = None;
        assert!(Screen::of(&flat, [0.0; 3], 20.0).is_none());
    }

    #[test]
    fn a_line_of_sight_to_a_hidden_thing_always_meets_the_wall() {
        let mut hidden = 0;
        for step in 0..6_000_i32 {
            let spread = |by: i32| f64::from((step * by) % 401 - 200);
            let turned = Rotator {
                pitch: spread(3),
                yaw: spread(11),
                roll: spread(17),
            };
            let scale = if step % 2 == 0 { 1.5 } else { -0.7 };
            let wall = wall([spread(7), spread(13), spread(29)], turned, scale);
            let eye = [spread(19) * 2.0, spread(23) * 2.0, spread(31)];
            let Some(screen) = Screen::of(&wall, eye, 1.0) else {
                continue;
            };
            let at = [spread(37) * 3.0, spread(41) * 3.0, spread(43) * 2.0];
            if !screen.hides(&cube(at)) {
                continue;
            }
            hidden += 1;
            let [x, y, z] = wall.rotation.axes();
            let inside = |point: Vec3| {
                let from = [0, 1, 2].map(|axis| point[axis] - wall.location[axis]);
                [x, y, z]
                    .iter()
                    .zip([10.0, 100.0, 80.0])
                    .all(|(axis, half)| {
                        let along: f64 = (0..3).map(|at| axis[at] * from[at]).sum();
                        along.abs() <= half * scale.abs() + 0.5
                    })
            };
            for corner in 0..8 {
                let end = [0, 1, 2].map(|axis| {
                    at[axis]
                        + if corner & (1 << axis) == 0 {
                            -10.0
                        } else {
                            10.0
                        }
                });
                let met = (0..=4_000).any(|part| {
                    let share = f64::from(part) / 4_000.0;
                    inside([0, 1, 2].map(|axis| eye[axis] + share * (end[axis] - eye[axis])))
                });
                assert!(met, "step {step} corner {corner}");
            }
        }
        assert!(hidden > 50, "{hidden}");
    }
}
