use tickora_core::fx::{FRAC_BITS, Fx};
use tickora_core::noise::Location;

pub(crate) const UNITS_IN_A_CENTIMETRE: i128 = 200;
pub(crate) const FAR: i64 = 1 << 23;

pub(crate) type Whole3 = [i64; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Roll {
    pub from: [f64; 3],
    pub along: [f64; 3],
    pub start: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Plane {
    pub normal: Whole3,
    pub away: i64,
    pub roll: Option<Roll>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Point {
    pub over: [i128; 3],
    pub under: i128,
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

pub(crate) fn dot(a: Whole3, b: Whole3) -> i128 {
    (0..3).map(|k| i128::from(a[k]) * i128::from(b[k])).sum()
}

fn cross(a: Whole3, b: Whole3) -> [i128; 3] {
    let part = |i: usize, j: usize| {
        i128::from(a[i]) * i128::from(b[j]) - i128::from(a[j]) * i128::from(b[i])
    };
    [part(1, 2), part(2, 0), part(0, 1)]
}

impl Plane {
    pub fn through(normal: Whole3, point: Whole3) -> Plane {
        let shared = normal.iter().fold(0, |shared, part| gcd(shared, *part));
        let normal = normal.map(|part| part / shared.max(1));
        Plane {
            normal,
            away: dot(normal, point) as i64,
            roll: None,
        }
    }

    pub fn side(&self, point: &Point) -> i128 {
        let along: i128 = (0..3)
            .map(|k| i128::from(self.normal[k]) * point.over[k])
            .sum();
        (along - i128::from(self.away) * point.under).signum()
    }

    pub fn length(&self) -> f64 {
        (dot(self.normal, self.normal) as f64).sqrt()
    }

    pub fn direction(&self) -> [f64; 3] {
        let length = self.length();
        self.normal.map(|part| part as f64 / length)
    }

    pub fn distance(&self) -> f64 {
        self.away as f64 / self.length()
    }
}

pub(crate) fn meet(a: &Plane, b: &Plane, c: &Plane) -> Point {
    let ways = [
        (a.away, cross(b.normal, c.normal)),
        (b.away, cross(c.normal, a.normal)),
        (c.away, cross(a.normal, b.normal)),
    ];
    let under: i128 = (0..3).map(|k| i128::from(a.normal[k]) * ways[0].1[k]).sum();
    debug_assert!(under != 0, "three planes of a corner meet in one point");
    let sign = if under < 0 { -1 } else { 1 };
    let over = [0, 1, 2].map(|k| {
        let sum: i128 = ways
            .iter()
            .map(|(away, way)| i128::from(*away) * way[k])
            .sum();
        sum * sign
    });
    Point {
        over,
        under: under * sign,
    }
}

impl Point {
    pub fn place(&self) -> Location {
        let whole = self.under * UNITS_IN_A_CENTIMETRE;
        let [x, y, z] = self.over.map(|over| {
            let twice = (over << (FRAC_BITS + 1)) + whole;
            Fx::from_raw(twice.div_euclid(2 * whole) as i64)
        });
        Location::new(x, y, z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_largest_numbers_fit_with_room_to_spare() {
        let long = 1 << 21;
        let plane = |normal: Whole3, away: i64| Plane {
            normal,
            away,
            roll: None,
        };
        let away = 1 << 45;
        let one = plane([long, long, -long], away);
        let two = plane([-long, long, long], -away);
        let three = plane([long, -long, long], away);
        let corner = meet(&one, &two, &three);
        for side in [one, two, three] {
            assert_eq!(side.side(&corner), 0);
        }
        assert_eq!(plane([long, long, long], -away).side(&corner), 1);
        let place = corner.place();
        assert_eq!(place.y.to_f64(), 0.0);
        assert!((place.x.to_f64() - f64::from(1 << 24) / 200.0).abs() < 1e-6);
    }

    #[test]
    fn the_same_corner_from_other_planes_has_the_same_place() {
        let slope = Plane::through([-3, 0, 7], [0, 0, 1]);
        let side = Plane::through([0, 1, 0], [0, 5, 0]);
        let end = Plane::through([1, 0, 0], [10, 0, 0]);
        let skew = Plane::through([1, 1, 0], [10, 5, 0]);
        let one = meet(&slope, &side, &end);
        let other = meet(&skew, &end, &slope);
        assert_eq!(one.place(), other.place());
        assert_eq!(side.side(&other), 0);
    }
}
