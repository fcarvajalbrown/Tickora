use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::limits::{LONGEST_SOLID_SIDE_CM, SMALLEST_SOLID_SIDE_HUNDREDTHS_OF_CM};
use tickora_core::noise::Location;
use tickora_solver::constants::MAX_HULL_VERTICES;
use tickora_solver::core::hash64_non_zero;
use tickora_solver::distance::{ShapeProxy, make_proxy};
use tickora_solver::geometry::{
    Capsule, MassData, Sphere, compute_capsule_mass, compute_sphere_mass,
};
use tickora_solver::hull::{
    HullData, compute_hull_mass, create_hull, get_hull_points, is_valid_hull,
    make_transformed_box_hull,
};
use tickora_solver::math_functions::{
    Matrix3, Transform, VEC3_ZERO, Vec3, dot, max, min, transform_point,
};
use tickora_solver::real::Real;

use crate::turn::{Rotation, sin_cos};
use crate::units::{metres, to_metres};

const CYLINDER_SIDES: i64 = 16;
const SAFE_HULL_VERTICES: i32 = 44;
const WORKING_SIZE: Real = Real::from_int(8);
const MOST_DOUBLINGS: u32 = 14;
const FURTHEST_CM: i32 = 10_000_000;
const LONGEST_CM: i32 = LONGEST_SOLID_SIDE_CM / 2;
const SMALLEST: Fx = Fx::from_raw(Fx::ONE.raw() * SMALLEST_SOLID_SIDE_HUNDREDTHS_OF_CM / 200);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Placement {
    pub at: Location,
    pub turn: Rotation,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Shape {
    Sphere { radius: Fx },
    Capsule { radius: Fx, half_height: Fx },
    Box { half: Location },
    Convex { points: Vec<Location> },
    Cylinder { radius: Fx, half_height: Fx },
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Placed {
    pub shape: Shape,
    pub place: Placement,
}

#[derive(Clone, Debug)]
pub(crate) enum Geometry {
    Sphere(Sphere),
    Capsule(Capsule),
    Hull(Box<HullData>),
}

impl Placement {
    pub fn at(at: Location) -> Placement {
        Placement {
            at,
            turn: Rotation::NONE,
        }
    }

    pub(crate) fn to_solver(self) -> Transform {
        Transform {
            p: metres(self.at),
            q: self.turn.to_solver(),
        }
    }

    pub(crate) fn fault(&self) -> Option<&'static str> {
        let far = Fx::from_int(FURTHEST_CM);
        if [self.at.x, self.at.y, self.at.z]
            .iter()
            .any(|part| part.abs() > far)
        {
            Some("is more than 100 km away")
        } else if !self.turn.is_whole_turn() {
            Some("has a turn that is not a turn")
        } else {
            None
        }
    }

    pub(crate) fn hash_into(&self, hasher: &mut StateHasher) {
        let turn = &self.turn;
        for value in [
            self.at.x, self.at.y, self.at.z, turn.x, turn.y, turn.z, turn.w,
        ] {
            value.hash_into(hasher);
        }
    }
}

impl From<Shape> for Placed {
    fn from(shape: Shape) -> Placed {
        Placed {
            shape,
            place: Placement::default(),
        }
    }
}

fn enlarged_length(length: Fx, doublings: u32) -> Fx {
    Fx::from_raw(length.raw() << doublings)
}

fn enlarged(at: Location, doublings: u32) -> Location {
    let [x, y, z] = [at.x, at.y, at.z].map(|part| enlarged_length(part, doublings));
    Location::new(x, y, z)
}

fn shrunk(value: Real, doublings: u32) -> Real {
    let half = (1i64 << doublings) >> 1;
    Real::from_raw((value.raw() + half) >> doublings)
}

fn shrunk_vector(v: Vec3, doublings: u32) -> Vec3 {
    Vec3 {
        x: shrunk(v.x, doublings),
        y: shrunk(v.y, doublings),
        z: shrunk(v.z, doublings),
    }
}

fn doublings_for(points: &[Vec3], radius: Real) -> u32 {
    let first = points.first().copied().unwrap_or(VEC3_ZERO);
    let (low, high) = points.iter().fold((first, first), |(low, high), point| {
        (min(low, *point), max(high, *point))
    });
    let size = (high.x - low.x)
        .max(high.y - low.y)
        .max(high.z - low.z)
        .max(radius)
        .max(Real::EPSILON);
    (0..MOST_DOUBLINGS)
        .find(|doublings| size.raw() << doublings >= WORKING_SIZE.raw())
        .unwrap_or(MOST_DOUBLINGS)
}

fn shrink_hull(mut hull: HullData, doublings: u32) -> Option<HullData> {
    for point in &mut hull.points {
        *point = shrunk_vector(*point, doublings);
    }
    for plane in &mut hull.planes {
        plane.offset = shrunk(plane.offset, doublings);
    }
    let first = *hull.points.first()?;
    hull.aabb.lower_bound = hull
        .points
        .iter()
        .fold(first, |low, point| min(low, *point));
    hull.aabb.upper_bound = hull
        .points
        .iter()
        .fold(first, |high, point| max(high, *point));
    let least = |value: Real| value.max(Real::EPSILON);
    hull.center = shrunk_vector(hull.center, doublings);
    hull.volume = least(shrunk(hull.volume, 3 * doublings));
    hull.surface_area = least(shrunk(hull.surface_area, 2 * doublings));
    hull.inner_radius = least(shrunk(hull.inner_radius, doublings));
    let inertia = &mut hull.central_inertia;
    for column in [&mut inertia.cx, &mut inertia.cy, &mut inertia.cz] {
        *column = VEC3_ZERO;
    }
    hull.hash = 0;
    hull.hash = hash64_non_zero(&hull.to_bytes_with_hash(0));
    is_valid_hull(&hull).then_some(hull)
}

fn hull_around(points: &[Vec3]) -> Option<HullData> {
    create_hull(points, MAX_HULL_VERTICES).or_else(|| create_hull(points, SAFE_HULL_VERTICES))
}

impl Shape {
    pub(crate) fn fault(&self) -> Option<&'static str> {
        let longest = Fx::from_int(LONGEST_CM);
        let fits = |size: Fx| size >= SMALLEST && size <= longest;
        match self {
            Shape::Sphere { radius } if !fits(*radius) => Some("has a ball without a size"),
            Shape::Capsule {
                radius,
                half_height,
            } if !fits(*radius) || !fits(*half_height) || half_height < radius => {
                Some("has a capsule that is lower than it is wide")
            }
            Shape::Cylinder {
                radius,
                half_height,
            } if !fits(*radius) || !fits(*half_height) => Some("has a cylinder without a size"),
            Shape::Box { half } if ![half.x, half.y, half.z].iter().all(|size| fits(*size)) => {
                Some("has a box without a size")
            }
            Shape::Convex { points }
                if points
                    .iter()
                    .flat_map(|point| [point.x, point.y, point.z])
                    .any(|part| part.abs() > longest) =>
            {
                Some("has a corner more than 1 km away")
            }
            _ => None,
        }
    }

    pub(crate) fn hash_into(&self, hasher: &mut StateHasher) {
        let (kind, sizes) = match self {
            Shape::Sphere { radius } => (0, vec![*radius]),
            Shape::Capsule {
                radius,
                half_height,
            } => (1, vec![*radius, *half_height]),
            Shape::Box { half } => (2, vec![half.x, half.y, half.z]),
            Shape::Convex { points } => {
                (3, points.iter().flat_map(|at| [at.x, at.y, at.z]).collect())
            }
            Shape::Cylinder {
                radius,
                half_height,
            } => (4, vec![*radius, *half_height]),
        };
        hasher.write_u8(kind);
        hasher.write_u64(sizes.len() as u64);
        for size in sizes {
            size.hash_into(hasher);
        }
    }

    fn corners(&self) -> Vec<Location> {
        let level = |z: Fx| Location::new(Fx::ZERO, Fx::ZERO, z);
        match self {
            Shape::Sphere { .. } => vec![level(Fx::ZERO)],
            Shape::Capsule {
                radius,
                half_height,
            } => {
                let reach = *half_height - *radius;
                vec![level(-reach), level(reach)]
            }
            Shape::Box { half } => {
                let side = |at: usize, bit: u32, size: Fx| {
                    if at >> bit & 1 == 1 { size } else { -size }
                };
                (0..8)
                    .map(|at| {
                        Location::new(
                            side(at, 0, half.x),
                            side(at, 1, half.y),
                            side(at, 2, half.z),
                        )
                    })
                    .collect()
            }
            Shape::Convex { points } => points.clone(),
            Shape::Cylinder {
                radius,
                half_height,
            } => (0..CYLINDER_SIDES)
                .flat_map(|side| {
                    let turned = Fx::from_ratio(360 * side, CYLINDER_SIDES);
                    let (sine, cosine) = sin_cos(turned);
                    [-*half_height, *half_height]
                        .map(|z| Location::new(*radius * cosine, *radius * sine, z))
                })
                .collect(),
        }
    }

    fn radius(&self) -> Fx {
        match self {
            Shape::Sphere { radius } | Shape::Capsule { radius, .. } => *radius,
            _ => Fx::ZERO,
        }
    }
}

