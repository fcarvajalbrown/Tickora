use std::f64::consts::TAU;

use crate::camera::{NEAR_PLANE, PerspectiveCamera, Rotator};
use crate::math::Vec3;

pub const MOST_OF_ONE_EMITTER: u32 = 512;
pub const MOST_IN_A_PICTURE: usize = 4_096;
const GOLDEN: f64 = 0.618_033_988_749_894_9;
const MOST_UNEVEN: f64 = 0.9;
const LEAST_DRAG: f64 = 0.001;
const LEAST_PIXELS: f64 = 1.5;
const CLEAR_OF_THE_EYE_CM: f64 = 10.0;
const FULL_BEFORE_THE_EYE_CM: f64 = 60.0;
const FAR_FADE_SHARE: f64 = 0.2;
const LEAST_OPACITY: f64 = 0.001;
const SLOWEST_SWAY: f64 = 0.05;
const FASTEST_SWAY: f64 = 0.25;
const OF_THE_STREAM: u64 = 1;
const OF_A_BURST: u64 = 2;
const OF_A_LIFE: u64 = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ParticleCount {
    Half,
    #[default]
    All,
}

impl ParticleCount {
    pub const ALL: [ParticleCount; 2] = [ParticleCount::Half, ParticleCount::All];

    pub fn name(self) -> &'static str {
        match self {
            ParticleCount::Half => "half",
            ParticleCount::All => "all",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        ParticleCount::ALL.into_iter().find(|it| it.name() == name)
    }

