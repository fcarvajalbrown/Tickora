use core::f64::consts::TAU;

use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::component::Listener;
use crate::format::MAX_SAMPLE;
use crate::math::{TABLE_ONE, cosine, mul_fx, sine};
use crate::mixer::{UNITY, yaw_phase};

const FITTED_AT: f64 = 48_000.0;
const INSIDE_THE_HEAD_CM: f64 = 20.0;
const HEAD_SAMPLES: f64 = 12.245;
const HEAD_CORNER_HZ: f64 = 1_248.0;
const LOUDNESS: f64 = 0.887;
const NEAR_EAR_BRIGHTNESS: [f64; 3] = [0.900, 0.931, 0.091];

const REFLECTIONS: [Reflection; 3] = [
    Reflection {
        strength: -0.647,
        lag: 5.572,
        ahead: -0.285,
        up: -3.058,
    },
    Reflection {
        strength: -0.121,
        lag: 8.288,
        ahead: -2.414,
        up: 2.238,
    },
    Reflection {
        strength: 0.404,
        lag: 5.587,
        ahead: -1.589,
        up: -3.525,
    },
];

const VEILS: [Veil; 2] = [
    Veil {
        corner_hz: 1_861.0,
        always: 0.524,
        ahead: -0.008,
        up: -0.053,
        ahead_squared: 0.069,
        up_squared: 0.073,
    },
    Veil {
        corner_hz: 12_995.0,
        always: -0.648,
        ahead: -0.756,
        up: -0.188,
        ahead_squared: -0.064,
        up_squared: -0.405,
    },
];

const RING: usize = 128;
const LONGEST_LAG: f64 = (RING - 2) as f64;
const EXTRA_BITS: u32 = 8;
const LOUDEST: i64 = 1 << 27;
const LOUD: usize = 0;
const REFLECTION_LAGS: usize = 1;
const VEIL_SHARES: usize = 4;
const EAR_LAGS: usize = 6;
const EAR_BRIGHTNESS: usize = 8;
const DIALS: usize = 10;

const MOST: i64 = MAX_SAMPLE as i64;
const ROUNDED_FROM: i64 = MOST / 8 * 7;

struct Reflection {
    strength: f64,
    lag: f64,
    ahead: f64,
    up: f64,
}

