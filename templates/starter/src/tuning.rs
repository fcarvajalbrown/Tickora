use tickora_audio::mixer::UNITY;
use tickora_core::fx::Fx;
use tickora_objects::way::Person;
use tickora_physics::CharacterTuning;
use tickora_play::MoverTuning;

pub const TICKS_PER_SECOND: u32 = 60;

pub const WALKER: MoverTuning = MoverTuning {
    walk_cm_per_tick: Fx::from_int(4),
    run_cm_per_tick: Fx::from_int(8),
    half_width_cm: 30,
    max_pitch: 8_000,
    walk_stride_cm: 85,
    run_stride_cm: 150,
};

pub const MAY_JUMP: bool = true;
pub const MAY_CROUCH: bool = true;
pub const JUMP_CM_PER_SECOND: i32 = 300;
pub const CROUCHED_CM_PER_TICK: Fx = Fx::from_int(2);
pub const CROUCHED_STRIDE_CM: i32 = 60;
pub const SWUM_STRIDE_CM: i32 = 130;
pub const EYES_SINK_CM_PER_SECOND: i32 = 130;

pub const STANDING_CM: i32 = 190;
pub const CROUCHED_CM: i32 = 120;
pub const EYES_CM: i32 = 165;
pub const CHEST_CM: i32 = 100;

pub fn body() -> CharacterTuning {
    let per_second = |per_tick: Fx| per_tick * Fx::from_int(TICKS_PER_SECOND as i32);
    let run = per_second(WALKER.run_cm_per_tick);
    CharacterTuning {
        radius: Fx::from_int(WALKER.half_width_cm),
        standing_height: Fx::from_int(STANDING_CM),
        crouched_height: Fx::from_int(CROUCHED_CM),
        eye_below_top: Fx::from_int(STANDING_CM - EYES_CM),
        eye_speed: Fx::from_int(EYES_SINK_CM_PER_SECOND),
        walk_speed: per_second(WALKER.walk_cm_per_tick),
        run_speed: run,
        crouched_speed: per_second(CROUCHED_CM_PER_TICK),
        acceleration: per_second(run),
        jump_z_velocity: if MAY_JUMP {
            Fx::from_int(JUMP_CM_PER_SECOND)
        } else {
            Fx::ZERO
        },
        ..CharacterTuning::default()
    }
}

pub fn person() -> Person {
    Person {
        body: body(),
        eyes_cm: EYES_CM,
        chest_cm: CHEST_CM,
        arms_cm: CREATURE_ARMS_CM,
        node_cm: NODE_CM,
        most_nodes: MOST_NODES,
    }
}

pub const OUT_OF_THE_WORLD_CM: i32 = 3_000;
pub const HEARD_LANDING: Fx = Fx::from_int(150);
pub const SOFT_LANDING: Fx = Fx::from_int(300);
pub const HARD_LANDING: Fx = Fx::from_int(770);
pub const NODE_CM: i32 = 40;
pub const MOST_NODES: usize = 60_000;
pub const CREATURE_ARMS_CM: i32 = 150;

pub const LAMP_SECONDS: u32 = 60;
pub const LAMP_STARTS_WITH_SECONDS: u32 = 40;
pub const LAMP_DIMS_BELOW_SECONDS: u32 = 12;

pub const CROUCHED_LOUDNESS: Fx = percent(9);
pub const WALK_LOUDNESS: Fx = percent(14);
pub const RUN_LOUDNESS: Fx = percent(100);
pub const LAMP_LOUDNESS: Fx = percent(10);
pub const SOFT_LANDING_LOUDNESS: Fx = percent(17);
pub const HARD_LANDING_LOUDNESS: Fx = percent(120);
pub const CROUCHED_STEP_VOLUME: Fx = percent(50);
pub const LEAST_LANDING_VOLUME: Fx = percent(50);

pub const WALLS_MUFFLE: i64 = UNITY * 2 / 5;

pub fn landing_loudness(speed: Fx) -> Fx {
    let [soft, hard, speed] = [SOFT_LANDING, HARD_LANDING, speed].map(|it| it * it);
    let share = ((speed - soft) / (hard - soft)).clamp(Fx::ZERO, Fx::ONE);
    SOFT_LANDING_LOUDNESS + (HARD_LANDING_LOUDNESS - SOFT_LANDING_LOUDNESS) * share
}

const fn percent(value: i64) -> Fx {
    Fx::from_raw(Fx::ONE.raw() / 100 * value)
}
