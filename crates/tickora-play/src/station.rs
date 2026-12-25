use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;

use crate::grid::Grid;
use crate::mover::{FULL_TURN, approach, distance, slide};

const EASE: i32 = 6;
const LEAST_CM_PER_TICK: Fx = Fx::from_raw(1 << 31);
const LEAST_TURN_PER_TICK: i32 = 20;
const BLOCKED_CM: Fx = Fx::from_raw(1 << 28);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StationTuning {
    pub half_width_cm: i32,
    pub cm_per_tick: Fx,
    pub turn_per_tick: i32,
    pub gather_ticks: u32,
    pub grasp_ticks: u32,
    pub grasp_from_cm: i32,
    pub glance: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stance {
    pub at: Location,
    pub yaw: i32,
    pub pitch: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Brace {
    pub ticks: u32,
    pub settled: bool,
    pub grasp: u32,
}

impl Brace {
    pub fn is_engaged(&self) -> bool {
        self.ticks > 0
    }

    pub fn is_coming(&self) -> bool {
        self.is_engaged() && !self.settled
    }

    pub fn has_hold(&self, tuning: &StationTuning) -> bool {
        self.settled && self.grasp >= tuning.grasp_ticks
    }

    pub fn let_go(&mut self) {
        self.ticks = 0;
        self.settled = false;
        self.grasp = self.grasp.saturating_sub(1);
    }

    pub fn take_up(
        &mut self,
        tuning: &StationTuning,
        grid: &Grid,
        from: Stance,
        wanted: Stance,
        station: Stance,
    ) -> Stance {
        self.ticks = self.ticks.saturating_add(1);
        if self.settled {
            self.grasp = (self.grasp + 1).min(tuning.grasp_ticks);
            return Stance {
                at: from.at,
                ..station.glanced_from(wanted, tuning.glance)
            };
        }
        let gathered = self.ticks.min(tuning.gather_ticks);
        let next = from.eased_to(tuning, grid, station, gathered);
        let left = distance(next.at, station.at);
        let blocked = distance(from.at, next.at) <= BLOCKED_CM;
        self.settled = (blocked || left == Fx::ZERO) && next.faces_like(station);
        if self.settled || left <= Fx::from_int(tuning.grasp_from_cm) {
            self.grasp = (self.grasp + 1).min(tuning.grasp_ticks);
        }
        next
    }
}

impl Stance {
    fn eased_to(
        self,
        tuning: &StationTuning,
        grid: &Grid,
        station: Stance,
        gathered: u32,
    ) -> Stance {
        let share = Fx::from_ratio(i64::from(gathered), i64::from(tuning.gather_ticks.max(1)));
        let left = distance(self.at, station.at);
        let speed = (left / Fx::from_int(EASE))
            .min(tuning.cm_per_tick * share)
            .max(LEAST_CM_PER_TICK);
        let to = approach(self.at, station.at, speed);
        let velocity = [to.x - self.at.x, to.y - self.at.y];
        let turn = (i64::from(tuning.turn_per_tick) * i64::from(gathered)
            / i64::from(tuning.gather_ticks.max(1))) as i32;
        let turned = |off: i32| {
            let most = (off.abs() / EASE).min(turn).max(LEAST_TURN_PER_TICK);
            off.clamp(-most, most)
        };
        Stance {
            at: slide(grid, tuning.half_width_cm, self.at, velocity),
            yaw: (self.yaw + turned(shortest_turn(self.yaw, station.yaw))).rem_euclid(FULL_TURN),
            pitch: self.pitch + turned(station.pitch - self.pitch),
        }
    }

    fn faces_like(self, station: Stance) -> bool {
        shortest_turn(self.yaw, station.yaw) == 0 && self.pitch == station.pitch
    }

    fn glanced_from(self, wanted: Stance, glance: i32) -> Stance {
        let aside = shortest_turn(self.yaw, wanted.yaw).clamp(-glance, glance);
        Stance {
            at: self.at,
            yaw: (self.yaw + aside).rem_euclid(FULL_TURN),
            pitch: wanted.pitch.clamp(self.pitch - glance, self.pitch + glance),
        }
    }
}

pub fn shortest_turn(from: i32, to: i32) -> i32 {
    (to - from + FULL_TURN / 2).rem_euclid(FULL_TURN) - FULL_TURN / 2
}

impl Component for Brace {
    const NAME: &'static str = "brace";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.ticks);
        hasher.write_bool(self.settled);
        hasher.write_u32(self.grasp);
    }

    fn fields(&self) -> Fields {
        vec![
            ("ticks", FieldValue::Int(i64::from(self.ticks))),
            ("settled", FieldValue::Bool(self.settled)),
            ("grasp", FieldValue::Int(i64::from(self.grasp))),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{Cell, Legend, Tile};
    use crate::mover::is_free;

    const TUNING: StationTuning = StationTuning {
        half_width_cm: 25,
        cm_per_tick: Fx::from_int(4),
        turn_per_tick: 450,
        gather_ticks: 8,
        grasp_ticks: 10,
        grasp_from_cm: 20,
        glance: 3_000,
    };

    fn grid() -> Grid {
        let legend = Legend::new(&[Cell::open(b' '), Cell::wall(b'H')], b'H', 100).unwrap();
        Grid::parse(legend, "HHHHHH\nH    H\nH HH H\nH    H\nHHHHHH").unwrap()
    }

    fn stance(at: Location, yaw: i32, pitch: i32) -> Stance {
        Stance { at, yaw, pitch }
    }

    fn taken_up(from: Stance, station: Stance) -> (Brace, Stance, u32) {
        let grid = grid();
        let mut brace = Brace::default();
        let mut now = from;
        for tick in 1..=600 {
            let next = brace.take_up(&TUNING, &grid, now, now, station);
            assert!(is_free(&grid, TUNING.half_width_cm, next.at.x, next.at.y));
            assert!(distance(now.at, next.at) <= TUNING.cm_per_tick);
            assert!(shortest_turn(now.yaw, next.yaw).abs() <= TUNING.turn_per_tick);
            now = next;
            if brace.has_hold(&TUNING) {
                return (brace, now, tick);
            }
        }
        panic!("never took hold: {now:?}");
    }

    #[test]
    fn it_brings_the_body_to_the_spot_the_short_way_round_and_then_takes_hold() {
        let grid = grid();
        let station = stance(grid.centre(Tile::new(1, 1)), 35_000, -4_000);
        for (column, yaw, pitch) in [(1, 35_000, -4_000), (3, 1_000, 0), (4, 17_500, 8_000)] {
            let from = stance(grid.centre(Tile::new(1, column)), yaw, pitch);
            let (brace, now, ticks) = taken_up(from, station);
            assert_eq!(now, station);
            assert!(
                brace.settled && (TUNING.grasp_ticks..200).contains(&ticks),
                "{ticks}"
            );
        }
        assert_eq!(shortest_turn(35_000, 1_000), 2_000);
        assert_eq!(shortest_turn(1_000, 35_000), -2_000);
    }

    #[test]
    fn a_body_with_a_wall_in_the_way_stays_out_of_it_and_still_takes_hold() {
        let grid = grid();
        let station = stance(grid.centre(Tile::new(1, 3)), 0, 0);
        let from = stance(grid.centre(Tile::new(3, 2)), 0, 0);
        let (_, now, _) = taken_up(from, station);
        assert_ne!(now.at, station.at);
    }

    #[test]
    fn the_eyes_may_glance_aside_and_the_hands_let_go_at_once() {
        let grid = grid();
        let station = stance(grid.centre(Tile::new(1, 1)), 0, -4_000);
        let (mut brace, now, _) = taken_up(station, station);
        let wanted = stance(now.at, 9_000, 8_000);
        let glanced = brace.take_up(&TUNING, &grid, now, wanted, station);
        assert_eq!((glanced.yaw, glanced.pitch), (3_000, -1_000));
        brace.let_go();
        assert!(!brace.is_engaged() && !brace.has_hold(&TUNING));
        for _ in 0..TUNING.grasp_ticks {
            brace.let_go();
        }
        assert_eq!(brace, Brace::default());
    }
}
