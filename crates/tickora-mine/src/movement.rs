use tickora_audio::math::{TABLE_ONE, cosine, sine};
use tickora_audio::mixer::yaw_phase;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::component::Player;
use crate::grid::{Grid, TILE_CM};

pub const WALK_CM_PER_TICK: i32 = 4;
pub const RUN_CM_PER_TICK: Fx = Fx::from_raw(15 << 31);
pub const HALF_WIDTH_CM: i32 = 35;
pub const MAX_PITCH: i32 = 8_000;
pub const FULL_TURN: i32 = 36_000;
const HALF_SQRT_2: Fx = Fx::from_raw(3_037_000_500);

pub fn turn(player: &mut Player, yaw: i32, pitch: i32) {
    player.yaw = (player.yaw + yaw).rem_euclid(FULL_TURN);
    player.pitch = (player.pitch + pitch).clamp(-MAX_PITCH, MAX_PITCH);
}

pub fn heading(yaw: i32) -> [Fx; 2] {
    let phase = yaw_phase(Fx::from_ratio(i64::from(yaw), 100));
    let unit = |value: i32| Fx::from_ratio(i64::from(value), i64::from(TABLE_ONE));
    [unit(cosine(phase)), unit(sine(phase))]
}

pub fn velocity(player: &Player) -> [Fx; 2] {
    let speed = if player.run {
        RUN_CM_PER_TICK
    } else {
        Fx::from_int(WALK_CM_PER_TICK)
    };
    let (forward, right) = (i32::from(player.forward), i32::from(player.right));
    let speed = if forward != 0 && right != 0 {
        speed * HALF_SQRT_2
    } else {
        speed
    };
    let [ahead_x, ahead_y] = heading(player.yaw);
    let (forward, right) = (Fx::from_int(forward), Fx::from_int(right));
    [
        (ahead_x * forward - ahead_y * right) * speed,
        (ahead_y * forward + ahead_x * right) * speed,
    ]
}

pub fn slide(grid: &Grid, from: Location, velocity: [Fx; 2]) -> Location {
    let mut at = from;
    at.x = stop_at_rock(at.x, velocity[0], |x| free(grid, x, at.y));
    at.y = stop_at_rock(at.y, velocity[1], |y| free(grid, at.x, y));
    at
}

pub fn free(grid: &Grid, x: Fx, y: Fx) -> bool {
    let half = Fx::from_int(HALF_WIDTH_CM);
    let high = half - Fx::EPSILON;
    [(x - half), (x + high)].into_iter().all(|x| {
        [(y - half), (y + high)]
            .into_iter()
            .all(|y| !grid.blocks_walking(grid.tile_at(x, y)))
    })
}

fn stop_at_rock(from: Fx, step: Fx, is_free: impl Fn(Fx) -> bool) -> Fx {
    let to = from + step;
    if step == Fx::ZERO || is_free(to) {
        return to;
    }
    let half = Fx::from_int(HALF_WIDTH_CM);
    let tile = i64::from(TILE_CM);
    let edge = if step > Fx::ZERO {
        let index = (to + half).floor_to_int().div_euclid(tile);
        Fx::from_int((index * tile) as i32) - half
    } else {
        let index = (to - half).floor_to_int().div_euclid(tile) + 1;
        Fx::from_int((index * tile) as i32) + half
    };
    if is_free(edge) { edge } else { from }
}
