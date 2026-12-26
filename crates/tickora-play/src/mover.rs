use tickora_audio::math::{TABLE_ONE, cosine, sine};
use tickora_audio::mixer::yaw_phase;
use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;

use crate::grid::{Grid, Tile};

pub const FULL_TURN: i32 = 36_000;
pub const FULL_LEAN: i64 = 100;
const HALF_SQRT_2: Fx = Fx::from_raw(3_037_000_500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoverTuning {
    pub walk_cm_per_tick: Fx,
    pub run_cm_per_tick: Fx,
    pub half_width_cm: i32,
    pub max_pitch: i32,
    pub walk_stride_cm: i32,
    pub run_stride_cm: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Mover {
    pub yaw: i32,
    pub pitch: i32,
    pub forward: i8,
    pub right: i8,
    pub running: bool,
    pub stride: Fx,
    #[serde(default)]
    pub lean: [i8; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stride {
    pub to: Location,
    pub footfall: bool,
}

impl Mover {
    pub fn turn(&mut self, tuning: &MoverTuning, yaw: i32, pitch: i32) {
        self.yaw = (self.yaw + yaw).rem_euclid(FULL_TURN);
        self.pitch = (self.pitch + pitch).clamp(-tuning.max_pitch, tuning.max_pitch);
    }

    pub fn velocity(&self, tuning: &MoverTuning) -> [Fx; 2] {
        let speed = if self.running {
            tuning.run_cm_per_tick
        } else {
            tuning.walk_cm_per_tick
        };
        let [ahead_x, ahead_y] = heading(self.yaw);
        if let Some([forward, right]) = leaning(self.lean) {
            return [
                (ahead_x * forward - ahead_y * right) * speed,
                (ahead_y * forward + ahead_x * right) * speed,
            ];
        }
        let (forward, right) = (i32::from(self.forward), i32::from(self.right));
        let speed = if forward != 0 && right != 0 {
            speed * HALF_SQRT_2
        } else {
            speed
        };
        let (forward, right) = (Fx::from_int(forward), Fx::from_int(right));
        [
            (ahead_x * forward - ahead_y * right) * speed,
            (ahead_y * forward + ahead_x * right) * speed,
        ]
    }

    pub fn step(&mut self, tuning: &MoverTuning, grid: &Grid, from: Location) -> Stride {
        let to = slide(grid, tuning.half_width_cm, from, self.velocity(tuning));
        let length = if self.running {
            tuning.run_stride_cm
        } else {
            tuning.walk_stride_cm
        };
        Stride {
            to,
            footfall: footfall(&mut self.stride, distance(from, to), length),
        }
    }
}

impl Component for Mover {
    const NAME: &'static str = "mover";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_i32(self.yaw);
        hasher.write_i32(self.pitch);
        hasher.write_i32(i32::from(self.forward));
        hasher.write_i32(i32::from(self.right));
        hasher.write_bool(self.running);
        self.stride.hash_into(hasher);
        if self.lean != [0, 0] {
            hasher.write_bytes(&self.lean.map(|part| part.to_le_bytes()[0]));
        }
    }

    fn fields(&self) -> Fields {
        let mut fields = vec![
            ("yaw", FieldValue::Int(i64::from(self.yaw))),
            ("pitch", FieldValue::Int(i64::from(self.pitch))),
            ("forward", FieldValue::Int(i64::from(self.forward))),
            ("right", FieldValue::Int(i64::from(self.right))),
            ("running", FieldValue::Bool(self.running)),
            ("stride", FieldValue::Fx(self.stride)),
        ];
        if self.lean != [0, 0] {
            fields.push(("lean_forward", FieldValue::Int(self.lean[0].into())));
            fields.push(("lean_right", FieldValue::Int(self.lean[1].into())));
        }
        fields
    }
}

pub fn leaning(lean: [i8; 2]) -> Option<[Fx; 2]> {
    if lean == [0, 0] {
        return None;
    }
    let [forward, right] = lean.map(|part| Fx::from_ratio(part.into(), FULL_LEAN));
    let length = (forward * forward + right * right).sqrt();
    Some(if length > Fx::ONE {
        [forward / length, right / length]
    } else {
        [forward, right]
    })
}

pub fn heading(yaw: i32) -> [Fx; 2] {
    let phase = yaw_phase(Fx::from_ratio(i64::from(yaw), 100));
    let unit = |value: i32| Fx::from_ratio(i64::from(value), i64::from(TABLE_ONE));
    [unit(cosine(phase)), unit(sine(phase))]
}

pub fn slide(grid: &Grid, half_width_cm: i32, from: Location, velocity: [Fx; 2]) -> Location {
    let longest = Fx::from_int(grid.tile_cm());
    let stop = |mut at: Fx, mut left: Fx, is_free: &dyn Fn(Fx) -> bool| {
        while left != Fx::ZERO {
            let step = left.clamp(-longest, longest);
            let to = stop_at_wall(grid.tile_cm(), half_width_cm, at, step, is_free);
            if to != at + step {
                return to;
            }
            at = to;
            left -= step;
        }
        at
    };
    let mut at = from;
    at.x = stop(at.x, velocity[0], &|x| {
        is_free(grid, half_width_cm, x, at.y)
    });
    at.y = stop(at.y, velocity[1], &|y| {
        is_free(grid, half_width_cm, at.x, y)
    });
    at
}

pub fn distance(a: Location, b: Location) -> Fx {
    let dx = i128::from(b.x.raw()) - i128::from(a.x.raw());
    let dy = i128::from(b.y.raw()) - i128::from(a.y.raw());
    let length = (dx * dx + dy * dy).unsigned_abs().isqrt();
    Fx::from_raw(i64::try_from(length).unwrap_or(i64::MAX))
}

pub fn approach(from: Location, to: Location, speed: Fx) -> Location {
    let length = distance(from, to);
    if length <= speed {
        let mut arrived = from;
        arrived.x = to.x;
        arrived.y = to.y;
        return arrived;
    }
    let part = |from: Fx, to: Fx| {
        let delta = i128::from(to.raw()) - i128::from(from.raw());
        let step = delta * i128::from(speed.raw()) / i128::from(length.raw());
        from + Fx::from_raw(step as i64)
    };
    let mut next = from;
    next.x = part(from.x, to.x);
    next.y = part(from.y, to.y);
    next
}

const LOOKS_AHEAD_CM: i32 = 300;
const BODY_HALF_CM: i32 = 35;
const SPARE_CM: i32 = 8;

pub fn pass_beside(
    grid: &Grid,
    from: Location,
    to: Location,
    standing: Location,
    room_cm: i32,
) -> Location {
    let stride = distance(from, to);
    if stride == Fx::ZERO {
        return to;
    }
    let [ahead_x, ahead_y] = [(to.x - from.x) / stride, (to.y - from.y) / stride];
    let [apart_x, apart_y] = [standing.x - from.x, standing.y - from.y];
    let along = apart_x * ahead_x + apart_y * ahead_y;
    let across = apart_y * ahead_x - apart_x * ahead_y;
    let room = Fx::from_int(room_cm);
    if along <= Fx::ZERO || along > Fx::from_int(LOOKS_AHEAD_CM) || across.abs() >= room {
        return to;
    }
    let lane = room + Fx::from_int(SPARE_CM);
    let mut asides = [across - lane, across + lane];
    asides.sort_by_key(|aside| aside.abs());
    let beside = |aside: Fx| {
        let mut at = from;
        at.x += ahead_x * along - ahead_y * aside;
        at.y += ahead_y * along + ahead_x * aside;
        at
    };
    asides
        .into_iter()
        .map(beside)
        .find(|at| is_free(grid, BODY_HALF_CM, at.x, at.y) && grid.line_clear(&from, at))
        .map_or(to, |at| {
            let next = approach(from, at, stride);
            pushed_out(standing, next, room.min(distance(from, standing)))
        })
}

fn pushed_out(standing: Location, at: Location, room: Fx) -> Location {
    let apart = distance(standing, at);
    if apart >= room || apart == Fx::ZERO {
        return at;
    }
    let mut out = at;
    out.x = standing.x + (at.x - standing.x) / apart * (room + Fx::ONE);
    out.y = standing.y + (at.y - standing.y) / apart * (room + Fx::ONE);
    out
}

pub fn footfall(stride: &mut Fx, travelled: Fx, length_cm: i32) -> bool {
    if travelled == Fx::ZERO {
        return false;
    }
    *stride += travelled;
    let length = Fx::from_int(length_cm);
    let fell = *stride >= length;
    if fell {
        *stride -= length;
    }
    fell
}

pub fn is_free(grid: &Grid, half_width_cm: i32, x: Fx, y: Fx) -> bool {
    let half = Fx::from_int(half_width_cm);
    let high = half - Fx::EPSILON;
    let low = grid.tile_at(x - half, y - half);
    let high = grid.tile_at(x + high, y + high);
    let mut rows = low.row.min(high.row)..=low.row.max(high.row);
    let columns = low.column.min(high.column)..=low.column.max(high.column);
    rows.all(|row| {
        columns
            .clone()
            .all(|column| !grid.blocks_walking(Tile::new(row, column)))
    })
}

pub fn clear_of(grid: &Grid, half_width_cm: i32, at: Location, tile: Tile) -> Location {
    let reach = Fx::from_int(grid.tile_cm() / 2 + half_width_cm);
    let centre = grid.centre(tile);
    let (across, along) = (at.x - centre.x, at.y - centre.y);
    let depth = |offset: Fx| reach - offset.max(-offset);
    if depth(across) <= Fx::ZERO || depth(along) <= Fx::ZERO {
        return at;
    }
    let edge = |middle: Fx, offset: Fx| {
        if offset < Fx::ZERO {
            middle - reach
        } else {
            middle + reach
        }
    };
    let mut clear = at;
    if depth(across) <= depth(along) {
        clear.x = edge(centre.x, across);
    } else {
        clear.y = edge(centre.y, along);
    }
    clear
}

fn stop_at_wall(
    tile_cm: i32,
    half_width_cm: i32,
    from: Fx,
    step: Fx,
    is_free: &dyn Fn(Fx) -> bool,
) -> Fx {
    let to = from + step;
    if is_free(to) {
        return to;
    }
    let half = Fx::from_int(half_width_cm);
    let tile = i64::from(tile_cm);
    let edge = if step > Fx::ZERO {
        let index = (to + half).floor_to_int().div_euclid(tile);
        Fx::from_int((index * tile) as i32) - half
    } else {
        let index = (to - half).floor_to_int().div_euclid(tile) + 1;
        Fx::from_int((index * tile) as i32) + half
    };
    if is_free(edge) { edge } else { from }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{Cell, Legend};

    const TUNING: MoverTuning = MoverTuning {
        walk_cm_per_tick: Fx::from_int(6),
        run_cm_per_tick: Fx::from_int(12),
        half_width_cm: 25,
        max_pitch: 4_500,
        walk_stride_cm: 60,
        run_stride_cm: 120,
    };

    fn room() -> Grid {
        let legend = Legend::new(&[Cell::open(b' '), Cell::wall(b'H')], b'H', 100).unwrap();
        Grid::parse(legend, "HHHHH\nH   H\nH   H\nHHHHH").unwrap()
    }

    #[test]
    fn a_mover_stops_flush_with_each_wall_and_slides_along_it() {
        let grid = room();
        for (yaw, x, y) in [
            (0, Some(275), None),
            (9_000, None, Some(375)),
            (18_000, Some(125), None),
            (27_000, None, Some(125)),
        ] {
            let mut mover = Mover {
                yaw,
                forward: 1,
                ..Mover::default()
            };
            let mut at = grid.centre(Tile::new(2, 2));
            for _ in 0..100 {
                at = mover.step(&TUNING, &grid, at).to;
                assert!(is_free(&grid, TUNING.half_width_cm, at.x, at.y));
            }
            assert!(x.is_none_or(|x| at.x == Fx::from_int(x)), "yaw {yaw}");
            assert!(y.is_none_or(|y| at.y == Fx::from_int(y)), "yaw {yaw}");
            assert!(!mover.step(&TUNING, &grid, at).footfall);
        }
    }

    fn walked_past(aside_cm: i32) -> (Fx, bool) {
        let legend = Legend::new(&[Cell::open(b' '), Cell::wall(b'H')], b'H', 300).unwrap();
        let grid = Grid::parse(legend, "HHHHHHH\nH     H\nHHHHHHH").unwrap();
        let mut standing = grid.centre(Tile::new(1, 3));
        standing.x += Fx::from_int(aside_cm);
        let mut at = grid.centre(Tile::new(1, 1));
        let goal = grid.centre(Tile::new(1, 5));
        let mut nearest = distance(at, standing);
        for _ in 0..400 {
            let next = grid.next_step(grid.tile_at(at.x, at.y), Tile::new(1, 5));
            let to = approach(
                at,
                next.map_or(goal, |tile| grid.centre(tile)),
                Fx::from_int(4),
            );
            at = pass_beside(&grid, at, to, standing, 106);
            nearest = nearest.min(distance(at, standing));
        }
        (nearest, at == goal)
    }

    #[test]
    fn it_passes_somebody_who_stands_in_its_way_and_still_arrives() {
        for aside in [-115, -60, -20, 0, 20, 60, 115] {
            let (nearest, arrived) = walked_past(aside);
            assert!(
                nearest >= Fx::from_int(106),
                "{aside}: {}",
                nearest.to_f64()
            );
            assert!(arrived, "{aside}");
        }
    }

    fn pillar(tile_cm: i32) -> Grid {
        let legend = Legend::new(&[Cell::open(b' '), Cell::wall(b'H')], b'H', tile_cm).unwrap();
        Grid::parse(
            legend,
            "HHHHHHHHH\nH       H\nH   H   H\nH       H\nHHHHHHHHH",
        )
        .unwrap()
    }

    #[test]
    fn a_body_wider_than_a_tile_stops_at_a_single_wall_tile() {
        let grid = pillar(50);
        let start = grid.centre(Tile::new(2, 2));
        let far = grid.centre(Tile::new(2, 6));
        for (from, step, stop) in [(start, 4, 200 - 35), (far, -4, 250 + 35)] {
            let mut at = from;
            for _ in 0..200 {
                at = slide(&grid, 35, at, [Fx::ZERO, Fx::from_int(step)]);
            }
            assert_eq!(at.y, Fx::from_int(stop));
        }
    }

    #[test]
    fn a_step_longer_than_the_wall_is_thick_still_stops_at_it() {
        let grid = pillar(50);
        let start = grid.centre(Tile::new(2, 2));
        let far = grid.centre(Tile::new(2, 6));
        for (from, step, stop) in [(start, 180, 200 - 10), (far, -180, 250 + 10)] {
            let at = slide(&grid, 10, from, [Fx::ZERO, Fx::from_int(step)]);
            assert_eq!(at.y, Fx::from_int(stop));
        }
        let above = grid.centre(Tile::new(1, 2));
        let at = slide(&grid, 10, above, [Fx::ZERO, Fx::from_int(180)]);
        assert_eq!(at.y, above.y + Fx::from_int(180));
    }

    #[test]
    fn a_stick_walks_at_any_speed_and_never_faster_than_the_keys() {
        let speed = |mover: Mover| {
            let [x, y] = mover.velocity(&TUNING).map(Fx::to_f64);
            x.hypot(y)
        };
        let leaned = |lean| {
            speed(Mover {
                lean,
                yaw: 3_000,
                ..Mover::default()
            })
        };
        let keys = speed(Mover {
            forward: 1,
            ..Mover::default()
        });
        assert!((leaned([100, 0]) - keys).abs() < 0.001);
        assert!((leaned([0, -100]) - keys).abs() < 0.001);
        assert!((leaned([100, 100]) - keys).abs() < 0.001);
        assert!((leaned([25, 0]) - keys / 4.0).abs() < 0.001);
        assert!((leaned([30, 40]) - keys / 2.0).abs() < 0.001);
    }

    #[test]
    fn a_mover_that_never_met_a_stick_hashes_as_before() {
        let hash = |mover: &Mover| {
            let mut hasher = StateHasher::new();
            mover.hash_into(&mut hasher);
            hasher.finish()
        };
        let mover = Mover::default();
        let mut old = StateHasher::new();
        (0..4).for_each(|_| old.write_i32(0));
        old.write_bool(false);
        mover.stride.hash_into(&mut old);
        assert_eq!(hash(&mover), old.finish());
        let leaning = Mover {
            lean: [1, 0],
            ..mover
        };
        assert_ne!(hash(&leaning), hash(&mover));
    }

    #[test]
    fn strides_count_ground_covered_and_walking_slantwise_is_no_faster() {
        let grid = room();
        let mut mover = Mover {
            forward: 1,
            ..Mover::default()
        };
        let mut at = Location::new(Fx::from_int(125), Fx::from_int(200), Fx::ZERO);
        let falls: Vec<bool> = (0..20)
            .map(|_| {
                let stride = mover.step(&TUNING, &grid, at);
                at = stride.to;
                stride.footfall
            })
            .collect();
        assert_eq!(falls.iter().filter(|fell| **fell).count(), 2);
        assert!(falls[9] && falls[19]);
        mover.right = 1;
        let [x, y] = mover.velocity(&TUNING);
        let slant = distance(Location::default(), Location::new(x, y, Fx::ZERO));
        assert!((slant - Fx::from_int(6)).abs() < Fx::from_ratio(1, 1_000));
    }

    #[test]
    fn turning_wraps_the_yaw_and_holds_the_pitch() {
        let mut mover = Mover::default();
        mover.turn(&TUNING, -9_000, 9_000);
        assert_eq!((mover.yaw, mover.pitch), (27_000, 4_500));
        mover.turn(&TUNING, 18_000, -36_000);
        assert_eq!((mover.yaw, mover.pitch), (9_000, -4_500));
    }

    #[test]
    fn a_body_beside_a_tile_that_closes_is_moved_out_the_short_way() {
        let grid = room();
        let tile = Tile::new(1, 1);
        let centre = grid.centre(tile);
        let half = grid.tile_cm() / 2;
        let at = |x: i32, y: i32| {
            let mut at = centre;
            at.x += Fx::from_int(x);
            at.y += Fx::from_int(y);
            at
        };
        assert_eq!(
            clear_of(&grid, 10, at(half + 10, 0), tile),
            at(half + 10, 0)
        );
        assert_eq!(clear_of(&grid, 10, at(half + 4, 3), tile), at(half + 10, 3));
        assert_eq!(
            clear_of(&grid, 10, at(2, -half - 1), tile),
            at(2, -half - 10)
        );
    }
}
