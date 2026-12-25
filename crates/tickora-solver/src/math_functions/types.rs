use crate::real::Real;

pub use crate::trig::{CosSin, PI};
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Vec2 {
    pub x: Real,
    pub y: Real,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Vec3 {
    pub x: Real,
    pub y: Real,
    pub z: Real,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Quat {
    pub v: Vec3,
    pub s: Real,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Transform {
    pub p: Vec3,
    pub q: Quat,
}

pub type Pos = Vec3;

pub type WorldTransform = Transform;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Matrix3 {
    pub cx: Vec3,
    pub cy: Vec3,
    pub cz: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Aabb {
    pub lower_bound: Vec3,
    pub upper_bound: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Plane {
    pub normal: Vec3,
    pub offset: Real,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentDistanceResult {
    pub point1: Vec3,
    pub fraction1: Real,
    pub point2: Vec3,
    pub fraction2: Real,
}

pub const DEG_TO_RAD: Real = fix!(0.01745329251);

pub const RAD_TO_DEG: Real = fix!(57.2957795131);

pub const MIN_SCALE: Real = fix!(0.01);

pub const VEC2_ZERO: Vec2 = Vec2 {
    x: fix!(0.0),
    y: fix!(0.0),
};

pub const VEC3_ZERO: Vec3 = Vec3 {
    x: fix!(0.0),
    y: fix!(0.0),
    z: fix!(0.0),
};
pub const VEC3_ONE: Vec3 = Vec3 {
    x: fix!(1.0),
    y: fix!(1.0),
    z: fix!(1.0),
};
pub const VEC3_AXIS_X: Vec3 = Vec3 {
    x: fix!(1.0),
    y: fix!(0.0),
    z: fix!(0.0),
};
pub const VEC3_AXIS_Y: Vec3 = Vec3 {
    x: fix!(0.0),
    y: fix!(1.0),
    z: fix!(0.0),
};
pub const VEC3_AXIS_Z: Vec3 = Vec3 {
    x: fix!(0.0),
    y: fix!(0.0),
    z: fix!(1.0),
};
pub const QUAT_IDENTITY: Quat = Quat {
    v: Vec3 {
        x: fix!(0.0),
        y: fix!(0.0),
        z: fix!(0.0),
    },
    s: fix!(1.0),
};
pub const TRANSFORM_IDENTITY: Transform = Transform {
    p: Vec3 {
        x: fix!(0.0),
        y: fix!(0.0),
        z: fix!(0.0),
    },
    q: Quat {
        v: Vec3 {
            x: fix!(0.0),
            y: fix!(0.0),
            z: fix!(0.0),
        },
        s: fix!(1.0),
    },
};
pub const MAT3_ZERO: Matrix3 = Matrix3 {
    cx: Vec3 {
        x: fix!(0.0),
        y: fix!(0.0),
        z: fix!(0.0),
    },
    cy: Vec3 {
        x: fix!(0.0),
        y: fix!(0.0),
        z: fix!(0.0),
    },
    cz: Vec3 {
        x: fix!(0.0),
        y: fix!(0.0),
        z: fix!(0.0),
    },
};
pub const MAT3_IDENTITY: Matrix3 = Matrix3 {
    cx: Vec3 {
        x: fix!(1.0),
        y: fix!(0.0),
        z: fix!(0.0),
    },
    cy: Vec3 {
        x: fix!(0.0),
        y: fix!(1.0),
        z: fix!(0.0),
    },
    cz: Vec3 {
        x: fix!(0.0),
        y: fix!(0.0),
        z: fix!(1.0),
    },
};

pub const POS_ZERO: Pos = VEC3_ZERO;

pub const WORLD_TRANSFORM_IDENTITY: WorldTransform = TRANSFORM_IDENTITY;

impl Vec2 {
    pub const fn new(x: Real, y: Real) -> Self {
        Vec2 { x, y }
    }
}

impl Vec3 {
    pub const fn new(x: Real, y: Real, z: Real) -> Self {
        Vec3 { x, y, z }
    }
}

impl Quat {
    pub const fn new(v: Vec3, s: Real) -> Self {
        Quat { v, s }
    }
}

impl Transform {
    pub const fn new(p: Vec3, q: Quat) -> Self {
        Transform { p, q }
    }
}

impl core::ops::AddAssign for Vec3 {
    fn add_assign(&mut self, b: Vec3) {
        self.x += b.x;
        self.y += b.y;
        self.z += b.z;
    }
}

impl core::ops::SubAssign for Vec3 {
    fn sub_assign(&mut self, b: Vec3) {
        self.x -= b.x;
        self.y -= b.y;
        self.z -= b.z;
    }
}

impl core::ops::MulAssign<Real> for Vec3 {
    fn mul_assign(&mut self, b: Real) {
        self.x *= b;
        self.y *= b;
        self.z *= b;
    }
}

impl core::ops::Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        Vec3 {
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }
}

impl core::ops::Add for Vec3 {
    type Output = Vec3;
    fn add(self, b: Vec3) -> Vec3 {
        Vec3 {
            x: self.x + b.x,
            y: self.y + b.y,
            z: self.z + b.z,
        }
    }
}

impl core::ops::Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, b: Vec3) -> Vec3 {
        Vec3 {
            x: self.x - b.x,
            y: self.y - b.y,
            z: self.z - b.z,
        }
    }
}

impl core::ops::Mul<Vec3> for Real {
    type Output = Vec3;
    fn mul(self, b: Vec3) -> Vec3 {
        Vec3 {
            x: self * b.x,
            y: self * b.y,
            z: self * b.z,
        }
    }
}

impl core::ops::Mul<Real> for Vec3 {
    type Output = Vec3;
    fn mul(self, b: Real) -> Vec3 {
        Vec3 {
            x: self.x * b,
            y: self.y * b,
            z: self.z * b,
        }
    }
}

impl core::ops::Mul for Vec3 {
    type Output = Vec3;
    fn mul(self, b: Vec3) -> Vec3 {
        Vec3 {
            x: self.x * b.x,
            y: self.y * b.y,
            z: self.z * b.z,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum TriangleFeature {
    #[default]
    None = 0,
    TriangleFace = 1,
    HullFace = 2,
    Edge1 = 3,
    Edge2 = 4,
    Edge3 = 5,
    Vertex1 = 6,
    Vertex2 = 7,
    Vertex3 = 8,
}
