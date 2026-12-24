use super::*;
use crate::real::Real;

pub fn mul_transforms(a: Transform, b: Transform) -> Transform {
    Transform {
        p: add(rotate_vector(a.q, b.p), a.p),
        q: mul_quat(a.q, b.q),
    }
}

pub fn inv_mul_transforms(a: Transform, b: Transform) -> Transform {
    Transform {
        p: inv_rotate_vector(a.q, sub(b.p, a.p)),
        q: inv_mul_quat(a.q, b.q),
    }
}

pub fn invert_transform(t: Transform) -> Transform {
    Transform {
        p: inv_rotate_vector(t.q, neg(t.p)),
        q: conjugate(t.q),
    }
}

pub fn transform_point(t: Transform, v: Vec3) -> Vec3 {
    let rv = rotate_vector(t.q, v);
    add(rv, t.p)
}

pub fn inv_transform_point(t: Transform, v: Vec3) -> Vec3 {
    inv_rotate_vector(t.q, sub(v, t.p))
}

pub fn to_pos(v: Vec3) -> Pos {
    Pos {
        x: v.x,
        y: v.y,
        z: v.z,
    }
}

pub fn to_vec3(p: Pos) -> Vec3 {
    Vec3 {
        x: p.x,
        y: p.y,
        z: p.z,
    }
}

pub fn sub_pos(a: Pos, b: Pos) -> Vec3 {
    Vec3 {
        x: a.x - b.x,
        y: a.y - b.y,
        z: a.z - b.z,
    }
}

pub fn offset_pos(p: Pos, d: Vec3) -> Pos {
    Pos {
        x: p.x + d.x,
        y: p.y + d.y,
        z: p.z + d.z,
    }
}

pub fn lerp_position(a: Pos, b: Pos, t: Real) -> Pos {
    Pos {
        x: (fix!(1.0) - t) * a.x + t * b.x,
        y: (fix!(1.0) - t) * a.y + t * b.y,
        z: (fix!(1.0) - t) * a.z + t * b.z,
    }
}

pub fn transform_world_point(t: WorldTransform, p: Vec3) -> Pos {
    let r = rotate_vector(t.q, p);
    Pos {
        x: t.p.x + r.x,
        y: t.p.y + r.y,
        z: t.p.z + r.z,
    }
}

pub fn inv_transform_world_point(t: WorldTransform, p: Pos) -> Vec3 {
    let d = Vec3 {
        x: p.x - t.p.x,
        y: p.y - t.p.y,
        z: p.z - t.p.z,
    };
    inv_rotate_vector(t.q, d)
}

pub fn inv_mul_world_transforms(a: WorldTransform, b: WorldTransform) -> Transform {
    let d = Vec3 {
        x: b.p.x - a.p.x,
        y: b.p.y - a.p.y,
        z: b.p.z - a.p.z,
    };
    Transform {
        q: inv_mul_quat(a.q, b.q),
        p: inv_rotate_vector(a.q, d),
    }
}

pub fn mul_world_transforms(a: WorldTransform, b: Transform) -> WorldTransform {
    let r = rotate_vector(a.q, b.p);
    WorldTransform {
        q: mul_quat(a.q, b.q),
        p: Pos {
            x: a.p.x + r.x,
            y: a.p.y + r.y,
            z: a.p.z + r.z,
        },
    }
}

pub fn to_relative_transform(t: WorldTransform, base: Pos) -> Transform {
    Transform {
        q: t.q,
        p: Vec3 {
            x: t.p.x - base.x,
            y: t.p.y - base.y,
            z: t.p.z - base.z,
        },
    }
}

pub fn make_world_transform(t: Transform) -> WorldTransform {
    WorldTransform {
        p: to_pos(t.p),
        q: t.q,
    }
}

pub fn offset_aabb(local_box: Aabb, origin: Pos) -> Aabb {
    Aabb {
        lower_bound: add(origin, local_box.lower_bound),
        upper_bound: add(origin, local_box.upper_bound),
    }
}
