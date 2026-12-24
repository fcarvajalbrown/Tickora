use crate::constants::linear_slop;
use crate::core::NULL_INDEX;
use crate::math_functions::{Vec2, Vec3, dot_raw, sub2};
use crate::real::Real;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Point2D {
    pub p: Vec2,
    pub separation: Real,
    pub original_index: i32,
}

#[inline]
fn cross_2d(a: Vec2, b: Vec2, c: Vec2) -> i128 {
    let side = |from: Real, to: Real| to.raw() as i128 - from.raw() as i128;
    side(a.x, b.x) * side(a.y, c.y) - side(a.y, b.y) * side(a.x, c.x)
}

#[derive(Default)]
struct HullExtrema2D {
    min_x: usize,
    max_x: usize,
    min_y: usize,
    max_y: usize,
}

impl HullExtrema2D {
    fn contains(&self, index: usize) -> bool {
        [self.min_x, self.max_x, self.min_y, self.max_y].contains(&index)
    }
}

fn find_hull_extrema_2d(hull: &[Point2D]) -> HullExtrema2D {
    debug_assert!(!hull.is_empty());
    let mut extrema = HullExtrema2D::default();
    for (index, point) in hull.iter().enumerate().skip(1) {
        if point.p.x < hull[extrema.min_x].p.x {
            extrema.min_x = index;
        }
        if point.p.x > hull[extrema.max_x].p.x {
            extrema.max_x = index;
        }
        if point.p.y < hull[extrema.min_y].p.y {
            extrema.min_y = index;
        }
        if point.p.y > hull[extrema.max_y].p.y {
            extrema.max_y = index;
        }
    }
    extrema
}

pub fn simplify_hull_2d(hull: &mut [Point2D], count1: i32, target: i32) -> i32 {
    debug_assert!(target >= 3);

    if count1 <= 3 {
        return count1;
    }

    let linear_slop = linear_slop().raw() as i128;
    let area_tol = linear_slop * linear_slop / 4;
    let mut count2 = count1;

    loop {
        if target >= 4 && count2 <= 4 {
            break;
        }

        let extrema = find_hull_extrema_2d(&hull[..count2 as usize]);
        let mut min_area = 0;
        let mut min_index = NULL_INDEX;

        for i in 0..count2 {
            let prev = (i + count2 - 1) % count2;
            let next = (i + 1) % count2;
            let area = cross_2d(
                hull[prev as usize].p,
                hull[i as usize].p,
                hull[next as usize].p,
            );
            debug_assert!(area >= -(Real::ONE.raw() as i128));
            if target >= 4 && extrema.contains(i as usize) {
                continue;
            }

            if min_index == NULL_INDEX || area + area_tol < min_area {
                min_area = area;
                min_index = i;
            }
        }

        if min_index == NULL_INDEX || count2 <= 3 || (min_area > area_tol && count2 <= target) {
            break;
        }

        count2 -= 1;
        if min_index < count2 {
            hull.copy_within(
                (min_index + 1) as usize..(count2 + 1) as usize,
                min_index as usize,
            );
        }
    }

    count2
}

fn sort_2d(pts: &mut [Point2D], count: i32) {
    for i in 1..count {
        let base = pts[i as usize];
        let mut j = i - 1;
        while j >= 0
            && (pts[j as usize].p.x > base.p.x
                || (pts[j as usize].p.x == base.p.x && pts[j as usize].p.y > base.p.y))
        {
            pts[(j + 1) as usize] = pts[j as usize];
            j -= 1;
        }
        pts[(j + 1) as usize] = base;
    }
}

fn weld_2d(pts: &mut [Point2D], count1: i32) -> i32 {
    if count1 <= 1 {
        return count1;
    }

    let tolerance = (fix!(0.25) * linear_slop()).raw() as i128;
    let tol_sqr = tolerance * tolerance;

    let mut count2 = 1;
    let mut base_index = 0;
    for i in 1..count1 {
        let delta = sub2(pts[i as usize].p, pts[base_index as usize].p);
        let delta = Vec3::new(delta.x, delta.y, fix!(0.0));
        let distance_sqr = dot_raw(delta, delta);
        if distance_sqr < tol_sqr {
            if pts[i as usize].original_index < pts[base_index as usize].original_index {
                pts[base_index as usize] = pts[i as usize];
            }
        } else {
            pts[count2 as usize] = pts[i as usize];
            base_index = count2;
            count2 += 1;
        }
    }

    count2
}

pub fn hull_2d(pts: &mut [Point2D], count: i32, hull: &mut [Point2D]) -> i32 {
    let mut count1 = count;

    if count1 <= 0 {
        return 0;
    }

    if count1 == 1 {
        hull[0] = pts[0];
        return 1;
    }

    sort_2d(pts, count1);
    count1 = weld_2d(pts, count1);

    if count1 == 1 {
        hull[0] = pts[0];
        return 1;
    }

    if count1 == 2 {
        hull[0] = pts[0];
        hull[1] = pts[1];
        return 2;
    }

    let mut count2: i32 = 0;

    for i in 0..count1 {
        while count2 >= 2 {
            let area = cross_2d(
                hull[(count2 - 2) as usize].p,
                hull[(count2 - 1) as usize].p,
                pts[i as usize].p,
            );
            if area > 0 {
                break;
            }

            count2 -= 1;
        }

        debug_assert!(count2 < 2 * count1);
        hull[count2 as usize] = pts[i as usize];
        count2 += 1;
    }

    let lower_count = count2 + 1;

    let mut i = count1 - 2;
    while i >= 0 {
        while count2 >= lower_count {
            let area = cross_2d(
                hull[(count2 - 2) as usize].p,
                hull[(count2 - 1) as usize].p,
                pts[i as usize].p,
            );
            if area > 0 {
                break;
            }

            count2 -= 1;
        }

        debug_assert!(count2 < 2 * count1);
        hull[count2 as usize] = pts[i as usize];
        count2 += 1;
        i -= 1;
    }

    debug_assert!(hull[0].original_index == hull[(count2 - 1) as usize].original_index);
    count2 - 1
}