struct Veil {
    corner_hz: f64,
    always: f64,
    ahead: f64,
    up: f64,
    ahead_squared: f64,
    up_squared: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Direction {
    pub ahead: f64,
    pub right: f64,
    pub up: f64,
}

impl Direction {
    pub fn of(listener: &Listener, head_pitch: Fx, source: Location) -> Direction {
        let at = listener.location;
        let [x, y, z] = [(source.x, at.x), (source.y, at.y), (source.z, at.z)]
            .map(|(to, from)| to.to_f64() - from.to_f64());
        let distance = libm::sqrt(x * x + y * y + z * z);
        let reach = distance.max(INSIDE_THE_HEAD_CM);
        let (yaw_sine, yaw_cosine) = turned_by(listener.yaw);
        let (pitch_sine, pitch_cosine) = turned_by(head_pitch);
        let level = x * yaw_cosine + y * yaw_sine;
        Direction {
            ahead: (level * pitch_cosine + z * pitch_sine) / reach,
            right: (y * yaw_cosine - x * yaw_sine) / reach,
            up: (z * pitch_cosine - level * pitch_sine) / reach,
        }
    }
}

fn turned_by(degrees: Fx) -> (f64, f64) {
    let phase = yaw_phase(degrees);
    let one = f64::from(TABLE_ONE);
    (f64::from(sine(phase)) / one, f64::from(cosine(phase)) / one)
}

fn raised(value: f64, bits: u32) -> i64 {
    (value * (1i64 << bits) as f64).round() as i64
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Aim([i64; DIALS]);

impl Aim {
    pub(crate) fn is_silent(&self) -> bool {
        self.0[LOUD] == 0
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Ears {
    scale: f64,
    strengths: [i64; 3],
    veil_speeds: [i64; 2],
    head_speed: i64,
}

impl Ears {
    pub(crate) fn new(sample_rate: u32) -> Ears {
        let rate = f64::from(sample_rate);
        let speed = |corner_hz: f64| raised(1.0 - libm::exp(-TAU * corner_hz / rate), 16);
        Ears {
            scale: rate / FITTED_AT,
            strengths: REFLECTIONS.map(|reflection| raised(reflection.strength, 16)),
            veil_speeds: VEILS.map(|veil| speed(veil.corner_hz)),
            head_speed: speed(HEAD_CORNER_HZ),
        }
    }

    pub(crate) fn ringing_samples(&self) -> usize {
        (160.0 * self.scale) as usize
    }

    pub(crate) fn aim(&self, direction: Direction, loudness: i64) -> Aim {
        let Direction { ahead, right, up } = direction;
        let lag = |samples: f64| raised((samples * self.scale).clamp(0.0, LONGEST_LAG), 32);
        let mut dials = [0; DIALS];
        dials[LOUD] = mul_fx(loudness, raised(LOUDNESS, 32));
        for (dial, reflection) in dials[REFLECTION_LAGS..].iter_mut().zip(&REFLECTIONS) {
            *dial = lag(reflection.lag + reflection.ahead * ahead + reflection.up * up);
        }
        for (dial, veil) in dials[VEIL_SHARES..].iter_mut().zip(&VEILS) {
            let share = veil.always
                + veil.ahead * ahead
                + veil.up * up
                + veil.ahead_squared * ahead * ahead
                + veil.up_squared * up * up;
            *dial = raised(share, 32);
        }
        for (ear, towards) in [-right, right].into_iter().enumerate() {
            let around = if towards >= 0.0 {
                1.0 - towards
            } else {
                1.0 + libm::asin((-towards).min(1.0))
            };
            let [front, side, both] = NEAR_EAR_BRIGHTNESS;
            let brightness = front + side * towards + both * towards * towards;
            dials[EAR_LAGS + ear] = lag(HEAD_SAMPLES * around);
            dials[EAR_BRIGHTNESS + ear] = raised(brightness, 32);
        }
        Aim(dials)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Turning([i64; DIALS]);

impl Turning {
    pub(crate) const DONE: Turning = Turning([0; DIALS]);
}

#[derive(Clone, Debug)]
pub(crate) struct Head {
    dials: [i64; DIALS],
    heard: [i64; RING],
    shaped: [i64; RING],
    at: usize,
    veils: [i64; 2],
    shadows: [i64; 2],
}

fn read(ring: &[i64; RING], at: usize, lag: i64) -> i64 {
    let whole = (lag >> 32) as usize;
    let part = (lag >> 16) & 0xFFFF;
    let near = ring[at.wrapping_sub(whole) % RING];
    let far = ring[at.wrapping_sub(whole + 1) % RING];
    near + (((far - near) * part) >> 16)
}

impl Head {
    pub(crate) fn facing(aim: &Aim) -> Head {
        Head {
            dials: aim.0,
            heard: [0; RING],
            shaped: [0; RING],
            at: 0,
            veils: [0; 2],
            shadows: [0; 2],
        }
    }

    pub(crate) fn fading_out(&self) -> Aim {
        let mut dials = self.dials;
        dials[LOUD] = 0;
        Aim(dials)
    }

    pub(crate) fn is_silent(&self) -> bool {
        self.dials[LOUD] == 0
    }

    pub(crate) fn turning_to(&self, aim: &Aim, samples: usize) -> Turning {
        let mut steps = aim.0;
        for (step, now) in steps.iter_mut().zip(self.dials) {
            *step = (*step - now) / samples as i64;
        }
        Turning(steps)
    }

    pub(crate) fn settle(&mut self, aim: &Aim) {
        self.dials = aim.0;
    }

    pub(crate) fn next(&mut self, ears: &Ears, turning: &Turning, value: i64) -> [i64; 2] {
        for (dial, step) in self.dials.iter_mut().zip(turning.0) {
            *dial += step;
        }
        self.at = (self.at + 1) % RING;
        let at = self.at;
        let input = mul_fx(value, self.dials[LOUD]).clamp(-LOUDEST, LOUDEST) << EXTRA_BITS;
        self.heard[at] = input;
        let mut sum = input;
        for (index, strength) in ears.strengths.iter().enumerate() {
            sum += (read(&self.heard, at, self.dials[REFLECTION_LAGS + index]) * strength) >> 16;
        }
        let mut shaped = sum;
        for (index, veil) in self.veils.iter_mut().enumerate() {
            *veil += ((sum - *veil) * ears.veil_speeds[index]) >> 16;
            shaped += ((*veil - sum) * (self.dials[VEIL_SHARES + index] >> 16)) >> 16;
        }
        self.shaped[at] = shaped;
        let mut out = [0; 2];
        for (ear, shadow) in self.shadows.iter_mut().enumerate() {
            let arrived = read(&self.shaped, at, self.dials[EAR_LAGS + ear]);
            *shadow += ((arrived - *shadow) * ears.head_speed) >> 16;
            let brightness = self.dials[EAR_BRIGHTNESS + ear] >> 16;
            let value = *shadow + (((arrived - *shadow) * brightness) >> 16);
            out[ear] = value / (1 << EXTRA_BITS);
        }
        out
    }
}

pub(crate) fn rounded(value: i64) -> i64 {
    let over = value.abs() - ROUNDED_FROM;
    if over <= 0 {
        return value;
    }
    let room = MOST - ROUNDED_FROM;
    let over = over.min(UNITY);
    (ROUNDED_FROM + room * over / (room + over)) * value.signum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cm(x: i32, y: i32, z: i32) -> Location {
        let [x, y, z] = [x, y, z].map(Fx::from_int);
        Location::new(x, y, z)
    }

    fn seen(yaw: i32, pitch: i32, source: Location) -> [f64; 3] {
        let listener = Listener {
            location: cm(0, 0, 0),
            yaw: Fx::from_int(yaw),
        };
        let Direction { ahead, right, up } = Direction::of(&listener, Fx::from_int(pitch), source);
        [ahead, right, up].map(|part| (part * 1_000.0).round() / 1_000.0)
    }

    #[test]
    fn a_place_is_ahead_right_or_above_by_how_the_head_is_turned() {
        assert_eq!(seen(0, 0, cm(500, 0, 0)), [1.0, 0.0, 0.0]);
        assert_eq!(seen(0, 0, cm(0, 500, 0)), [0.0, 1.0, 0.0]);
        assert_eq!(seen(90, 0, cm(0, 500, 0)), [1.0, 0.0, 0.0]);
        assert_eq!(seen(90, 0, cm(500, 0, 0)), [0.0, -1.0, 0.0]);
        assert_eq!(seen(180, 0, cm(500, 0, 0)), [-1.0, 0.0, 0.0]);
        assert_eq!(seen(0, 0, cm(0, 0, -500)), [0.0, 0.0, -1.0]);
        assert_eq!(seen(0, 90, cm(0, 0, 500)), [1.0, 0.0, 0.0]);
        assert_eq!(seen(0, -90, cm(500, 0, 0)), [0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_place_inside_the_head_comes_from_nowhere() {
        assert_eq!(seen(30, 10, cm(0, 0, 0)), [0.0; 3]);
        assert_eq!(seen(0, 0, cm(5, 0, 0)), [0.25, 0.0, 0.0]);
    }

    #[test]
    fn no_lag_and_no_share_leaves_its_room_in_any_direction() {
        for rate in [44_100, 48_000, 192_000] {
            let ears = Ears::new(rate);
            for x in -4..=4 {
                for y in -4..=4 {
                    for z in -4..=4 {
                        let [ahead, right, up] = seen(0, 0, cm(x * 100, y * 100, z * 100));
                        let Aim(dials) = ears.aim(Direction { ahead, right, up }, UNITY);
                        let lags = [1, 2, 3, EAR_LAGS, EAR_LAGS + 1];
                        assert!(lags.iter().all(|it| dials[*it] >= 0));
                        assert!(lags.iter().all(|it| dials[*it] >> 32 < RING as i64 - 1));
                        let brightness = &dials[EAR_BRIGHTNESS..];
                        assert!(brightness.iter().all(|it| *it > 0 && *it < 2 * UNITY));
                    }
                }
            }
        }
    }

    #[test]
    fn a_loud_sample_is_rounded_and_a_quiet_one_is_left_alone() {
        for value in [0, 1, -1, ROUNDED_FROM, -ROUNDED_FROM] {
            assert_eq!(rounded(value), value);
        }
        let mut before = ROUNDED_FROM;
        for value in (ROUNDED_FROM..MOST * 64).step_by(99_991) {
            let now = rounded(value);
            assert!(now >= before && now <= MOST, "{value} {now}");
            assert_eq!(rounded(-value), -now);
            before = now;
        }
        assert!(rounded(i64::MAX / 2) <= MOST);
    }
}