impl Placed {
    pub(crate) fn hash_into(&self, hasher: &mut StateHasher) {
        self.shape.hash_into(hasher);
        self.place.hash_into(hasher);
    }

    pub(crate) fn fault(&self) -> Option<&'static str> {
        let at = self.place.at;
        let longest = Fx::from_int(LONGEST_CM);
        let far = [at.x, at.y, at.z].iter().any(|part| part.abs() > longest);
        self.shape
            .fault()
            .or_else(|| self.place.fault())
            .or_else(|| far.then_some("has a shape more than 1 km from its middle"))
    }

    fn place(&self, doublings: u32) -> Transform {
        Transform {
            p: metres(enlarged(self.place.at, doublings)),
            q: self.place.turn.to_solver(),
        }
    }

    fn corners(&self, doublings: u32) -> Vec<Vec3> {
        let place = self.place(doublings);
        let corners = self.shape.corners();
        corners
            .into_iter()
            .map(|corner| transform_point(place, metres(enlarged(corner, doublings))))
            .collect()
    }

    fn enlarged_geometry(&self, doublings: u32) -> Option<Geometry> {
        let corners = self.corners(doublings);
        let radius = to_metres(enlarged_length(self.shape.radius(), doublings));
        Some(match &self.shape {
            Shape::Sphere { .. } => Geometry::Sphere(Sphere {
                center: corners[0],
                radius,
            }),
            Shape::Capsule { .. } => Geometry::Capsule(Capsule {
                center1: corners[0],
                center2: corners[1],
                radius,
            }),
            Shape::Box { half } => {
                let half = metres(enlarged(*half, doublings));
                let place = self.place(doublings);
                let hull = make_transformed_box_hull(half.x, half.y, half.z, place);
                Geometry::Hull(Box::new(hull.base))
            }
            Shape::Convex { .. } | Shape::Cylinder { .. } => {
                Geometry::Hull(Box::new(hull_around(&corners)?))
            }
        })
    }

    pub(crate) fn geometry(&self) -> Option<Geometry> {
        let doublings = doublings_for(&self.corners(0), Real::ZERO);
        match &self.shape {
            Shape::Sphere { .. } | Shape::Capsule { .. } => self.enlarged_geometry(0),
            _ => match self.enlarged_geometry(doublings)? {
                Geometry::Hull(hull) => {
                    Some(Geometry::Hull(Box::new(shrink_hull(*hull, doublings)?)))
                }
                round => Some(round),
            },
        }
    }

    pub(crate) fn thickness(&self) -> Real {
        match (&self.shape, self.geometry()) {
            (
                Shape::Cylinder {
                    radius,
                    half_height,
                },
                Some(_),
            ) => {
                let half = to_metres((*radius).min(*half_height));
                half + half
            }
            (_, Some(Geometry::Sphere(ball))) => ball.radius + ball.radius,
            (_, Some(Geometry::Capsule(capsule))) => capsule.radius + capsule.radius,
            (_, Some(Geometry::Hull(hull))) => hull
                .planes
                .iter()
                .map(|plane| {
                    let depths = hull
                        .points
                        .iter()
                        .map(|point| plane.offset - dot(plane.normal, *point));
                    depths.fold(Real::ZERO, Real::max)
                })
                .reduce(Real::min)
                .unwrap_or(Real::ZERO),
            (_, None) => Real::ZERO,
        }
    }
}

