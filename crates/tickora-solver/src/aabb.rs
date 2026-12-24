use crate::math_functions::{
    Aabb, Vec3, abs_float, clamp_float, length, max_float, min_float, mul_sv, sub,
};
use crate::real::Real;

pub fn perimeter(a: Aabb) -> Real {
    let wx = a.upper_bound.x - a.lower_bound.x;
    let wy = a.upper_bound.y - a.lower_bound.y;
    let wz = a.upper_bound.z - a.lower_bound.z;
    fix!(2.0) * (wx * wz + wy * wx + wz * wy)
}

pub fn enlarge_aabb(a: &mut Aabb, b: Aabb) -> bool {
    let mut changed = false;
    if b.lower_bound.x < a.lower_bound.x {
        a.lower_bound.x = b.lower_bound.x;
        changed = true;
    }

    if b.lower_bound.y < a.lower_bound.y {
        a.lower_bound.y = b.lower_bound.y;
        changed = true;
    }

    if b.lower_bound.z < a.lower_bound.z {
        a.lower_bound.z = b.lower_bound.z;
        changed = true;
    }

    if a.upper_bound.x < b.upper_bound.x {
        a.upper_bound.x = b.upper_bound.x;
        changed = true;
    }

    if a.upper_bound.y < b.upper_bound.y {
        a.upper_bound.y = b.upper_bound.y;
        changed = true;
    }

    if a.upper_bound.z < b.upper_bound.z {
        a.upper_bound.z = b.upper_bound.z;
        changed = true;
    }

    changed
}

pub fn farthest_point_on_aabb(b: Aabb, p: Vec3) -> Vec3 {
    Vec3 {
        x: if (p.x - b.lower_bound.x) > (b.upper_bound.x - p.x) {
            b.lower_bound.x
        } else {
            b.upper_bound.x
        },
        y: if (p.y - b.lower_bound.y) > (b.upper_bound.y - p.y) {
            b.lower_bound.y
        } else {
            b.upper_bound.y
        },
        z: if (p.z - b.lower_bound.z) > (b.upper_bound.z - p.z) {
            b.lower_bound.z
        } else {
            b.upper_bound.z
        },
    }
}

fn clip_slab(
    ray_component: Real,
    ray_start: Real,
    box_min: Real,
    box_max: Real,
    t_min: &mut Real,
    t_max: &mut Real,
) -> bool {
    if abs_float(ray_component) < Real::EPSILON {
        if ray_start < box_min || ray_start > box_max {
            return false;
        }
    } else {
        let mut t1 = (box_min - ray_start) / ray_component;
        let mut t2 = (box_max - ray_start) / ray_component;

        if t1 > t2 {
            core::mem::swap(&mut t1, &mut t2);
        }

        *t_min = max_float(*t_min, t1);
        *t_max = min_float(*t_max, t2);

        if *t_min > *t_max {
            return false;
        }
    }
    true
}

pub fn ray_cast_aabb(
    a: Aabb,
    p1: Vec3,
    p2: Vec3,
    min_fraction: &mut Real,
    max_fraction: &mut Real,
) -> bool {
    let d = sub(p2, p1);
    let ray_length = length(d);

    if ray_length < Real::EPSILON {
        if p1.x >= a.lower_bound.x
            && p1.x <= a.upper_bound.x
            && p1.y >= a.lower_bound.y
            && p1.y <= a.upper_bound.y
            && p1.z >= a.lower_bound.z
            && p1.z <= a.upper_bound.z
        {
            *min_fraction = fix!(0.0);
            *max_fraction = fix!(0.0);
            return true;
        }

        return false;
    }

    let ray_dir = mul_sv(fix!(1.0) / ray_length, d);

    let mut t_min = fix!(0.0);
    let mut t_max = ray_length;

    if !clip_slab(
        ray_dir.x,
        p1.x,
        a.lower_bound.x,
        a.upper_bound.x,
        &mut t_min,
        &mut t_max,
    ) {
        return false;
    }

    if !clip_slab(
        ray_dir.y,
        p1.y,
        a.lower_bound.y,
        a.upper_bound.y,
        &mut t_min,
        &mut t_max,
    ) {
        return false;
    }

    if !clip_slab(
        ray_dir.z,
        p1.z,
        a.lower_bound.z,
        a.upper_bound.z,
        &mut t_min,
        &mut t_max,
    ) {
        return false;
    }

    if t_max < fix!(0.0) {
        return false;
    }

    *min_fraction = clamp_float(t_min / ray_length, fix!(0.0), fix!(1.0));
    *max_fraction = clamp_float(t_max / ray_length, fix!(0.0), fix!(1.0));

    true
}
