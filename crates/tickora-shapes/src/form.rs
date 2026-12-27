use tickora_core::fx::{FRAC_BITS, Fx};
use tickora_physics::turn::sin_cos;

use crate::plane::{Plane, Roll, UNITS_IN_A_CENTIMETRE};
use crate::polygon::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    Box,
    Wedge,
    Stairs { steps: u32 },
    Cylinder { sides: u32 },
}

fn plane(normal: [i64; 3], point: [i64; 3]) -> Plane {
    Plane::through(normal, point)
}

fn block([low, high]: [[i64; 3]; 2]) -> Cell {
    let mut cell = Cell::with_capacity(6);
    for axis in 0..3 {
        let mut normal = [0; 3];
        normal[axis] = 1;
        cell.push(plane(normal, high));
        normal[axis] = -1;
        cell.push(plane(normal, low));
    }
    cell
}

fn turning([a, b, c]: [[i64; 2]; 3]) -> i64 {
    (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
}

fn half_round(points: impl Iterator<Item = [i64; 2]>) -> Vec<[i64; 2]> {
    let mut kept: Vec<[i64; 2]> = Vec::new();
    for point in points {
        while let [.., before, last] = kept[..]
            && turning([before, last, point]) <= 0
        {
            kept.pop();
        }
        kept.push(point);
    }
    kept.pop();
    kept
}

fn round_about(mut points: Vec<[i64; 2]>) -> Vec<[i64; 2]> {
    points.sort_unstable();
    points.dedup();
    let mut round = half_round(points.iter().copied());
    round.extend(half_round(points.iter().rev().copied()));
    round
}

fn ring([half_x, half_y]: [i64; 2], sides: u32) -> Vec<[i64; 2]> {
    let scaled = |half: i64, share: Fx| {
        let twice = 2 * i128::from(half) * i128::from(share.raw()) + (1 << FRAC_BITS);
        (twice >> (FRAC_BITS + 1)) as i64
    };
    let corner = |side: u32| {
        let degrees = Fx::from_ratio(360 * i64::from(side), i64::from(sides));
        let (sine, cosine) = sin_cos(degrees);
        [scaled(half_x, cosine), scaled(half_y, sine)]
    };
    round_about((0..sides).map(corner).collect())
}

fn cylinder(half: [i64; 2], high: i64, sides: u32) -> Cell {
    let round = ring(half, sides);
    let mut cell = vec![plane([0, 0, 1], [0, 0, high]), plane([0, 0, -1], [0; 3])];
    let mut start = 0.0;
    for (at, from) in round.iter().enumerate() {
        let to = round[(at + 1) % round.len()];
        let way = [to[0] - from[0], to[1] - from[1]];
        let long = ((way[0] * way[0] + way[1] * way[1]) as f64).sqrt();
        let centimetres = |units: i64| units as f64 / UNITS_IN_A_CENTIMETRE as f64;
        cell.push(Plane {
            roll: Some(Roll {
                from: [centimetres(from[0]), centimetres(from[1]), 0.0],
                along: [-(way[0] as f64) / long, -(way[1] as f64) / long, 0.0],
                start: -start,
            }),
            ..plane([way[1], -way[0], 0], [from[0], from[1], 0])
        });
        start += long / UNITS_IN_A_CENTIMETRE as f64;
    }
    cell
}

fn stairs([x, y]: [i64; 2], high: i64, steps: u32) -> Vec<Cell> {
    let steps = i64::from(steps);
    let part = |whole: i64, step: i64| whole * step / steps;
    let step = |step: i64| {
        block([
            [part(2 * x, step) - x, -y, 0],
            [part(2 * x, step + 1) - x, y, part(high, step + 1)],
        ])
    };
    (0..steps).map(step).collect()
}

impl Form {
    pub(crate) fn cells(self, size: [i64; 3]) -> Vec<Cell> {
        let [x, y, z] = [size[0], size[1], 2 * size[2]];
        match self {
            Form::Box => vec![block([[-x, -y, 0], [x, y, z]])],
            Form::Wedge => {
                let mut cell = block([[-x, -y, 0], [x, y, z]]);
                cell.retain(|side| side.normal != [0, 0, 1] && side.normal != [-1, 0, 0]);
                cell.push(plane([-z, 0, 2 * x], [-x, 0, 0]));
                vec![cell]
            }
            Form::Stairs { steps } => stairs([x, y], z, steps),
            Form::Cylinder { sides } => vec![cylinder([x, y], z, sides)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_turns_one_way_however_small_it_is() {
        for half in [[100, 100], [100, 5_000], [1_000_000, 1_000_000]] {
            for sides in [3, 4, 7, 24, 64] {
                let ring = ring(half, sides);
                assert!(ring.len() >= 3 && ring.len() <= sides as usize);
                for at in 0..ring.len() {
                    let next = [0, 1, 2].map(|step| ring[(at + step) % ring.len()]);
                    assert!(turning(next) > 0, "{half:?} {sides}");
                }
            }
        }
        assert_eq!(ring([500, 500], 24).len(), 24);
        assert_eq!(
            ring([100, 200], 4),
            [[-100, 0], [0, -200], [100, 0], [0, 200]]
        );
    }
}
