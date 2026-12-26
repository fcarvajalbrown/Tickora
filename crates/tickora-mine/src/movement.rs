use tickora_core::fx::Fx;
use tickora_core::noise::Location;
pub use tickora_play::mover::distance;
use tickora_play::{Mover, MoverTuning, Stance, StationTuning, Stride, mover};

use crate::component::Player;
use crate::grid::Grid;

pub const WALK_CM_PER_TICK: i32 = 4;
pub const RUN_CM_PER_TICK: Fx = Fx::from_raw(15 << 31);
pub const HALF_WIDTH_CM: i32 = 35;
pub const MAX_PITCH: i32 = 8_000;
pub const WALK_STRIDE_CM: i32 = 150;
pub const RUN_STRIDE_CM: i32 = 200;

pub const TUNING: MoverTuning = MoverTuning {
    walk_cm_per_tick: Fx::from_int(WALK_CM_PER_TICK),
    run_cm_per_tick: RUN_CM_PER_TICK,
    half_width_cm: HALF_WIDTH_CM,
    max_pitch: MAX_PITCH,
    walk_stride_cm: WALK_STRIDE_CM,
    run_stride_cm: RUN_STRIDE_CM,
};

pub const STATION_TUNING: StationTuning = StationTuning {
    half_width_cm: HALF_WIDTH_CM,
    cm_per_tick: Fx::from_int(WALK_CM_PER_TICK),
    turn_per_tick: 450,
    gather_ticks: 8,
    grasp_ticks: 14,
    grasp_from_cm: 12,
    glance: 3_500,
};

pub fn stance(player: &Player, at: Location) -> Stance {
    Stance {
        at,
        yaw: player.yaw,
        pitch: player.pitch,
    }
}

pub fn take_stance(player: &mut Player, from: Location, to: Stance) -> Stride {
    player.yaw = to.yaw;
    player.pitch = to.pitch;
    let travelled = distance(from, to.at);
    Stride {
        to: to.at,
        footfall: mover::footfall(&mut player.stride, travelled, WALK_STRIDE_CM),
    }
}

pub fn turn(player: &mut Player, yaw: i32, pitch: i32) {
    let mut mover = mover_of(player);
    mover.turn(&TUNING, yaw, pitch);
    player.yaw = mover.yaw;
    player.pitch = mover.pitch;
}

pub fn walk(player: &mut Player, grid: &Grid, from: Location) -> Stride {
    walk_with(&TUNING, player, grid, from)
}

pub fn walk_with(tuning: &MoverTuning, player: &mut Player, grid: &Grid, from: Location) -> Stride {
    let mut mover = mover_of(player);
    let stride = mover.step(tuning, grid, from);
    player.stride = mover.stride;
    stride
}

pub fn free(grid: &Grid, x: Fx, y: Fx) -> bool {
    mover::is_free(grid, HALF_WIDTH_CM, x, y)
}

fn mover_of(player: &Player) -> Mover {
    Mover {
        yaw: player.yaw,
        pitch: player.pitch,
        forward: player.forward,
        right: player.right,
        running: player.sprinting(),
        stride: player.stride,
        lean: [0, 0],
    }
}
