use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_solver::math_functions::{
    Matrix3, Quat, Vec3, conjugate, is_valid_quat, make_matrix_from_quat, make_quat_from_matrix,
    mul_quat, normalize_quat,
};
use tickora_solver::trig::atan2;

use crate::units::{plain, solver_plain, to_fx, to_real};

pub(crate) const DEGREES_IN_A_RADIAN: Fx = Fx::from_raw(246_083_499_208);
const UPRIGHT: Fx = Fx::from_raw(Fx::ONE.raw() / 200);
const QUARTER_TURN: i64 = 90 << 32;
const ANGLE_BITS: u32 = 60;
const PI: i128 = 3_622_009_729_038_561_421;
const HALF_TURN: i128 = 180;

fn multiply(a: i128, b: i128) -> i128 {
    (a * b) >> ANGLE_BITS
}

fn series(first: i128, square: i128, mut step: i128) -> i128 {
    let mut term = first;
    let mut sum = first;
    while term != 0 {
        term = -multiply(term, square) / (step * (step + 1));
        sum += term;
        step += 2;
    }
    sum
}

pub fn sin_cos(degrees: Fx) -> (Fx, Fx) {
    let within = degrees.raw().rem_euclid(4 * QUARTER_TURN);
    let quarter = within / QUARTER_TURN;
    let rest = i128::from(within % QUARTER_TURN);
    let one = 1i128 << ANGLE_BITS;
    let angle = ((rest << 16) * (PI >> 16) / HALF_TURN) >> 32;
    let square = multiply(angle, angle);
    let to_fx = |value: i128| Fx::from_raw(((value + (1 << 27)) >> 28) as i64);
    let sine = to_fx(series(angle, square, 2));
    let cosine = to_fx(series(one, square, 1));
    match quarter {
        0 => (sine, cosine),
        1 => (cosine, -sine),
        2 => (-sine, -cosine),
        _ => (-cosine, sine),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Axes {
    pub forward: Location,
    pub right: Location,
    pub up: Location,
}

impl Axes {
    pub fn from_degrees(pitch: Fx, yaw: Fx, roll: Fx) -> Axes {
        let (sp, cp) = sin_cos(pitch);
        let (sy, cy) = sin_cos(yaw);
        let (sr, cr) = sin_cos(roll);
        Axes {
            forward: Location::new(cp * cy, cp * sy, sp),
            right: Location::new(sr * sp * cy - cr * sy, sr * sp * sy + cr * cy, -(sr * cp)),
            up: Location::new(-(cr * sp * cy + sr * sy), cy * sr - cr * sp * sy, cr * cp),
        }
    }

    pub fn turn(&self, point: Location) -> Location {
        let along = |pick: fn(&Location) -> Fx| {
            pick(&self.forward) * point.x + pick(&self.right) * point.y + pick(&self.up) * point.z
        };
        Location::new(
            along(|axis| axis.x),
            along(|axis| axis.y),
            along(|axis| axis.z),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rotation {
    pub x: Fx,
    pub y: Fx,
    pub z: Fx,
    pub w: Fx,
}

impl Default for Rotation {
    fn default() -> Rotation {
        Rotation::NONE
    }
}

impl Rotation {
    pub const NONE: Rotation = Rotation {
        x: Fx::ZERO,
        y: Fx::ZERO,
        z: Fx::ZERO,
        w: Fx::ONE,
    };

    pub fn from_degrees(pitch: Fx, yaw: Fx, roll: Fx) -> Rotation {
        Rotation::from_axes(&Axes::from_degrees(pitch, yaw, roll))
    }

    pub fn from_axes(axes: &Axes) -> Rotation {
        let matrix = Matrix3 {
            cx: solver_plain(axes.forward),
            cy: solver_plain(axes.right),
            cz: solver_plain(axes.up),
        };
        Rotation::from_solver(normalize_quat(make_quat_from_matrix(&matrix)))
    }

    pub fn axes(&self) -> Axes {
        let matrix = make_matrix_from_quat(self.to_solver());
        Axes {
            forward: plain(matrix.cx),
            right: plain(matrix.cy),
            up: plain(matrix.cz),
        }
    }

    pub fn after(&self, first: Rotation) -> Rotation {
        let turned = mul_quat(self.to_solver(), first.to_solver());
        Rotation::from_solver(normalize_quat(turned))
    }

    pub fn towards(&self, other: Rotation, share: Fx) -> Rotation {
        let along = self.x * other.x + self.y * other.y + self.z * other.z + self.w * other.w;
        let side = if along < Fx::ZERO { -Fx::ONE } else { Fx::ONE };
        let between = |from: Fx, to: Fx| from + (to * side - from) * share;
        let mixed = Rotation {
            x: between(self.x, other.x),
            y: between(self.y, other.y),
            z: between(self.z, other.z),
            w: between(self.w, other.w),
        };
        Rotation::from_solver(normalize_quat(mixed.to_solver()))
    }

    pub fn back(&self) -> Rotation {
        Rotation::from_solver(conjugate(self.to_solver()))
    }

    pub fn to_degrees(&self) -> [Fx; 3] {
        let axes = self.axes();
        let angle = |y: Fx, x: Fx| to_fx(atan2(to_real(y), to_real(x))) * DEGREES_IN_A_RADIAN;
        let flat = (axes.forward.x * axes.forward.x + axes.forward.y * axes.forward.y).sqrt();
        let pitch = angle(axes.forward.z, flat);
        if flat < UPRIGHT {
            return [pitch, angle(-axes.right.x, axes.right.y), Fx::ZERO];
        }
        let yaw = angle(axes.forward.y, axes.forward.x);
        [pitch, yaw, angle(-axes.right.z, axes.up.z)]
    }

    pub fn is_whole_turn(&self) -> bool {
        is_valid_quat(self.to_solver())
    }

    pub(crate) fn from_solver(q: Quat) -> Rotation {
        Rotation {
            x: to_fx(q.v.x),
            y: to_fx(q.v.y),
            z: to_fx(q.v.z),
            w: to_fx(q.s),
        }
    }

    pub(crate) fn to_solver(self) -> Quat {
        Quat {
            v: Vec3 {
                x: to_real(self.x),
                y: to_real(self.y),
                z: to_real(self.z),
            },
            s: to_real(self.w),
        }
    }
}
