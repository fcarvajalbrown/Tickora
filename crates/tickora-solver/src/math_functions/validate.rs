use super::*;
use crate::constants;
use crate::real::Real;

pub fn is_valid_float(a: Real) -> bool {
    a.is_valid()
}

pub fn is_valid_vec3(a: Vec3) -> bool {
    a.x.is_valid() && a.y.is_valid() && a.z.is_valid()
}

pub fn is_valid_quat(a: Quat) -> bool {
    is_valid_vec3(a.v) && a.s.is_valid() && is_normalized_quat(a)
}

pub fn is_valid_transform(a: Transform) -> bool {
    is_valid_vec3(a.p) && is_valid_quat(a.q)
}

pub fn is_valid_matrix3(a: Matrix3) -> bool {
    is_valid_vec3(a.cx) && is_valid_vec3(a.cy) && is_valid_vec3(a.cz)
}

pub fn is_valid_aabb(a: Aabb) -> bool {
    if !is_valid_vec3(a.lower_bound) {
        return false;
    }

    if !is_valid_vec3(a.upper_bound) {
        return false;
    }

    if a.lower_bound.x > a.upper_bound.x {
        return false;
    }

    if a.lower_bound.y > a.upper_bound.y {
        return false;
    }

    if a.lower_bound.z > a.upper_bound.z {
        return false;
    }

    true
}

pub fn is_bounded_aabb(a: Aabb) -> bool {
    let huge = constants::huge();
    if a.lower_bound.x < -huge || a.lower_bound.y < -huge || a.lower_bound.z < -huge {
        return false;
    }

    if a.upper_bound.x > huge || a.upper_bound.y > huge || a.upper_bound.z > huge {
        return false;
    }

    true
}

pub fn is_sane_aabb(a: Aabb) -> bool {
    if !is_valid_aabb(a) {
        return false;
    }

    let huge = constants::huge();
    if a.lower_bound.x < -huge || a.lower_bound.y < -huge || a.lower_bound.z < -huge {
        return false;
    }

    if a.upper_bound.x > huge || a.upper_bound.y > huge || a.upper_bound.z > huge {
        return false;
    }

    true
}

pub fn is_valid_plane(a: Plane) -> bool {
    if !is_valid_vec3(a.normal) {
        return false;
    }

    if !is_normalized(a.normal) {
        return false;
    }

    is_valid_float(a.offset)
}

pub fn is_valid_position(p: Pos) -> bool {
    is_valid_vec3(p)
}

pub fn is_valid_world_transform(t: WorldTransform) -> bool {
    is_valid_position(t.p) && is_valid_quat(t.q)
}