    fn of(self, count: u32) -> u32 {
        match self {
            ParticleCount::Half => count.div_ceil(2),
            ParticleCount::All => count,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ParticleLook {
    #[default]
    Speck,
    Puff,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Timing {
    pub now: f64,
    pub runs: Vec<[f64; 2]>,
    pub bursts: Vec<f64>,
}

impl Timing {
    pub fn always() -> Timing {
        Timing {
            now: 0.0,
            runs: vec![[f64::NEG_INFINITY, f64::INFINITY]],
            bursts: Vec::new(),
        }
    }

    fn gives_birth_at(&self, moment: f64) -> bool {
        let mut runs = self.runs.iter();
        runs.any(|[from, to]| (*from..*to).contains(&moment))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Emitter {
    pub at: Vec3,
    pub turn: Rotator,
    pub size: Vec3,
    pub amount: u32,
    pub burst: u32,
    pub life: f64,
    pub pause: f64,
    pub speed: f64,
    pub direction: Vec3,
    pub spread: f64,
    pub gravity: f64,
    pub drag: f64,
    pub wind: Vec3,
    pub sway: f64,
    pub spin: f64,
    pub stretch: f64,
    pub width: [f64; 2],
    pub color: [[f32; 3]; 2],
    pub glow: [f32; 2],
    pub opacity: f64,
    pub fades_in: f64,
    pub fades_out: f64,
    pub hides: f64,
    pub soft: f64,
    pub catches_light: bool,
    pub look: ParticleLook,
    pub uneven: f64,
    pub seen_to: f64,
    pub seed: u64,
    pub timing: Timing,
}

impl Default for Emitter {
    fn default() -> Emitter {
        Emitter {
            at: [0.0; 3],
            turn: Rotator::default(),
            size: [100.0; 3],
            amount: 50,
            burst: 0,
            life: 4.0,
            pause: 0.0,
            speed: 0.0,
            direction: [0.0, 0.0, 1.0],
            spread: 0.0,
            gravity: 0.0,
            drag: 0.0,
            wind: [0.0; 3],
            sway: 0.0,
            spin: 0.0,
            stretch: 0.0,
            width: [1.0; 2],
            color: [[1.0; 3]; 2],
            glow: [0.0; 2],
            opacity: 1.0,
            fades_in: 0.0,
            fades_out: 0.0,
            hides: 0.0,
            soft: 0.0,
            catches_light: true,
            look: ParticleLook::Speck,
            uneven: 0.0,
            seen_to: 3_000.0,
            seed: 0,
            timing: Timing::always(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub at: Vec3,
    pub velocity: Vec3,
    pub width: f64,
    pub color: [f32; 3],
    pub glow: f32,
    pub opacity: f64,
    pub turned: f64,
    pub chance: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sprite {
    pub at: Vec3,
    pub width: f64,
    pub streak: Vec3,
    pub turned: f64,
    pub color: [f32; 3],
    pub opacity: f64,
    pub glow: f32,
    pub hides: f64,
    pub soft: f64,
    pub catches_light: bool,
    pub look: ParticleLook,
    pub chance: f64,
    pub away: f64,
}

struct Draws(u64);

fn mixed(value: u64) -> u64 {
    let first = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let second = (first ^ (first >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    second ^ (second >> 31)
}

impl Draws {
    fn of(numbers: [u64; 4]) -> Draws {
        Draws(numbers.into_iter().fold(0, |state, number| {
            mixed(state.wrapping_add(0x9E37_79B9_7F4A_7C15) ^ number)
        }))
    }

    fn share(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        (mixed(self.0) >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn around_zero(&mut self) -> f64 {
        2.0 * self.share() - 1.0
    }
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(v: Vec3) -> Option<Vec3> {
    let long = dot(v, v).sqrt();
    (long > 1e-9).then(|| v.map(|part| part / long))
}

fn sum(parts: &[(Vec3, f64)]) -> Vec3 {
    let along = |axis: usize| parts.iter().map(|(way, far)| way[axis] * far).sum();
    [along(0), along(1), along(2)]
}

fn within([forward, right, up]: [Vec3; 3], [x, y, z]: Vec3) -> Vec3 {
    sum(&[(forward, x), (right, y), (up, z)])
}

fn mix(from: f64, to: f64, part: f64) -> f64 {
    from + (to - from) * part
}

fn mix_small(from: f32, to: f32, part: f64) -> f32 {
    from + (to - from) * part as f32
}

fn risen(part: f64, over: f64) -> f64 {
    if part >= over { 1.0 } else { part / over }
}

impl Emitter {
    pub fn check(&self) -> Result<(), String> {
        for (what, count) in [("amount", self.amount), ("burst", self.burst)] {
            if count > MOST_OF_ONE_EMITTER {
                return Err(format!(
                    "a particle emitter has {what} {count}; at most {MOST_OF_ONE_EMITTER}"
                ));
            }
        }
        if !(self.life.is_finite() && self.life > 0.0) {
            return Err(format!(
                "the life of particles must be finite and above 0, got {}",
                self.life
            ));
        }
        let turn = [self.turn.pitch, self.turn.yaw, self.turn.roll];
        let vectors = [self.at, turn, self.size, self.direction, self.wind];
        let numbers = [
            self.pause,
            self.speed,
            self.spread,
            self.gravity,
            self.drag,
            self.sway,
            self.spin,
            self.stretch,
            self.width[0],
            self.width[1],
            self.opacity,
            self.fades_in,
            self.fades_out,
            self.hides,
            self.soft,
            self.uneven,
            self.seen_to,
            self.timing.now,
        ];
        let mut all = vectors.iter().flatten().chain(&numbers);
        let colors = self.color.iter().flatten().chain(&self.glow);
        if all.any(|number| !number.is_finite()) || colors.copied().any(|it| !it.is_finite()) {
            return Err("the numbers of a particle emitter must be finite".to_string());
        }
        Ok(())
    }

    fn unevenly(&self, draws: &mut Draws) -> f64 {
        1.0 + self.uneven.clamp(0.0, 1.0) * MOST_UNEVEN * draws.around_zero()
    }

    fn away_from(&self, axes: [Vec3; 3], draws: &mut Draws) -> Vec3 {
        let (tilt, around) = (draws.share(), TAU * draws.share());
        let Some(main) = unit(within(axes, self.direction)) else {
            return [0.0; 3];
        };
        let least = self.spread.clamp(0.0, 180.0).to_radians().cos();
        let cosine = 1.0 - tilt * (1.0 - least);
        let sine = (1.0 - cosine * cosine).max(0.0).sqrt();
        let upright = main[2].abs() < 0.9;
        let other = if upright {
            [0.0, 0.0, 1.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let aside = unit(cross(main, other)).unwrap_or([0.0; 3]);
        let above = cross(aside, main);
        sum(&[
            (main, cosine),
            (aside, sine * around.cos()),
            (above, sine * around.sin()),
        ])
    }

    fn particle(
        &self,
        axes: [Vec3; 3],
        age: f64,
        life: f64,
        draws: &mut Draws,
    ) -> Option<Particle> {
        if !(0.0..life).contains(&age) {
            return None;
        }
        let part = age / life;
        let home = self.size.map(|side| side * (draws.share() - 0.5));
        let start = sum(&[(self.at, 1.0), (within(axes, home), 1.0)]);
        let way = self.away_from(axes, draws);
        let speed = self.speed * self.unevenly(draws);
        let broad = self.unevenly(draws);
        let falls = [0.0, 0.0, -self.gravity];
        let (slowed, travelled, fallen) = if self.drag > LEAST_DRAG {
            let slowed = (-self.drag * age).exp();
            let travelled = (1.0 - slowed) / self.drag;
            (slowed, travelled, (age - travelled) / self.drag)
        } else {
            (1.0, age, age * age / 2.0)
        };
        let sways: Vec3 = [(); 3].map(|()| {
            let rounds = mix(SLOWEST_SWAY, FASTEST_SWAY, draws.share());
            (TAU * (rounds * age + draws.share())).sin()
        });
        let at = sum(&[
            (start, 1.0),
            (way, speed * travelled),
            (falls, fallen),
            (self.wind, age),
            (sways, self.sway),
        ]);
        let velocity = sum(&[(way, speed * slowed), (falls, travelled), (self.wind, 1.0)]);
        let turned = TAU * draws.share() + self.spin.to_radians() * age * draws.around_zero();
        let [from, to] = self.color;
        let shown = risen(part, self.fades_in) * risen(1.0 - part, self.fades_out);
        Some(Particle {
            at,
            velocity,
            width: mix(self.width[0], self.width[1], part) * broad,
            color: [0, 1, 2].map(|channel| mix_small(from[channel], to[channel], part)),
            glow: mix_small(self.glow[0], self.glow[1], part),
            opacity: self.opacity * shown,
            turned,
            chance: draws.share(),
        })
    }

    pub fn particles(&self, count: ParticleCount) -> Vec<Particle> {
        let axes = self.turn.axes();
        let now = self.timing.now;
        let stream = (0..count.of(self.amount)).filter_map(|slot| {
            let slot = u64::from(slot);
            let mut draws = Draws::of([self.seed, OF_A_LIFE, slot, 0]);
            let life = self.life * self.unevenly(&mut draws);
            let turn = life + self.pause.max(0.0) * self.unevenly(&mut draws);
            let offset = (slot as f64 * GOLDEN + draws.share()).fract() * turn;
            let round = ((now - offset) / turn).floor();
            let born = offset + round * turn;
            if !self.timing.gives_birth_at(born) {
                return None;
            }
            let round = (round as i64).cast_unsigned();
            let mut draws = Draws::of([self.seed, OF_THE_STREAM, slot, round]);
            self.particle(axes, now - born, life, &mut draws)
        });
        let bursts = self.timing.bursts.iter().flat_map(|born| {
            (0..count.of(self.burst)).filter_map(move |number| {
                let mut draws =
                    Draws::of([self.seed, OF_A_BURST, u64::from(number), born.to_bits()]);
                let life = self.life * self.unevenly(&mut draws);
                self.particle(axes, now - born, life, &mut draws)
            })
        });
        stream.chain(bursts).collect()
    }
}

struct Window {
    eye: Vec3,
    axes: [Vec3; 3],
    slopes: [f64; 2],
    pixels: f64,
}

impl Window {
    fn of(camera: &PerspectiveCamera, width: u32, height: u32) -> Window {
        let sideways = (camera.fov.to_radians() / 2.0).tan();
        Window {
            eye: camera.location,
            axes: camera.rotation.axes(),
            slopes: [
                sideways,
                sideways * f64::from(height) / f64::from(width.max(1)),
            ],
            pixels: f64::from(width.max(1)),
        }
    }

    fn sprite(&self, emitter: &Emitter, particle: &Particle) -> Option<Sprite> {
        let from_eye = sum(&[(particle.at, 1.0), (self.eye, -1.0)]);
        let [forward, right, up] = self.axes;
        let depth = dot(from_eye, forward);
        if depth <= NEAR_PLANE {
            return None;
        }
        let streak = particle.velocity.map(|part| part * emitter.stretch);
        let reach = particle.width + dot(streak, streak).sqrt();
        let is_beside = |axis: Vec3, slope: f64| {
            dot(from_eye, axis).abs() > depth * slope + reach * (1.0 + slope)
        };
        if is_beside(right, self.slopes[0]) || is_beside(up, self.slopes[1]) {
            return None;
        }
        let away = dot(from_eye, from_eye).sqrt();
        let full = FULL_BEFORE_THE_EYE_CM.max(particle.width);
        let near = ((away - CLEAR_OF_THE_EYE_CM) / (full - CLEAR_OF_THE_EYE_CM)).min(1.0);
        let fades_over = FAR_FADE_SHARE * emitter.seen_to;
        let far = ((emitter.seen_to - away) / fades_over.max(1.0)).min(1.0);
        let least = LEAST_PIXELS * 2.0 * self.slopes[0] * depth / self.pixels;
        let width = particle.width.max(least);
        let thin = particle.width.max(0.0) / width;
        let thin = if emitter.stretch > 0.0 {
            thin
        } else {
            thin * thin
        };
        let opacity = particle.opacity.min(1.0) * near * far * thin;
        if near <= 0.0 || far <= 0.0 || opacity < LEAST_OPACITY * thin {
            return None;
        }
        Some(Sprite {
            at: particle.at,
            width,
            streak,
            turned: particle.turned,
            color: particle.color,
            opacity,
            glow: particle.glow,
            hides: emitter.hides.clamp(0.0, 1.0),
            soft: emitter.soft,
            catches_light: emitter.catches_light,
            look: emitter.look,
            chance: particle.chance,
            away,
        })
    }
}

pub(crate) fn sprites(
    emitters: &[Emitter],
    camera: &PerspectiveCamera,
    (width, height): (u32, u32),
    count: ParticleCount,
) -> Vec<Sprite> {
    let window = &Window::of(camera, width, height);
    let mut seen: Vec<Sprite> = emitters
        .iter()
        .flat_map(|emitter| {
            let particles = emitter.particles(count).into_iter();
            particles.filter_map(move |particle| window.sprite(emitter, &particle))
        })
        .collect();
    seen.sort_by(|one, other| one.away.total_cmp(&other.away));
    seen.truncate(MOST_IN_A_PICTURE);
    seen.reverse();
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn smoke() -> Emitter {
        Emitter {
            amount: 40,
            burst: 30,
            speed: 50.0,
            spread: 25.0,
            drag: 0.8,
            gravity: -20.0,
            sway: 6.0,
            uneven: 0.4,
            fades_in: 0.2,
            fades_out: 0.5,
            ..Emitter::default()
        }
    }

    fn at(emitter: &Emitter, now: f64) -> Emitter {
        let mut moved = emitter.clone();
        moved.timing.now = now;
        moved
    }

    fn all(emitter: &Emitter) -> Vec<Particle> {
        emitter.particles(ParticleCount::All)
    }

    #[test]
    fn a_moment_drawn_alone_is_the_moment_drawn_after_all_before_it() {
        let alone = all(&at(&smoke(), 10.0));
        for tick in 0..600 {
            all(&at(&smoke(), f64::from(tick) / 60.0));
        }
        assert_eq!(all(&at(&smoke(), 10.0)), alone);
        let other = Emitter { seed: 1, ..smoke() };
        assert_ne!(all(&at(&other, 10.0)), alone);
    }

    #[test]
    fn there_are_always_as_many_as_the_amount_says() {
        for tick in 0..500 {
            let now = f64::from(tick) * 0.37;
            assert_eq!(all(&at(&smoke(), now)).len(), 40, "{now}");
            let half = at(&smoke(), now).particles(ParticleCount::Half);
            assert_eq!(half.len(), 20, "{now}");
        }
    }

    #[test]
    fn a_pause_leaves_the_air_empty_between_two_lives() {
        let drip = Emitter {
            amount: 1,
            life: 1.0,
            pause: 3.0,
            ..Emitter::default()
        };
        let there = (0..400).filter(|tick| !all(&at(&drip, f64::from(*tick) * 0.1)).is_empty());
        assert_eq!(there.count(), 100);
    }

    #[test]
    fn one_switched_on_fills_up_and_one_switched_off_lets_the_last_ones_live() {
        let mut emitter = smoke();
        emitter.timing.runs = vec![[100.0, 200.0]];
        let count = |now: f64| all(&at(&emitter, now)).len();
        assert_eq!(count(99.0), 0);
        let filling = count(101.0);
        assert!((1..40).contains(&filling), "{filling}");
        assert_eq!(count(110.0), 40);
        let leaving = count(201.0);
        assert!((1..40).contains(&leaving), "{leaving}");
        assert_eq!(count(210.0), 0);
    }

    #[test]
    fn a_burst_comes_at_once_and_is_gone_after_its_life() {
        let mut emitter = Emitter {
            amount: 0,
            ..smoke()
        };
        emitter.timing.bursts = vec![5.0];
        let count = |now: f64| all(&at(&emitter, now)).len();
        assert_eq!([count(4.9), count(5.0), count(20.0)], [0, 30, 0]);
        let first = all(&at(&emitter, 5.5));
        emitter.timing.bursts = vec![6.0];
        assert_ne!(all(&at(&emitter, 6.5)), first);
    }

    #[test]
    fn they_are_born_inside_the_box_and_fly_where_they_are_sent() {
        let emitter = Emitter {
            at: [500.0, 0.0, 100.0],
            size: [40.0, 80.0, 20.0],
            turn: Rotator::new(0.0, 90.0, 0.0),
            direction: [1.0, 0.0, 0.0],
            speed: 100.0,
            ..Emitter::default()
        };
        for particle in all(&emitter) {
            let [x, y, z] = particle.at;
            assert!((x - 500.0).abs() <= 40.001, "{x}");
            assert!((-20.001..=420.001).contains(&y), "{y}");
            assert!((z - 100.0).abs() <= 10.001, "{z}");
            assert!((particle.velocity[1] - 100.0).abs() < 1e-6);
        }
    }

    #[test]
    fn the_spread_is_the_widest_angle_to_the_direction() {
        let emitter = Emitter {
            amount: 500,
            speed: 10.0,
            spread: 30.0,
            ..Emitter::default()
        };
        let slopes = all(&emitter);
        let slopes = slopes.iter().map(|it| it.velocity[2] / 10.0);
        let least = slopes.fold(1.0, f64::min);
        let widest = 30.0_f64.to_radians().cos();
        assert!(least >= widest - 1e-9 && least < widest + 0.02, "{least}");
    }

    #[test]
    fn a_heavy_one_falls_as_a_stone_and_a_slowed_one_stops_falling_faster() {
        let mut emitter = Emitter {
            amount: 0,
            burst: 1,
            size: [0.0; 3],
            gravity: 981.0,
            ..Emitter::default()
        };
        emitter.timing.bursts = vec![0.0];
        let fallen = all(&at(&emitter, 1.0))[0];
        assert!((fallen.at[2] + 490.5).abs() < 1e-9);
        assert!((fallen.velocity[2] + 981.0).abs() < 1e-9);
        emitter.drag = 5.0;
        let slowed = all(&at(&emitter, 3.0))[0];
        assert!((slowed.velocity[2] + 981.0 / 5.0).abs() < 0.1);
    }

    #[test]
    fn a_picture_holds_the_nearest_ones_and_draws_the_farthest_first() {
        let crowd = |x: f64| Emitter {
            at: [x, 0.0, 0.0],
            amount: MOST_OF_ONE_EMITTER,
            size: [10.0; 3],
            ..Emitter::default()
        };
        let far: Vec<Emitter> = (0..9).map(|_| crowd(900.0)).collect();
        let emitters: Vec<Emitter> = std::iter::once(crowd(300.0)).chain(far).collect();
        let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
        let shown = sprites(&emitters, &camera, (640, 360), ParticleCount::All);
        assert_eq!(shown.len(), MOST_IN_A_PICTURE);
        assert!(shown.windows(2).all(|two| two[0].away >= two[1].away));
        let near = shown.iter().filter(|it| it.away < 500.0).count();
        assert_eq!(near, MOST_OF_ONE_EMITTER as usize);
        let behind = PerspectiveCamera::new([0.0; 3], Rotator::new(0.0, 180.0, 0.0), 90.0);
        let behind = sprites(&emitters, &behind.unwrap(), (640, 360), ParticleCount::All);
        assert!(behind.is_empty());
    }

    #[test]
    fn what_cannot_be_drawn_is_refused() {
        let refused = [
            Emitter {
                amount: 513,
                ..Emitter::default()
            },
            Emitter {
                life: 0.0,
                ..Emitter::default()
            },
            Emitter {
                speed: f64::NAN,
                ..Emitter::default()
            },
        ];
        assert!(refused.iter().all(|emitter| emitter.check().is_err()));
        assert!(smoke().check().is_ok());
        for count in ParticleCount::ALL {
            assert_eq!(ParticleCount::parse(count.name()), Some(count));
        }
        assert_eq!(ParticleCount::parse("none"), None);
    }
}
