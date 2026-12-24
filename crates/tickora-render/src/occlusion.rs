use crate::camera::PerspectiveCamera;
use crate::light::CM_PER_M;
use crate::math::Vec3;
use crate::portable::sin_cos_degrees;

pub const SAMPLES: usize = 16;
pub const PHASES: usize = 16;
pub const MAX_STRENGTH: f32 = 4.0;
pub const DEFAULT_RADIUS: f64 = 150.0;
pub const MIN_RADIUS: f64 = 1.0;
pub const MAX_RADIUS: f64 = 1000.0;
pub const BLUR_LIMIT_CM: f64 = 2.0;
pub const BLUR_WEIGHTS: [f64; 5] = [1.0, 2.0, 2.0, 2.0, 1.0];
pub const BLUR_ROUNDS: usize = 2;
pub const UPSAMPLE_LIMIT_M: f64 = 0.1;
pub const LEAST_TAP_WEIGHT: f64 = 0.00001;

const GOLDEN_ANGLE: f64 = 137.507_764_050_037_85;
const PHASE_ORDER: [usize; PHASES] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ssao {
    pub strength: f32,
    pub radius: f64,
}

impl Default for Ssao {
    fn default() -> Self {
        Ssao {
            strength: 0.0,
            radius: DEFAULT_RADIUS,
        }
    }
}

impl Ssao {
    pub fn active(&self) -> bool {
        self.strength > 0.0
    }

