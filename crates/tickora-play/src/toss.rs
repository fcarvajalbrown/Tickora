use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;

use crate::grid::Grid;
use crate::mover::{heading, is_free};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TossTuning {
    pub speed_cm_per_tick: Fx,
    pub lift_cm_per_tick: Fx,
    pub gravity_cm_per_tick: Fx,
    pub radius_cm: i32,
    pub ceiling_cm: i32,
    pub rebound: Fx,
    pub rest_ticks: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Toss {
    pub velocity: [Fx; 3],
    pub flown: u32,
    pub rested: u32,
    pub landed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TossReport {
    pub to: Location,
    pub struck: bool,
    pub landed: bool,
    pub gone: bool,
}

impl Toss {
    pub fn thrown(tuning: &TossTuning, yaw: i32, pitch: i32) -> Toss {
        let [ahead, across] = heading(yaw);
        let [level, rise] = heading(pitch);
        let speed = tuning.speed_cm_per_tick * level;
        Toss {
            velocity: [
                ahead * speed,
                across * speed,
                tuning.speed_cm_per_tick * rise + tuning.lift_cm_per_tick,
            ],
            flown: 0,
            rested: 0,
            landed: false,
        }
    }

    pub fn step(&mut self, tuning: &TossTuning, grid: &Grid, from: Location) -> TossReport {
        let mut report = TossReport {
            to: from,
            struck: false,
            landed: false,
            gone: false,
        };
        if self.landed {
            self.rested += 1;
            report.gone = self.rested >= tuning.rest_ticks;
            return report;
        }
        self.flown += 1;
        let free = |x: Fx, y: Fx| is_free(grid, tuning.radius_cm, x, y);
        let to = &mut report.to;
        if free(to.x + self.velocity[0], to.y) {
            to.x += self.velocity[0];
        } else {
            self.velocity[0] = -self.velocity[0] * tuning.rebound;
            report.struck = true;
        }
        if free(to.x, to.y + self.velocity[1]) {
            to.y += self.velocity[1];
        } else {
            self.velocity[1] = -self.velocity[1] * tuning.rebound;
            report.struck = true;
        }
        self.velocity[2] -= tuning.gravity_cm_per_tick;
        to.z += self.velocity[2];
        let radius = Fx::from_int(tuning.radius_cm);
        let floor = grid.floor_height(to.x, to.y) + radius;
        let ceiling = floor + Fx::from_int(tuning.ceiling_cm) - radius - radius;
        if to.z > ceiling {
            to.z = ceiling;
            self.velocity[2] = Fx::ZERO;
        }
        if to.z <= floor {
            to.z = floor;
            self.velocity = [Fx::ZERO; 3];
            self.landed = true;
            report.landed = true;
        }
        report
    }
}

impl Component for Toss {
    const NAME: &'static str = "toss";

    fn hash_into(&self, hasher: &mut StateHasher) {
        for speed in self.velocity {
            speed.hash_into(hasher);
        }
        hasher.write_u32(self.flown);
        hasher.write_u32(self.rested);
        hasher.write_bool(self.landed);
    }

    fn fields(&self) -> Fields {
        vec![
            ("flown", FieldValue::Int(i64::from(self.flown))),
            ("rested", FieldValue::Int(i64::from(self.rested))),
            ("landed", FieldValue::Bool(self.landed)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{Cell, Legend, Tile};

    const TUNING: TossTuning = TossTuning {
        speed_cm_per_tick: Fx::from_int(20),
        lift_cm_per_tick: Fx::from_int(3),
        gravity_cm_per_tick: Fx::from_raw(1 << 30),
        radius_cm: 5,
        ceiling_cm: 250,
        rebound: Fx::from_raw(1 << 30),
        rest_ticks: 10,
    };

    fn hall(row: &str) -> Grid {
        let cells = [Cell::open(b'_'), Cell::wall(b'#')];
        Grid::parse(Legend::new(&cells, b'#', 300).unwrap(), row).unwrap()
    }

    fn thrown(grid: &Grid, pitch: i32) -> (Location, bool, u32) {
        let mut at = grid.centre(Tile::new(0, 0));
        at.z += Fx::from_int(140);
        let mut toss = Toss::thrown(&TUNING, 9_000, pitch);
        let mut struck = false;
        for tick in 1..600 {
            let report = toss.step(&TUNING, grid, at);
            at = report.to;
            struck |= report.struck;
            assert!(at.z <= Fx::from_int(245));
            assert!(!grid.blocks_walking(grid.tile_at(at.x, at.y)));
            if report.landed {
                return (at, struck, tick);
            }
        }
        panic!("it never lands");
    }

    #[test]
    fn a_throw_flies_ahead_and_lands_on_the_floor() {
        let grid = hall("________");
        let (level, struck, _) = thrown(&grid, 0);
        let (steep, _, _) = thrown(&grid, 1_500);
        assert!(!struck);
        assert_eq!(level.z, Fx::from_int(5));
        let tiles = |at: Location| grid.tile_at(at.x, at.y).column;
        assert!(tiles(level) >= 2, "{}", tiles(level));
        assert!(steep.y > level.y);
    }

    #[test]
    fn a_wall_throws_it_back_and_it_rests_then_goes() {
        let grid = hall("__##____");
        let (at, struck, _) = thrown(&grid, 0);
        assert!(struck);
        assert_eq!(grid.tile_at(at.x, at.y), Tile::new(0, 1));
        let mut toss = Toss::thrown(&TUNING, 0, 0);
        toss.landed = true;
        let gone = (0..TUNING.rest_ticks).map(|_| toss.step(&TUNING, &grid, at).gone);
        let gone: Vec<bool> = gone.collect();
        assert_eq!(gone.iter().filter(|gone| **gone).count(), 1);
        assert_eq!(gone.last(), Some(&true));
    }
}
