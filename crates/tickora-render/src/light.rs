use crate::camera::Rotator;
use crate::math::{Mat4, Vec3};

pub const DEFAULT_FALLOFF_POW: f64 = 1.0;
pub const DEFAULT_SPOT_FOV: f64 = 60.0;
pub const DEFAULT_SPOT_ASPECT: f64 = 1.0;
pub const DEFAULT_SPOT_NEAR_PLANE: f64 = 10.0;
pub const DEFAULT_SPOT_FALLOFF_POW: f64 = 1.0;
pub const MIN_SPOT_FOV: f64 = 1.0;
pub const MAX_SPOT_FOV: f64 = 179.0;
pub const SHADOW_OFFSET_SCALE: f64 = 0.75;
pub const SHADOW_DEPTH_BIAS: f64 = 2.0;
pub const SHADOW_SLOPE_BIAS: f64 = 1.5;
pub const DEPTH_MANTISSA_BITS: i32 = 23;
pub const CM_PER_M: f64 = 100.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GoboAnim {
    #[default]
    None,
    Loop,
    Oscillate,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpotShape {
    #[default]
    Cone,
    Square,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShadowResolution {
    Low,
    Medium,
    #[default]
    High,
}

impl ShadowResolution {
    pub fn side(self) -> u32 {
        match self {
            Self::Low => 256,
            Self::Medium => 512,
            Self::High => 1024,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShadowQuality {
    Low,
    #[default]
    Medium,
    High,
}

impl ShadowQuality {
    pub fn kernel(self) -> usize {
        match self {
            Self::Low => 2,
            Self::Medium => 4,
            Self::High => 6,
        }
    }

    pub fn reach(self) -> f64 {
        (self.kernel() - 1) as f64 / 2.0
    }

    pub fn offset_texels(self) -> f64 {
        SHADOW_OFFSET_SCALE * self.kernel() as f64 / 2.0
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            _ => None,
        }
    }
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize(a: Vec3) -> Vec3 {
    let length = dot(a, a).sqrt();
    [a[0] / length, a[1] / length, a[2] / length]
}

pub fn distance_falloff(distance: f64, radius: f64, falloff_pow: f64) -> f64 {
    (1.0 - distance / radius).max(0.0).powf(falloff_pow)
}

pub fn near_share(distance: f64, near_soft: f64) -> f64 {
    if near_soft <= 0.0 {
        return 1.0;
    }
    let away = distance * distance;
    away / (away + near_soft * near_soft)
}

pub fn spot_cone(cos_theta: f64, fov: f64, spot_falloff_pow: f64) -> f64 {
    let cos_half = (fov.to_radians() / 2.0).cos();
    let t = ((1.0 - cos_theta) / (1.0 - cos_half)).clamp(0.0, 1.0);
    (1.0 - t.sqrt()).powf(spot_falloff_pow)
}

pub fn spot_square(view_projection: &Mat4, point: Vec3, spot_falloff_pow: f64) -> f64 {
    match square_off_centre(view_projection, point) {
        Some(from_centre) => (1.0 - from_centre).max(0.0).powf(spot_falloff_pow),
        None => 0.0,
    }
}

pub fn square_off_centre(view_projection: &Mat4, point: Vec3) -> Option<f64> {
    let clip = view_projection.apply([point[0], point[1], point[2], 1.0]);
    (clip[3] > 0.0).then(|| (clip[0] / clip[3]).hypot(clip[1] / clip[3]))
}

pub fn cone_off_centre(cos_theta: f64, fov: f64) -> f64 {
    let cos_half = (fov.to_radians() / 2.0).cos();
    ((1.0 - cos_theta) / (1.0 - cos_half))
        .clamp(0.0, 1.0)
        .sqrt()
}

pub fn shade_cut(off_centre: f64, shade: f64) -> f64 {
    if off_centre >= 1.0 {
        return 0.0;
    }
    let t = ((off_centre - (1.0 - shade)) / shade).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

pub fn spot_form(off_centre: f64, spot_falloff_pow: f64, shade: f64, shade_keeps: f64) -> f64 {
    if shade > 0.0 {
        let within = (1.0 - off_centre).max(0.0).powf(spot_falloff_pow);
        shade_cut(off_centre, shade) * (shade_keeps + (1.0 - shade_keeps) * within)
    } else {
        (1.0 - off_centre).max(0.0).powf(spot_falloff_pow)
    }
}

fn spot_projection(
    location: Vec3,
    rotation: Rotator,
    fov: f64,
    aspect: f64,
    depth_row: [f64; 4],
) -> Mat4 {
    let [forward, right, up] = rotation.axes();
    let row = |axis: Vec3| {
        let along = -(axis[0] * location[0] + axis[1] * location[1] + axis[2] * location[2]);
        [axis[0], axis[1], axis[2], along]
    };
    let view = Mat4::from_rows([row(right), row(up), row(forward), [0.0, 0.0, 0.0, 1.0]]);
    let half = (fov.to_radians() / 2.0).tan();
    let projection = Mat4::from_rows([
        [1.0 / (aspect * half), 0.0, 0.0, 0.0],
        [0.0, 1.0 / half, 0.0, 0.0],
        depth_row,
        [0.0, 0.0, 1.0, 0.0],
    ]);
    projection.mul(&view)
}

pub fn spot_view_projection(
    location: Vec3,
    rotation: Rotator,
    fov: f64,
    aspect: f64,
    near_plane: f64,
) -> Mat4 {
    spot_projection(location, rotation, fov, aspect, [0.0, 0.0, 0.0, near_plane])
}

pub const GLASS_FULL_FROM_CM: f64 = 600.0;
pub const GLASS_LEAST: f64 = 0.04;

pub fn glass_share(away_cm: f64) -> f32 {
    (away_cm / GLASS_FULL_FROM_CM)
        .powi(2)
        .clamp(GLASS_LEAST, 1.0) as f32
}

pub fn spot_shadow_projection(
    location: Vec3,
    rotation: Rotator,
    fov: f64,
    aspect: f64,
    near_plane: f64,
    far_plane: f64,
) -> Mat4 {
    let scale = far_plane / (far_plane - near_plane);
    let depth_row = [0.0, 0.0, scale, -scale * near_plane];
    spot_projection(location, rotation, fov, aspect, depth_row)
}

pub fn shadow_depth(distance: f64, near_plane: f64, far_plane: f64) -> f64 {
    far_plane / (far_plane - near_plane) * (1.0 - near_plane / distance)
}

pub fn shadow_texel_slope(fov: f64, aspect: f64, side: u32) -> f64 {
    2.0 * (fov.to_radians() / 2.0).tan() * aspect.max(1.0) / f64::from(side)
}

pub fn gobo_uv(view_projection: &Mat4, point: Vec3) -> Option<[f64; 2]> {
    let clip = view_projection.apply([point[0], point[1], point[2], 1.0]);
    if clip[3] <= 0.0 {
        return None;
    }
    let x = clip[0] / clip[3];
    let y = clip[1] / clip[3];
    if x.abs() > 1.0 || y.abs() > 1.0 {
        return None;
    }
    Some([0.5 + 0.5 * x, 0.5 - 0.5 * y])
}

pub fn gobo_frame(
    anim: GoboAnim,
    frames: usize,
    frame_ticks: u32,
    start_tick: u64,
    tick: u64,
) -> usize {
    if frames <= 1 || frame_ticks == 0 || tick < start_tick {
        return 0;
    }
    let step = (tick - start_tick) / u64::from(frame_ticks);
    let count = frames as u64;
    match anim {
        GoboAnim::None => 0,
        GoboAnim::Loop => (step % count) as usize,
        GoboAnim::Oscillate => {
            let period = 2 * count - 2;
            let phase = step % period;
            if phase < count {
                phase as usize
            } else {
                (period - phase) as usize
            }
        }
    }
}

pub fn specular_power(material_power: f64) -> f64 {
    (10.0 * material_power).exp2() + 1.0
}

pub fn blinn_phong(normal: Vec3, to_light: Vec3, to_camera: Vec3, power: f64) -> f64 {
    let half = normalize([
        to_light[0] + to_camera[0],
        to_light[1] + to_camera[1],
        to_light[2] + to_camera[2],
    ]);
    dot(normal, half).clamp(0.0, 1.0).powf(power)
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShadowMap {
    pub side: usize,
    pub stored: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowSpot {
    pub view_projection: Mat4,
    pub location: Vec3,
    pub forward: Vec3,
    pub near_plane: f64,
    pub far_plane: f64,
    pub texel_slope: f64,
}

pub fn shadow_receiver(spot: &ShadowSpot, point: Vec3, normal: Vec3, offset_texels: f64) -> Vec3 {
    let from_spot = [0, 1, 2].map(|k| point[k] - spot.location[k]);
    let texel_cm = spot.texel_slope * dot(from_spot, spot.forward).max(0.0);
    let facing = dot(normal, spot.forward);
    let along = offset_texels * texel_cm * (1.0 - facing * facing).max(0.0).sqrt();
    [0, 1, 2].map(|k| point[k] + normal[k] * along)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RasterBias {
    pub constant: i32,
    pub slope_scale: f32,
}

impl RasterBias {
    pub fn new(bias_mul: f32, slope_bias_mul: f32) -> Self {
        RasterBias {
            constant: (SHADOW_DEPTH_BIAS * f64::from(bias_mul)).round() as i32,
            slope_scale: (SHADOW_SLOPE_BIAS * f64::from(slope_bias_mul)) as f32,
        }
    }

    pub fn apply(&self, depth: f64, max_depth: f64, max_slope: f64) -> f64 {
        let unit = if max_depth > 0.0 {
            2f64.powi(max_depth.log2().floor() as i32 - DEPTH_MANTISSA_BITS)
        } else {
            0.0
        };
        let biased =
            depth + f64::from(self.constant) * unit + f64::from(self.slope_scale) * max_slope;
        biased.clamp(0.0, 1.0)
    }
}

pub fn shadow_filter_below(quality: ShadowQuality, texels: f64) -> f64 {
    let part = (texels / quality.reach()).clamp(-1.0, 1.0);
    match quality {
        ShadowQuality::Low => 0.5 + 0.5 * part,
        ShadowQuality::Medium | ShadowQuality::High => 0.5 + part - 0.5 * part * part.abs(),
    }
}

pub fn shadow_texel_weight(quality: ShadowQuality, from_receiver: f64) -> f64 {
    shadow_filter_below(quality, from_receiver + 1.0) - shadow_filter_below(quality, from_receiver)
}

pub fn shadow_factor(
    map: &ShadowMap,
    spot: &ShadowSpot,
    quality: ShadowQuality,
    receiver: Vec3,
) -> f64 {
    let Some(uv) = gobo_uv(&spot.view_projection, receiver) else {
        return 1.0;
    };
    let distance = dot(
        [
            receiver[0] - spot.location[0],
            receiver[1] - spot.location[1],
            receiver[2] - spot.location[2],
        ],
        spot.forward,
    );
    let depth = shadow_depth(distance, spot.near_plane, spot.far_plane);
    let texel = uv.map(|part| part * map.side as f64);
    let first = texel.map(|at| (at - quality.reach()).floor());
    let last_pair = map.side as i64 - 2;
    let taps = |axis: usize| {
        (0..quality.kernel()).map(move |index| {
            let pair = (first[axis] as i64 + index as i64 / 2 * 2).clamp(0, last_pair);
            let from_receiver = first[axis] + index as f64 - texel[axis];
            (
                pair as usize + index % 2,
                shadow_texel_weight(quality, from_receiver),
            )
        })
    };
    taps(1)
        .flat_map(|(row, down)| taps(0).map(move |(column, across)| (row, column, down * across)))
        .filter(|(row, column, _)| depth <= map.stored[row * map.side + column])
        .map(|(_, _, weight)| weight)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUALITIES: [ShadowQuality; 3] = [
        ShadowQuality::Low,
        ShadowQuality::Medium,
        ShadowQuality::High,
    ];

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn distance_falloff_runs_from_one_at_the_light_to_zero_at_the_radius() {
        assert_eq!(distance_falloff(0.0, 500.0, 1.0), 1.0);
        assert_eq!(distance_falloff(500.0, 500.0, 1.0), 0.0);
        assert_eq!(distance_falloff(900.0, 500.0, 1.0), 0.0);
        assert!(close(distance_falloff(125.0, 500.0, 1.0), 0.75));
        assert!(close(distance_falloff(250.0, 500.0, 1.0), 0.5));
    }

    #[test]
    fn distance_falloff_power_raises_the_linear_value() {
        for distance in [0.0, 50.0, 200.0, 499.0] {
            let linear = distance_falloff(distance, 500.0, 1.0);
            assert!(close(
                distance_falloff(distance, 500.0, 2.0),
                linear * linear
            ));
        }
    }

    #[test]
    fn a_soft_light_is_spared_near_and_kept_far_and_a_plain_one_is_whole() {
        assert_eq!(near_share(0.0, 0.0), 1.0);
        assert_eq!(near_share(55.0, 0.0), 1.0);
        assert_eq!(near_share(0.0, 100.0), 0.0);
        assert!(close(near_share(100.0, 100.0), 0.5));
        assert!(close(near_share(200.0, 100.0), 0.8));
        assert!(near_share(900.0, 100.0) > 0.98);
    }

    #[test]
    fn spot_cone_is_one_on_the_axis_and_zero_from_the_edge() {
        let fov = 60.0;
        let edge = (fov / 2.0_f64).to_radians().cos();
        assert_eq!(spot_cone(1.0, fov, 1.0), 1.0);
        assert!(close(spot_cone(edge, fov, 1.0), 0.0));
        assert_eq!(spot_cone(0.0, fov, 1.0), 0.0);
        assert_eq!(spot_cone(-1.0, fov, 1.0), 0.0);
        let inside = 15.0_f64.to_radians().cos();
        let value = spot_cone(inside, fov, 1.0);
        assert!(value > 0.0 && value < 1.0);
    }

    #[test]
    fn spot_falloff_power_raises_the_cone() {
        for degrees in [0.0, 5.0, 12.0, 20.0, 29.0] {
            let cos_theta = f64::to_radians(degrees).cos();
            let one = spot_cone(cos_theta, 60.0, 1.0);
            assert!(close(spot_cone(cos_theta, 60.0, 4.0), one.powi(4)));
        }
    }

    #[test]
    fn spot_cone_shrinks_with_the_angle() {
        let mut previous = spot_cone(1.0, 60.0, 1.0);
        for tenth in 1..=300 {
            let next = spot_cone((f64::from(tenth) / 10.0).to_radians().cos(), 60.0, 1.0);
            assert!(next <= previous, "{tenth}");
            previous = next;
        }
    }

    #[test]
    fn a_shade_cuts_within_its_edge_and_the_cone_falls_off_inside_it() {
        for off_centre in [0.0, 0.4, 0.75] {
            assert_eq!(shade_cut(off_centre, 0.25), 1.0);
            assert_eq!(spot_form(off_centre, 0.0, 0.25, 0.0), 1.0);
            assert!(close(
                spot_form(off_centre, 3.0, 0.25, 0.0),
                (1.0 - off_centre).powi(3)
            ));
        }
        assert!(close(shade_cut(0.875, 0.25), 0.5));
        assert!(shade_cut(0.8, 0.25) > shade_cut(0.95, 0.25));
        assert_eq!(shade_cut(1.0, 0.25), 0.0);
        assert_eq!(shade_cut(1.0, 1.0), 0.0);
        assert_eq!(shade_cut(1.5, 0.25), 0.0);
        assert!(close(spot_form(0.5, 2.0, 0.0, 0.0), 0.25));
        assert!(close(spot_form(0.5, 2.0, 0.0, 0.4), 0.25));
        assert!(close(spot_form(0.5, 2.0, 0.25, 0.2), 0.4));
        let under_the_line = spot_form(0.74, 3.0, 0.25, 0.1);
        assert!(
            under_the_line >= 0.1,
            "the line shows: light stands under the cut"
        );
        assert!(
            under_the_line < 0.2 * spot_form(0.0, 3.0, 0.25, 0.1),
            "and no bright rim"
        );
        assert_eq!(spot_form(1.0, 3.0, 0.25, 0.1), 0.0);
        assert!(close(cone_off_centre(1.0, 90.0), 0.0));
        assert!(close(cone_off_centre(45f64.to_radians().cos(), 90.0), 1.0));
    }

    #[test]
    fn the_square_form_falls_in_a_straight_line_across_the_projected_square() {
        let vp = spot_view_projection(
            [0.0, 0.0, 0.0],
            Rotator::new(0.0, 0.0, 0.0),
            90.0,
            2.0,
            10.0,
        );
        let [forward, right, up] = Rotator::new(0.0, 0.0, 0.0).axes();
        let at = |depth: f64, across: f64, high: f64| -> Vec3 {
            std::array::from_fn(|k| forward[k] * depth + right[k] * across + up[k] * high)
        };
        assert_eq!(spot_square(&vp, at(300.0, 0.0, 0.0), 1.0), 1.0);
        assert!(close(spot_square(&vp, at(300.0, 300.0, 0.0), 1.0), 0.5));
        assert!(close(spot_square(&vp, at(300.0, 0.0, 150.0), 1.0), 0.5));
        assert!(close(spot_square(&vp, at(100.0, 0.0, 50.0), 1.0), 0.5));
        assert!(close(spot_square(&vp, at(300.0, 0.0, 150.0), 3.0), 0.125));
        assert_eq!(spot_square(&vp, at(300.0, 0.0, 300.0), 1.0), 0.0);
        assert_eq!(spot_square(&vp, at(300.0, 600.0, 300.0), 1.0), 0.0);
        assert_eq!(spot_square(&vp, at(-300.0, 0.0, 0.0), 1.0), 0.0);
    }

    fn straight_down() -> Mat4 {
        spot_view_projection(
            [0.0, 0.0, 400.0],
            Rotator::new(-90.0, 0.0, 0.0),
            90.0,
            2.0,
            DEFAULT_SPOT_NEAR_PLANE,
        )
    }

    #[test]
    fn the_axis_projects_to_the_gobo_centre() {
        let uv = gobo_uv(&straight_down(), [0.0, 0.0, 0.0]).unwrap();
        assert!(close(uv[0], 0.5) && close(uv[1], 0.5));
        let ahead = spot_view_projection(
            [100.0, 200.0, 50.0],
            Rotator::new(0.0, 0.0, 0.0),
            60.0,
            1.0,
            10.0,
        );
        let uv = gobo_uv(&ahead, [700.0, 200.0, 50.0]).unwrap();
        assert!(close(uv[0], 0.5) && close(uv[1], 0.5));
    }

    #[test]
    fn frustum_corners_project_to_the_gobo_corners() {
        let vp = spot_view_projection(
            [0.0, 0.0, 0.0],
            Rotator::new(0.0, 0.0, 0.0),
            90.0,
            2.0,
            10.0,
        );
        let [forward, right, up] = Rotator::new(0.0, 0.0, 0.0).axes();
        let depth = 300.0;
        let corner = |sx: f64, sy: f64| {
            let x = sx * 2.0 * depth * 0.999_999;
            let y = sy * depth * 0.999_999;
            [
                forward[0] * depth + right[0] * x + up[0] * y,
                forward[1] * depth + right[1] * x + up[1] * y,
                forward[2] * depth + right[2] * x + up[2] * y,
            ]
        };
        let expect = |sx: f64, sy: f64, u: f64, v: f64| {
            let uv = gobo_uv(&vp, corner(sx, sy)).unwrap();
            assert!(
                (uv[0] - u).abs() < 1e-5 && (uv[1] - v).abs() < 1e-5,
                "{uv:?}"
            );
        };
        expect(-1.0, 1.0, 0.0, 0.0);
        expect(1.0, 1.0, 1.0, 0.0);
        expect(-1.0, -1.0, 0.0, 1.0);
        expect(1.0, -1.0, 1.0, 1.0);
    }

    #[test]
    fn aspect_widens_the_frustum_only_across() {
        let vp = straight_down();
        assert!(gobo_uv(&vp, [0.0, -700.0, 0.0]).is_some());
        assert!(gobo_uv(&vp, [700.0, 0.0, 0.0]).is_none());
        assert!(gobo_uv(&vp, [0.0, -900.0, 0.0]).is_none());
    }

    #[test]
    fn points_behind_the_light_are_rejected() {
        let vp = straight_down();
        assert!(gobo_uv(&vp, [0.0, 0.0, 800.0]).is_none());
        assert!(gobo_uv(&vp, [0.0, 0.0, 400.0]).is_none());
    }

    #[test]
    fn none_always_shows_the_first_frame() {
        for tick in 0..100 {
            assert_eq!(gobo_frame(GoboAnim::None, 4, 6, 0, tick), 0);
        }
    }

    #[test]
    fn loop_walks_the_frames_and_wraps() {
        let frames: Vec<usize> = (0..30)
            .step_by(6)
            .map(|tick| gobo_frame(GoboAnim::Loop, 4, 6, 0, tick))
            .collect();
        assert_eq!(frames, vec![0, 1, 2, 3, 0]);
        assert_eq!(gobo_frame(GoboAnim::Loop, 4, 6, 0, 5), 0);
        assert_eq!(gobo_frame(GoboAnim::Loop, 4, 6, 0, 11), 1);
    }

    #[test]
    fn oscillate_goes_there_and_back() {
        let frames: Vec<usize> = (0..9)
            .map(|step| gobo_frame(GoboAnim::Oscillate, 4, 6, 0, step * 6))
            .collect();
        assert_eq!(frames, vec![0, 1, 2, 3, 2, 1, 0, 1, 2]);
        let pair: Vec<usize> = (0..4)
            .map(|step| gobo_frame(GoboAnim::Oscillate, 2, 1, 0, step))
            .collect();
        assert_eq!(pair, vec![0, 1, 0, 1]);
    }

    #[test]
    fn frames_hold_before_the_start_tick_and_count_from_it() {
        assert_eq!(gobo_frame(GoboAnim::Loop, 4, 6, 100, 0), 0);
        assert_eq!(gobo_frame(GoboAnim::Loop, 4, 6, 100, 99), 0);
        assert_eq!(gobo_frame(GoboAnim::Loop, 4, 6, 100, 106), 1);
        assert_eq!(gobo_frame(GoboAnim::Oscillate, 4, 6, 100, 124), 2);
    }

    #[test]
    fn one_frame_gobos_never_change() {
        for anim in [GoboAnim::None, GoboAnim::Loop, GoboAnim::Oscillate] {
            for tick in 0..50 {
                assert_eq!(gobo_frame(anim, 1, 3, 0, tick), 0);
            }
        }
    }

    #[test]
    fn resolutions_and_qualities_follow_hpl2() {
        assert_eq!(ShadowResolution::default(), ShadowResolution::High);
        assert_eq!(ShadowResolution::Low.side(), 256);
        assert_eq!(ShadowResolution::Medium.side(), 512);
        assert_eq!(ShadowResolution::High.side(), 1024);
        assert_eq!(ShadowQuality::default(), ShadowQuality::Medium);
        let all = [
            ShadowQuality::Low,
            ShadowQuality::Medium,
            ShadowQuality::High,
        ];
        for quality in all {
            assert_eq!(ShadowQuality::parse(quality.name()), Some(quality));
        }
        assert_eq!(ShadowQuality::parse("ultra"), None);
        assert_eq!(all.map(ShadowQuality::kernel), [2, 4, 6]);
    }

    #[test]
    fn specular_power_runs_from_two_to_1025() {
        assert_eq!(specular_power(0.0), 2.0);
        assert_eq!(specular_power(1.0), 1025.0);
        assert!(close(specular_power(0.5), 33.0));
    }

    #[test]
    fn blinn_phong_peaks_at_the_mirror_and_narrows_with_power() {
        let up = [0.0, 0.0, 1.0];
        let tilt = |degrees: f64| {
            let r = degrees.to_radians();
            [r.sin(), 0.0, r.cos()]
        };
        assert!(close(blinn_phong(up, tilt(40.0), tilt(-40.0), 33.0), 1.0));
        let mut previous = [1.0, 1.0];
        for step in 1..=20 {
            let off = f64::from(step);
            let low = blinn_phong(up, tilt(40.0), tilt(-40.0 + off), 9.0);
            let high = blinn_phong(up, tilt(40.0), tilt(-40.0 + off), 129.0);
            assert!(low < previous[0] && high < previous[1], "{step}");
            assert!(high < low, "{step}");
            previous = [low, high];
        }
        assert_eq!(
            blinn_phong(up, [1.0, 0.0, -0.2], [-1.0, 0.0, -0.2], 2.0),
            0.0
        );
    }

    #[test]
    fn the_receiver_moves_by_the_texel_under_it_and_by_how_far_it_leans_from_the_spots_axis() {
        let spot = floor_spot(2000.0, 256);
        let up = [0.0, 0.0, 1.0];
        let lean = |degrees: f64| {
            let r = degrees.to_radians();
            [r.sin(), 0.0, r.cos()]
        };
        assert_eq!(
            shadow_receiver(&spot, [300.0, 20.0, 0.0], up, 2.0),
            [300.0, 20.0, 0.0]
        );
        let texel = 2.0 * 400.0 / 256.0;
        let moved = |normal: Vec3, texels: f64| {
            let to = shadow_receiver(&spot, [0.0; 3], normal, texels);
            dot(to, normal)
        };
        assert!(close(moved(lean(90.0), 1.0), texel));
        assert!(close(moved(lean(30.0), 3.0), 1.5 * texel));
        let nearer = shadow_receiver(&spot, [0.0, 0.0, 200.0], lean(90.0), 1.0);
        assert!(close(nearer[0], texel / 2.0));
    }

    fn floor_spot(far_plane: f64, side: u32) -> ShadowSpot {
        let rotation = Rotator::new(-90.0, 0.0, 0.0);
        let location = [0.0, 0.0, 400.0];
        ShadowSpot {
            view_projection: spot_view_projection(location, rotation, 90.0, 1.0, 10.0),
            location,
            forward: rotation.axes()[0],
            near_plane: 10.0,
            far_plane,
            texel_slope: shadow_texel_slope(90.0, 1.0, side),
        }
    }

    fn half_occluded(side: usize, stored: f64) -> ShadowMap {
        let mut map = vec![1.0; side * side];
        for y in 0..side {
            for x in side / 2..side {
                map[y * side + x] = stored;
            }
        }
        ShadowMap { side, stored: map }
    }

    #[test]
    fn shadow_depth_runs_from_zero_at_the_near_plane_to_one_at_the_far_plane() {
        assert_eq!(shadow_depth(10.0, 10.0, 2000.0), 0.0);
        assert!(close(shadow_depth(2000.0, 10.0, 2000.0), 1.0));
        let mut previous = 0.0;
        for step in 1..100 {
            let depth = shadow_depth(10.0 + f64::from(step) * 19.9, 10.0, 2000.0);
            assert!(depth > previous);
            previous = depth;
        }
    }

    #[test]
    fn a_glowing_glass_gives_the_picture_no_more_light_from_near_than_from_afar() {
        let of_the_picture = |away: f64| f64::from(glass_share(away)) / (away * away);
        let full = of_the_picture(GLASS_FULL_FROM_CM);
        for away in [150.0, 200.0, 350.0, 599.0] {
            let share = of_the_picture(away) / full;
            assert!((share - 1.0).abs() < 1e-6, "{away} {share}");
        }
        assert_eq!(glass_share(2_000.0), 1.0);
        assert_eq!(glass_share(0.0), GLASS_LEAST as f32);
    }

    #[test]
    fn the_shadow_projection_keeps_the_spots_xy_and_stores_standard_depth() {
        let rotation = Rotator::new(-60.0, 30.0, 0.0);
        let location = [100.0, -50.0, 300.0];
        let gobo = spot_view_projection(location, rotation, 70.0, 1.5, 10.0);
        let shadow = spot_shadow_projection(location, rotation, 70.0, 1.5, 10.0, 900.0);
        let [forward, right, up] = rotation.axes();
        for (along, across, high) in [(50.0, 10.0, -5.0), (400.0, -80.0, 30.0)] {
            let point: Vec3 = std::array::from_fn(|k| {
                location[k] + forward[k] * along + right[k] * across + up[k] * high
            });
            let a = gobo.apply([point[0], point[1], point[2], 1.0]);
            let b = shadow.apply([point[0], point[1], point[2], 1.0]);
            assert!(close(a[0] / a[3], b[0] / b[3]) && close(a[1] / a[3], b[1] / b[3]));
            assert!(close(b[3], along));
            assert!(close(b[2] / b[3], shadow_depth(along, 10.0, 900.0)));
        }
    }

    #[test]
    fn a_texel_covers_its_share_of_the_cone_at_one_centimetre() {
        assert!(close(shadow_texel_slope(90.0, 1.0, 256), 2.0 / 256.0));
        assert!(close(shadow_texel_slope(90.0, 1.5, 512), 3.0 / 512.0));
        assert!(close(shadow_texel_slope(90.0, 0.5, 512), 2.0 / 512.0));
    }

    #[test]
    fn the_weights_of_the_texels_under_the_filter_sum_to_one() {
        for quality in QUALITIES {
            for at in [0.0, 0.25, 0.5, 0.7, 0.999] {
                let first = (at - quality.reach()).floor() - at;
                let weights: Vec<f64> = (0..quality.kernel())
                    .map(|index| shadow_texel_weight(quality, first + index as f64))
                    .collect();
                assert!(weights.iter().all(|weight| *weight >= 0.0));
                assert!(close(weights.iter().sum(), 1.0), "{quality:?} {at}");
            }
        }
    }

    #[test]
    fn each_weight_is_the_area_of_the_filter_over_its_texel() {
        for quality in QUALITIES {
            let reach = quality.reach();
            let height = |x: f64| match quality {
                ShadowQuality::Low => f64::from(u8::from(x.abs() <= reach)),
                _ => (1.0 - x.abs() / reach).max(0.0) / reach,
            };
            for left in [-3.2, -2.5, -1.5, -0.9, -0.5, 0.0, 0.4, 1.7] {
                let steps = 100_000;
                let area: f64 = (0..steps)
                    .map(|step| height(left + (f64::from(step) + 0.5) / f64::from(steps)))
                    .sum::<f64>()
                    / f64::from(steps);
                let weight = shadow_texel_weight(quality, left);
                assert!(
                    (weight - area).abs() < 1e-4,
                    "{quality:?} {left} {weight} {area}"
                );
            }
        }
    }

    #[test]
    fn a_texel_at_the_receivers_own_depth_is_lit() {
        let spot = floor_spot(2000.0, 64);
        let depth = shadow_depth(400.0, 10.0, 2000.0);
        for (stored, lit) in [(depth, 1.0), (depth - 1e-9, 0.0)] {
            let map = ShadowMap {
                side: 64,
                stored: vec![stored; 64 * 64],
            };
            for quality in QUALITIES {
                let factor = shadow_factor(&map, &spot, quality, [0.0; 3]);
                assert!(close(factor, lit), "{quality:?} {factor}");
            }
        }
    }

    #[test]
    fn nothing_in_front_is_lit_and_a_full_occluder_is_dark() {
        let spot = floor_spot(2000.0, 64);
        let open = ShadowMap {
            side: 64,
            stored: vec![1.0; 64 * 64],
        };
        let full = ShadowMap {
            side: 64,
            stored: vec![shadow_depth(200.0, 10.0, 2000.0); 64 * 64],
        };
        for quality in QUALITIES {
            for point in [[0.0, 0.0, 0.0], [150.0, -90.0, 0.0]] {
                assert!(close(shadow_factor(&open, &spot, quality, point), 1.0));
                assert_eq!(shadow_factor(&full, &spot, quality, point), 0.0);
            }
            for outside in [[0.0, 0.0, 300.0], [0.0, 0.0, 900.0], [900.0, 0.0, 0.0]] {
                assert!(close(shadow_factor(&full, &spot, quality, outside), 1.0));
            }
        }
    }

    #[test]
    fn low_is_bilinear_across_the_occluders_edge() {
        let spot = floor_spot(2000.0, 64);
        let map = half_occluded(64, shadow_depth(200.0, 10.0, 2000.0));
        let at_edge = shadow_factor(&map, &spot, ShadowQuality::Low, [0.0, 0.0, 0.0]);
        assert!(close(at_edge, 0.5), "{at_edge}");
        let texel = 400.0 * 2.0 / 64.0;
        let right = Rotator::new(-90.0, 0.0, 0.0).axes()[1];
        let across = |cm: f64| right.map(|v| v * cm);
        let quarter = shadow_factor(&map, &spot, ShadowQuality::Low, across(texel / 4.0));
        assert!(close(quarter, 0.25), "{quarter}");
        let far = shadow_factor(&map, &spot, ShadowQuality::Low, across(texel * 2.0));
        assert_eq!(far, 0.0);
    }

    #[test]
    fn medium_and_high_fall_smoothly_and_symmetrically_across_the_edge() {
        let spot = floor_spot(2000.0, 64);
        let map = half_occluded(64, shadow_depth(200.0, 10.0, 2000.0));
        let texel = 400.0 * 2.0 / 64.0;
        let right = Rotator::new(-90.0, 0.0, 0.0).axes()[1];
        let across = |cm: f64| right.map(|v| v * cm);
        for quality in [ShadowQuality::Medium, ShadowQuality::High] {
            let reach = quality.reach() + 0.5;
            let mut previous = 1.0;
            for step in -40_i32..=40 {
                let x = f64::from(step) * texel * reach / 40.0;
                let value = shadow_factor(&map, &spot, quality, across(x));
                let mirror = shadow_factor(&map, &spot, quality, across(-x));
                assert!(value <= previous + 1e-12, "{step} {value}");
                assert!(close(value + mirror, 1.0), "{step} {value} {mirror}");
                previous = value;
            }
            assert_eq!(previous, 0.0);
            let before = shadow_factor(&map, &spot, quality, across(-texel * reach));
            assert!(close(before, 1.0));
        }
    }

    #[test]
    fn the_raster_bias_scales_the_measured_defaults_and_rounds_half_away() {
        assert_eq!(
            RasterBias::new(1.0, 1.0),
            RasterBias {
                constant: SHADOW_DEPTH_BIAS as i32,
                slope_scale: SHADOW_SLOPE_BIAS as f32
            }
        );
        let eighth = RasterBias::new(0.125, 2.0);
        assert_eq!(eighth.constant, (SHADOW_DEPTH_BIAS / 8.0).round() as i32);
        assert_eq!(eighth.slope_scale, 2.0 * SHADOW_SLOPE_BIAS as f32);
        assert_eq!(
            RasterBias::new(0.0, 0.0),
            RasterBias {
                constant: 0,
                slope_scale: 0.0
            }
        );
    }

    #[test]
    fn the_raster_bias_moves_by_float_steps_and_the_slope_and_stays_in_range() {
        let bias = RasterBias {
            constant: 3,
            slope_scale: 2.0,
        };
        let depth = shadow_depth(400.0, 10.0, 2000.0);
        let steps = 3.0 * 2f64.powi(-24);
        assert_eq!(bias.apply(depth, depth, 0.0), depth + steps);
        assert!(close(
            bias.apply(depth, depth, 1.0e-4),
            depth + steps + 2.0e-4
        ));
        assert_eq!(bias.apply(0.9999999, 0.9999999, 1.0), 1.0);
        assert_eq!(RasterBias::new(0.0, 0.0).apply(depth, depth, 0.5), depth);
    }
}