impl Geometry {
    pub(crate) fn proxy(&self) -> ShapeProxy {
        match self {
            Geometry::Sphere(ball) => make_proxy(&[ball.center], ball.radius),
            Geometry::Capsule(capsule) => {
                make_proxy(&[capsule.center1, capsule.center2], capsule.radius)
            }
            Geometry::Hull(hull) => make_proxy(get_hull_points(hull), Real::ZERO),
        }
    }

    fn mass(&self) -> MassData {
        match self {
            Geometry::Sphere(ball) => compute_sphere_mass(ball, Real::ONE),
            Geometry::Capsule(capsule) => compute_capsule_mass(capsule, Real::ONE),
            Geometry::Hull(hull) => compute_hull_mass(hull, Real::ONE),
        }
    }
}

struct Sum {
    volume: i128,
    turns: [[i128; 3]; 3],
}

fn columns(of: &Matrix3) -> [[Real; 3]; 3] {
    [of.cx, of.cy, of.cz].map(|column| [column.x, column.y, column.z])
}

pub(crate) fn mass_of(shapes: &[Placed], mass: Real) -> Option<MassData> {
    let corners: Vec<Vec3> = shapes.iter().flat_map(|placed| placed.corners(0)).collect();
    let radius = shapes
        .iter()
        .map(|placed| to_metres(placed.shape.radius()))
        .fold(Real::ZERO, Real::max);
    let doublings = doublings_for(&corners, radius);
    let parts = shapes
        .iter()
        .map(|placed| Some(placed.enlarged_geometry(doublings)?.mass()))
        .collect::<Option<Vec<MassData>>>()?;
    let volume: i128 = parts.iter().map(|part| i128::from(part.mass.raw())).sum();
    if volume <= 0 {
        return None;
    }
    let share = |pick: fn(&Vec3) -> Real| {
        let sum: i128 = parts
            .iter()
            .map(|part| i128::from(pick(&part.center).raw()) * i128::from(part.mass.raw()))
            .sum();
        Real::from_raw((sum / volume) as i64)
    };
    let center = Vec3 {
        x: share(|at| at.x),
        y: share(|at| at.y),
        z: share(|at| at.z),
    };
    let mut sum = Sum {
        volume,
        turns: [[0; 3]; 3],
    };
    for part in &parts {
        let away = [
            part.center.x - center.x,
            part.center.y - center.y,
            part.center.z - center.z,
        ]
        .map(|side| i128::from(side.raw()));
        let square: i128 = away.iter().map(|side| side * side).sum();
        let own = columns(&part.inertia);
        for column in 0..3 {
            for row in 0..3 {
                let spread = if row == column { square } else { 0 } - away[row] * away[column];
                let moved = (i128::from(part.mass.raw()) * (spread >> 16)) >> 16;
                sum.turns[column][row] += i128::from(own[column][row].raw()) + moved;
            }
        }
    }
    let scaled = |value: i128| {
        let whole = value * i128::from(mass.raw());
        let divisor = sum.volume << (2 * doublings);
        Real::from_raw(((whole + divisor / 2).div_euclid(divisor)) as i64)
    };
    let column = |at: usize| Vec3 {
        x: scaled(sum.turns[at][0]),
        y: scaled(sum.turns[at][1]),
        z: scaled(sum.turns[at][2]),
    };
    Some(MassData {
        mass,
        center: shrunk_vector(center, doublings),
        inertia: Matrix3 {
            cx: column(0),
            cy: column(1),
            cz: column(2),
        },
    })
}