    pub fn check(&self) -> Result<(), String> {
        if !(0.0..=MAX_STRENGTH).contains(&self.strength) {
            return Err(format!("ssao strength must be from 0 to {MAX_STRENGTH}"));
        }
        if !(MIN_RADIUS..=MAX_RADIUS).contains(&self.radius) {
            return Err(format!(
                "ssao radius must be from {MIN_RADIUS} to {MAX_RADIUS}"
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub depth: f64,
    pub normal: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    pub width: u32,
    pub height: u32,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    half_angle: f64,
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn alike(one: &Surface, other: &Surface) -> f64 {
    dot(one.normal, other.normal).max(0.0).powi(4)
}

fn between(from: Vec3, to: Vec3) -> Vec3 {
    [to[0] - from[0], to[1] - from[1], to[2] - from[2]]
}

pub fn half_size(width: u32, height: u32) -> (u32, u32) {
    (width.div_ceil(2), height.div_ceil(2))
}

pub fn phase_at(x: u32, y: u32) -> usize {
    PHASE_ORDER[((y & 3) * 4 + (x & 3)) as usize]
}

pub fn phase_turn(phase: usize) -> [f64; 2] {
    let (sin, cos) = sin_cos_degrees(360.0 * phase as f64 / PHASES as f64);
    [cos, sin]
}

pub fn sample_offsets(phase: usize) -> [[f64; 2]; SAMPLES] {
    let [cos, sin] = phase_turn(phase);
    std::array::from_fn(|index| {
        let (across, along) = sin_cos_degrees((GOLDEN_ANGLE * index as f64) % 360.0);
        let reach = (index as f64 + 2.0) / (SAMPLES as f64 + 2.0);
        let [x, y] = [along * reach, across * reach];
        [x * cos - y * sin, x * sin + y * cos]
    })
}

impl Lens {
    pub fn new(camera: &PerspectiveCamera, width: u32, height: u32) -> Self {
        let [forward, right, up] = camera.rotation.axes();
        let half_angle = (camera.fov.to_radians() / 2.0).tan();
        let aspect = f64::from(width) / f64::from(height);
        Lens {
            width,
            height,
            forward,
            right: right.map(|v| v * half_angle),
            up: up.map(|v| v * half_angle / aspect),
            half_angle,
        }
    }

    pub fn ray(&self, x: u32, y: u32) -> Vec3 {
        let across = (f64::from(x) + 0.5) / f64::from(self.width) * 2.0 - 1.0;
        let down = 1.0 - (f64::from(y) + 0.5) / f64::from(self.height) * 2.0;
        [0, 1, 2].map(|axis| self.forward[axis] + self.right[axis] * across + self.up[axis] * down)
    }

    fn position(&self, half: (u32, u32), depth: f64) -> Vec3 {
        self.ray(half.0 * 2, half.1 * 2).map(|v| v * depth)
    }

    fn half_size(&self) -> (u32, u32) {
        half_size(self.width, self.height)
    }

    pub fn reach_at_one_cm(&self, radius: f64) -> f64 {
        radius * f64::from(self.half_size().0) / (2.0 * self.half_angle)
    }

    pub fn largest_circle(&self) -> f64 {
        f64::from(self.half_size().0) / 2.0
    }

    pub fn circle(&self, radius: f64, depth: f64) -> f64 {
        (self.reach_at_one_cm(radius) / depth).min(self.largest_circle())
    }

    fn step(&self, from: (u32, u32), by: [f64; 2]) -> Option<(u32, u32)> {
        let (width, height) = self.half_size();
        let x = f64::from(from.0) + (by[0] + 0.5).floor();
        let y = f64::from(from.1) + (by[1] + 0.5).floor();
        let inside = x >= 0.0 && y >= 0.0 && x < f64::from(width) && y < f64::from(height);
        inside.then_some((x as u32, y as u32))
    }
}

pub fn openness(
    lens: &Lens,
    radius: f64,
    seen: &impl Fn(u32, u32) -> Option<Surface>,
    half: (u32, u32),
) -> f64 {
    let at_half = |(x, y): (u32, u32)| seen(x * 2, y * 2);
    let Some(surface) = at_half(half) else {
        return 1.0;
    };
    let centre = lens.position(half, surface.depth);
    let circle = lens.circle(radius, surface.depth);
    let mut sum = 0.0;
    for offset in sample_offsets(phase_at(half.0, half.1)) {
        let Some(tap) = lens.step(half, offset.map(|v| v * circle)) else {
            continue;
        };
        let Some(other) = at_half(tap).filter(|_| tap != half) else {
            continue;
        };
        let away = between(centre, lens.position(tap, other.depth));
        let distance = dot(away, away).sqrt();
        if distance > 0.0 {
            let facing = (dot(away, surface.normal) / distance).max(0.0);
            sum += facing * (1.0 - distance / radius).max(0.0);
        }
    }
    (1.0 - sum / SAMPLES as f64).max(0.0)
}

fn blurred_along(
    lens: &Lens,
    seen: &impl Fn(u32, u32) -> Option<Surface>,
    open: &[f64],
    along: [f64; 2],
) -> Vec<f64> {
    let (width, height) = lens.half_size();
    let blur = |half: (u32, u32)| {
        let Some(surface) = seen(half.0 * 2, half.1 * 2) else {
            return 1.0;
        };
        let centre = lens.position(half, surface.depth);
        let mut sum = 0.0;
        let mut total = 0.0;
        for (index, weight) in BLUR_WEIGHTS.into_iter().enumerate() {
            let steps = index as f64 - 2.0;
            let Some(tap) = lens.step(half, along.map(|v| v * steps)) else {
                continue;
            };
            let Some(other) = seen(tap.0 * 2, tap.1 * 2) else {
                continue;
            };
            let away = between(centre, lens.position(tap, other.depth));
            if dot(away, surface.normal).abs() <= BLUR_LIMIT_CM {
                let weight = if tap == half {
                    weight
                } else {
                    weight * alike(&surface, &other)
                };
                sum += open[(tap.1 * width + tap.0) as usize] * weight;
                total += weight;
            }
        }
        sum / total
    };
    (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(blur)
        .collect()
}

pub fn blurred(lens: &Lens, seen: &impl Fn(u32, u32) -> Option<Surface>, open: &[f64]) -> Vec<f64> {
    let mut open = open.to_vec();
    for _ in 0..BLUR_ROUNDS {
        for along in [[1.0, 0.0], [0.0, 1.0]] {
            open = blurred_along(lens, seen, &open, along);
        }
    }
    open
}

pub fn upsampled(
    lens: &Lens,
    strength: f64,
    seen: &impl Fn(u32, u32) -> Option<Surface>,
    open: &[f64],
    (x, y): (u32, u32),
) -> f64 {
    let Some(surface) = seen(x, y) else {
        return 1.0;
    };
    let (width, height) = lens.half_size();
    let mut sum = 0.0;
    let mut total = 0.0;
    for (across, down) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let tap = (
            (x / 2 + across).min(width - 1),
            (y / 2 + down).min(height - 1),
        );
        let Some(other) = seen(tap.0 * 2, tap.1 * 2) else {
            continue;
        };
        let share = |at: u32, far: u32| {
            let part = f64::from(at % 2) * 0.5;
            if far == 1 { part } else { 1.0 - part }
        };
        let apart = (other.depth - surface.depth).abs() / CM_PER_M;
        let near = ((UPSAMPLE_LIMIT_M - apart) * alike(&surface, &other)).max(LEAST_TAP_WEIGHT);
        let weight = share(x, across) * share(y, down) * near;
        sum += open[(tap.1 * width + tap.0) as usize] * weight;
        total += weight;
    }
    let open = if total > 0.0 { sum / total } else { 1.0 };
    (1.0 - strength * (1.0 - open)).max(0.0)
}

pub fn shading(
    camera: &PerspectiveCamera,
    ssao: Ssao,
    (width, height): (u32, u32),
    seen: impl Fn(u32, u32) -> Option<Surface>,
) -> Vec<f64> {
    let lens = Lens::new(camera, width, height);
    let half = lens.half_size();
    let open: Vec<f64> = (0..half.1)
        .flat_map(|y| (0..half.0).map(move |x| (x, y)))
        .map(|at| openness(&lens, ssao.radius, &seen, at))
        .collect();
    let open = blurred(&lens, &seen, &open);
    let strength = f64::from(ssao.strength);
    (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(|at| upsampled(&lens, strength, &seen, &open, at))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Rotator;

    const WIDTH: u32 = 160;
    const HEIGHT: u32 = 90;
    const FULL: Ssao = Ssao {
        strength: 1.0,
        radius: DEFAULT_RADIUS,
    };

    type Plane = (Vec3, f64);

    fn camera(eye: Vec3, pitch: f64, yaw: f64) -> PerspectiveCamera {
        PerspectiveCamera::new(eye, Rotator::new(pitch, yaw, 0.0), 90.0).unwrap()
    }

    fn planes(
        camera: &PerspectiveCamera,
        size: (u32, u32),
        planes: Vec<Plane>,
    ) -> impl Fn(u32, u32) -> Option<Surface> {
        let lens = Lens::new(camera, size.0, size.1);
        let eye = camera.location;
        move |x, y| {
            let ray = lens.ray(x, y);
            planes
                .iter()
                .filter_map(|&(normal, offset)| {
                    let depth = (offset - dot(eye, normal)) / dot(ray, normal);
                    (depth > 0.0 && depth.is_finite()).then_some(Surface { depth, normal })
                })
                .min_by(|a, b| a.depth.total_cmp(&b.depth))
        }
    }

    const FLOOR: Plane = ([0.0, 0.0, 1.0], 0.0);

    fn wall(x: f64) -> Plane {
        ([-1.0, 0.0, 0.0], -x)
    }

    #[test]
    fn the_phases_are_distinct_and_the_pattern_uses_each_once() {
        let mut used: Vec<usize> = (0..16).map(|at| phase_at(at % 4, at / 4)).collect();
        used.sort_unstable();
        assert_eq!(used, (0..PHASES).collect::<Vec<_>>());
        for one in 0..PHASES {
            for other in 0..one {
                assert!(sample_offsets(one) != sample_offsets(other));
            }
        }
        for offset in sample_offsets(5) {
            assert!(offset[0].hypot(offset[1]) <= 17.0 / 18.0 + 1e-12);
        }
    }

    #[test]
    fn a_single_plane_is_open_at_any_angle() {
        for (pitch, height) in [(-90.0, 170.0), (-30.0, 170.0), (-4.0, 100.0)] {
            let camera = camera([0.0, 0.0, height], pitch, 20.0);
            let seen = planes(&camera, (WIDTH, HEIGHT), vec![FLOOR]);
            for open in shading(&camera, FULL, (WIDTH, HEIGHT), seen) {
                assert!(open > 0.999_999, "{pitch} {open}");
            }
        }
    }

    #[test]
    fn a_floor_darkens_towards_a_wall_within_the_radius_only() {
        let camera = camera([0.0, 0.0, 170.0], -35.0, 0.0);
        let seen = planes(&camera, (WIDTH, HEIGHT), vec![FLOOR, wall(400.0)]);
        let lens = Lens::new(&camera, WIDTH, HEIGHT);
        let shaded = shading(&camera, FULL, (WIDTH, HEIGHT), &seen);
        let mut on_the_floor: Vec<(f64, f64)> = (0..HEIGHT)
            .filter_map(|y| {
                let surface = seen(WIDTH / 2, y)?;
                let away = 400.0 - lens.ray(WIDTH / 2, y)[0] * surface.depth;
                let open = shaded[(y * WIDTH + WIDTH / 2) as usize];
                (surface.normal == FLOOR.0).then_some((away, open))
            })
            .collect();
        on_the_floor.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(on_the_floor[0].1 < 0.92, "{on_the_floor:?}");
        for (away, open) in &on_the_floor {
            if *away > DEFAULT_RADIUS + 60.0 {
                assert!(*open > 0.999_999, "{away} {open}");
            }
        }
        let near = on_the_floor.iter().filter(|(away, _)| *away < 120.0);
        let near: Vec<f64> = near.map(|(_, open)| *open).collect();
        assert!(
            near.windows(2).all(|pair| pair[1] > pair[0] - 0.01),
            "{near:?}"
        );
    }

    #[test]
    fn the_circle_stops_at_half_the_screen() {
        let lens = Lens::new(&camera([0.0; 3], 0.0, 0.0), 1920, 1080);
        assert_eq!(lens.circle(150.0, 20.0), 480.0);
        assert!((lens.circle(150.0, 1_000.0) - 72.0).abs() < 1e-9);
    }

    #[test]
    fn the_blur_weights_hide_the_four_pixel_pattern() {
        for first in 0..4 {
            let share: f64 = (first..5).step_by(4).map(|at| BLUR_WEIGHTS[at]).sum();
            assert_eq!(share * 4.0, BLUR_WEIGHTS.iter().sum::<f64>());
        }
    }

    #[test]
    fn the_blur_keeps_a_constant_and_mixes_only_one_surface() {
        let camera = camera([0.0, 0.0, 170.0], -20.0, 0.0);
        let lens = Lens::new(&camera, WIDTH, HEIGHT);
        let (width, height) = lens.half_size();
        let count = (width * height) as usize;
        let floor = planes(&camera, (WIDTH, HEIGHT), vec![FLOOR]);
        for open in blurred(&lens, &floor, &vec![0.25; count]) {
            assert!((open - 0.25).abs() < 1e-12 || open == 1.0, "{open}");
        }
        let striped: Vec<f64> = (0..count).map(|at| f64::from(at % 4 == 0)).collect();
        let at = (40 * width + 40) as usize;
        let mixed = blurred(&lens, &floor, &striped)[at];
        assert!((mixed - 0.25).abs() < 1e-9, "{mixed}");
        let step = |x: u32, _: u32| {
            Some(Surface {
                depth: if x < WIDTH / 2 { 200.0 } else { 203.0 },
                normal: [-1.0, 0.0, 0.0],
            })
        };
        let level = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
        let lens = Lens::new(&level, WIDTH, HEIGHT);
        let sides: Vec<f64> = (0..count)
            .map(|at| f64::from(at as u32 % width < width / 2))
            .collect();
        assert_eq!(blurred(&lens, &step, &sides), sides);
    }

    #[test]
    fn the_upsample_ignores_a_tap_on_another_surface() {
        let lens = Lens::new(&camera([0.0; 3], 0.0, 0.0), WIDTH, HEIGHT);
        let (width, height) = lens.half_size();
        let edge = |x: u32, _: u32| {
            Some(Surface {
                depth: if x <= 40 { 200.0 } else { 300.0 },
                normal: [-1.0, 0.0, 0.0],
            })
        };
        let open: Vec<f64> = (0..width * height)
            .map(|at| f64::from(at % width > 20))
            .collect();
        assert!(upsampled(&lens, 1.0, &edge, &open, (40, 40)) < 0.001);
        assert!(upsampled(&lens, 1.0, &edge, &open, (41, 40)) > 0.999);
        let halved = upsampled(&lens, 0.5, &edge, &open, (40, 40));
        assert!((halved - 0.5).abs() < 0.001);
        let crease = |x: u32, _: u32| {
            Some(Surface {
                depth: 200.0,
                normal: if x <= 40 {
                    [-1.0, 0.0, 0.0]
                } else {
                    [0.0, 0.0, -1.0]
                },
            })
        };
        assert!(upsampled(&lens, 1.0, &crease, &open, (41, 40)) > 0.999);
    }

    #[test]
    fn bad_settings_are_errors() {
        let refused = |strength: f32, radius: f64| Ssao { strength, radius }.check().is_err();
        assert!(FULL.check().is_ok() && Ssao::default().check().is_ok());
        assert!(!Ssao::default().active() && FULL.active());
        assert!(refused(-0.1, 150.0) && refused(4.1, 150.0) && refused(f32::NAN, 150.0));
        assert!(refused(1.0, 0.5) && refused(1.0, 1_001.0) && refused(1.0, f64::NAN));
    }
}
