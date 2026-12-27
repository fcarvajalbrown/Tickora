use tickora_core::area::AreaBox;
use tickora_core::noise::Location;

use crate::math::Vec3;
use crate::tone::{self, Encode};

pub const HAZE_STEPS: u32 = 8;
pub const MAX_FOG_AREAS: usize = 8;
const LEAST_SLOPE: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fog {
    pub start: f64,
    pub end: f64,
    pub density: f32,
    pub falloff_exp: f32,
    pub height_base: f64,
    pub height_falloff: f32,
    pub color: [f32; 3],
}

impl Default for Fog {
    fn default() -> Self {
        Fog {
            start: 0.0,
            end: 1_000.0,
            density: 0.0,
            falloff_exp: 1.0,
            height_base: 0.0,
            height_falloff: 0.0,
            color: [0.0; 3],
        }
    }
}

impl Fog {
    pub fn active(&self) -> bool {
        self.density > 0.0
    }

    pub fn amount(&self, distance: f64, height_factor: f64) -> f64 {
        let curve = grown(distance, self.start, self.end, self.falloff_exp);
        curve * f64::from(self.density) * height_factor
    }

    pub fn check(&self) -> Result<(), String> {
        check_growth("fog", self.start, self.end, self.density, self.falloff_exp)?;
        if !(self.height_base.is_finite()
            && self.height_falloff.is_finite()
            && self.height_falloff >= 0.0)
        {
            return Err("fog height values must be finite and the falloff at least 0".to_string());
        }
        check_colour("fog color", self.color)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogArea {
    pub min: Vec3,
    pub max: Vec3,
    pub start: f64,
    pub end: f64,
    pub density: f32,
    pub falloff_exp: f32,
    pub color: [f32; 3],
    pub show_backside_inside: bool,
    pub show_backside_outside: bool,
}

impl FogArea {
    pub fn new(min: Vec3, max: Vec3) -> FogArea {
        FogArea {
            min,
            max,
            start: 0.0,
            end: 1_000.0,
            density: 0.0,
            falloff_exp: 1.0,
            color: [0.0; 3],
            show_backside_inside: true,
            show_backside_outside: true,
        }
    }

    pub fn filling(volume: &AreaBox) -> FogArea {
        let corner = |at: &Location| [at.x, at.y, at.z].map(|value| value.to_f64());
        FogArea::new(corner(&volume.min), corner(&volume.max))
    }

    pub fn active(&self) -> bool {
        self.density > 0.0
    }

    pub fn shows_backside(&self, eye: Vec3) -> bool {
        let inside = (0..3).all(|axis| self.min[axis] <= eye[axis] && eye[axis] < self.max[axis]);
        if inside {
            self.show_backside_inside
        } else {
            self.show_backside_outside
        }
    }

    pub fn distance_from(&self, eye: Vec3) -> f64 {
        (0..3)
            .map(|axis| eye[axis] - eye[axis].clamp(self.min[axis], self.max[axis]))
            .map(|gap| gap * gap)
            .sum::<f64>()
            .sqrt()
    }

    pub fn covers(&self, other: &FogArea, eye: Vec3) -> bool {
        let parted = |near: &FogArea, far: &FogArea| {
            (0..3).any(|axis| {
                (near.max[axis] <= far.min[axis] && eye[axis] < far.min[axis])
                    || (near.min[axis] >= far.max[axis] && eye[axis] > far.max[axis])
            })
        };
        parted(self, other) && !parted(other, self)
    }

    pub fn travelled(&self, eye: Vec3, direction: Vec3, reach: f64) -> f64 {
        let (mut entry, mut exit) = (0.0_f64, f64::INFINITY);
        for axis in 0..3 {
            let slope = match direction[axis] {
                flat if flat.abs() >= LEAST_SLOPE => flat,
                down if down < 0.0 => -LEAST_SLOPE,
                _ => LEAST_SLOPE,
            };
            let one = (self.min[axis] - eye[axis]) / slope;
            let other = (self.max[axis] - eye[axis]) / slope;
            entry = entry.max(one.min(other));
            exit = exit.min(one.max(other));
        }
        if exit <= entry {
            return 0.0;
        }
        let last = if self.shows_backside(eye) {
            exit.min(reach)
        } else {
            reach
        };
        (last - entry).max(0.0)
    }

    pub fn amount(&self, eye: Vec3, direction: Vec3, reach: f64) -> f64 {
        let travelled = self.travelled(eye, direction, reach);
        grown(travelled, self.start, self.end, self.falloff_exp) * f64::from(self.density)
    }

    pub fn check(&self) -> Result<(), String> {
        let sound = (0..3).all(|axis| {
            let (low, high) = (self.min[axis], self.max[axis]);
            low.is_finite() && high.is_finite() && high > low
        });
        if !sound {
            return Err("fog area box must be finite with max above min on each axis".to_string());
        }
        if self.start < 0.0 {
            return Err(format!(
                "fog area start must be at least 0, got {}",
                self.start
            ));
        }
        check_growth(
            "fog area",
            self.start,
            self.end,
            self.density,
            self.falloff_exp,
        )?;
        check_colour("fog area color", self.color)
    }
}

pub fn check_fog_areas(areas: &[FogArea]) -> Result<(), String> {
    for area in areas {
        area.check()?;
    }
    let active = areas.iter().filter(|area| area.active()).count();
    if active > MAX_FOG_AREAS {
        return Err(format!(
            "a scene can hold {MAX_FOG_AREAS} active fog areas, got {active}"
        ));
    }
    Ok(())
}

pub fn farthest_first(areas: &[FogArea], eye: Vec3) -> Vec<FogArea> {
    let mut left: Vec<FogArea> = areas.iter().filter(|area| area.active()).copied().collect();
    let mut sorted = Vec::with_capacity(left.len());
    while !left.is_empty() {
        let covers_another = |area: &FogArea| left.iter().any(|other| area.covers(other, eye));
        let (next, _) = left
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                covers_another(a)
                    .cmp(&covers_another(b))
                    .then(b.distance_from(eye).total_cmp(&a.distance_from(eye)))
            })
            .expect("the list is not empty");
        sorted.push(left.remove(next));
    }
    sorted
}

fn grown(distance: f64, start: f64, end: f64, falloff_exp: f32) -> f64 {
    let along = ((distance - start) / (end - start)).clamp(0.0, 1.0);
    if along > 0.0 {
        along.powf(f64::from(falloff_exp))
    } else {
        0.0
    }
}

fn check_growth(
    name: &str,
    start: f64,
    end: f64,
    density: f32,
    falloff_exp: f32,
) -> Result<(), String> {
    if !(start.is_finite() && end.is_finite() && end > start) {
        return Err(format!("{name} end must be finite and beyond its start"));
    }
    if !(0.0..=1.0).contains(&density) {
        return Err(format!("{name} density must be from 0 to 1, got {density}"));
    }
    tone::check_positive(&format!("{name} falloff_exp"), f64::from(falloff_exp))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bloom {
    pub strength: f32,
    pub threshold: f32,
    pub width: f32,
    pub tint: [f32; 3],
}

impl Default for Bloom {
    fn default() -> Self {
        Bloom {
            strength: 0.0,
            threshold: tone::DEFAULT_WHITE_POINT as f32,
            width: 1.0,
            tint: [1.0; 3],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mirrors {
    pub steps: u32,
    pub reach_cm: f32,
    pub thick_cm: f32,
}

impl Mirrors {
    pub const MOST_STEPS: u32 = 64;
    pub const SHOWN: Mirrors = Mirrors {
        steps: 32,
        reach_cm: 1500.0,
        thick_cm: 12.0,
    };
    pub const OFF: Mirrors = Mirrors {
        steps: 0,
        ..Mirrors::SHOWN
    };

    pub fn active(&self) -> bool {
        self.steps > 0
    }

    pub fn check(&self) -> Result<(), String> {
        if self.steps > Mirrors::MOST_STEPS {
            return Err(format!(
                "mirrors take at most {} steps, got {}",
                Mirrors::MOST_STEPS,
                self.steps
            ));
        }
        for (name, value) in [("reach", self.reach_cm), ("thickness", self.thick_cm)] {
            if !(value.is_finite() && value > 0.0) {
                return Err(format!("mirrors {name} must be over 0, got {value}"));
            }
        }
        Ok(())
    }
}

impl Default for Mirrors {
    fn default() -> Self {
        Mirrors::SHOWN
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Haze {
    pub tint: [f32; 3],
    pub near_cm: f32,
}

impl Haze {
    pub const PLAIN: Haze = Haze {
        tint: [1.0; 3],
        near_cm: 0.0,
    };

    pub fn check(&self) -> Result<(), String> {
        check_colour("haze tint", self.tint)?;
        if !(self.near_cm.is_finite() && self.near_cm >= 0.0) {
            return Err(format!(
                "haze gathers from 0 cm or more, got {}",
                self.near_cm
            ));
        }
        Ok(())
    }
}

impl Default for Haze {
    fn default() -> Self {
        Haze::PLAIN
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Post {
    pub bloom: Bloom,
    pub mirrors: Mirrors,
    pub haze: Haze,
    pub cool_shadows: f32,
    pub grain: f32,
    pub vignette: f32,
    pub saturation: f32,
    pub smooth_edges: bool,
    pub encode: Encode,
}

impl Default for Post {
    fn default() -> Self {
        Post {
            bloom: Bloom::default(),
            mirrors: Mirrors::SHOWN,
            haze: Haze::PLAIN,
            cool_shadows: 0.0,
            grain: 0.0,
            vignette: 0.0,
            saturation: 1.0,
            smooth_edges: false,
            encode: Encode::default(),
        }
    }
}

impl Post {
    pub fn active(&self) -> bool {
        self.bloom.strength > 0.0
            || self.grain > 0.0
            || self.vignette > 0.0
            || self.saturation != 1.0
            || self.cool_shadows > 0.0
    }

    pub fn check(&self) -> Result<(), String> {
        self.mirrors.check()?;
        self.haze.check()?;
        for (name, value, most) in [
            ("bloom strength", self.bloom.strength, f32::MAX),
            ("bloom threshold", self.bloom.threshold, f32::MAX),
            ("grain", self.grain, 1.0),
            ("vignette", self.vignette, 1.0),
            ("saturation", self.saturation, 4.0),
            ("cool shadows", self.cool_shadows, 1.0),
        ] {
            if !(value.is_finite() && (0.0..=most).contains(&value)) {
                return Err(format!("{name} is out of range: {value}"));
            }
        }
        if !(self.bloom.width.is_finite() && (0.25..=8.0).contains(&self.bloom.width)) {
            return Err(format!(
                "bloom width must be from 0.25 to 8, got {}",
                self.bloom.width
            ));
        }
        check_colour("bloom tint", self.bloom.tint)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub fog: Fog,
    pub post: Post,
    pub exposure: f32,
    pub ambient: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookArea {
    pub min: Vec3,
    pub max: Vec3,
    pub fade: f64,
    pub look: Look,
}

impl LookArea {
    pub fn share(&self, eye: Vec3) -> f64 {
        let away = (0..3)
            .map(|axis| eye[axis] - eye[axis].clamp(self.min[axis], self.max[axis]))
            .map(|gap| gap * gap)
            .sum::<f64>()
            .sqrt();
        if away <= 0.0 {
            1.0
        } else if away < self.fade {
            1.0 - away / self.fade
        } else {
            0.0
        }
    }

    pub fn check(&self) -> Result<(), String> {
        let ordered = (0..3).all(|axis| self.min[axis] <= self.max[axis]);
        let finite = self.min.iter().chain(&self.max).all(|v| v.is_finite());
        if !(ordered && finite && self.fade.is_finite() && self.fade >= 0.0) {
            return Err(
                "a look area needs finite corners, min at most max, and a fade of at least 0"
                    .to_string(),
            );
        }
        self.look.check()
    }
}

impl Look {
    pub fn check(&self) -> Result<(), String> {
        self.fog.check()?;
        self.post.check()?;
        tone::check_positive("look exposure", f64::from(self.exposure))?;
        check_colour("look ambient", self.ambient)
    }

    pub fn at(&self, areas: &[LookArea], eye: Vec3) -> Look {
        let shares: Vec<f64> = areas.iter().map(|area| area.share(eye)).collect();
        let of_areas: f64 = shares.iter().sum();
        if of_areas <= 0.0 {
            return *self;
        }
        let own = (1.0 - of_areas).max(0.0);
        let whole = own + of_areas;
        let parts: Vec<(f64, &Look)> = std::iter::once((own / whole, self))
            .chain(
                shares
                    .iter()
                    .zip(areas)
                    .map(|(share, area)| (share / whole, &area.look)),
            )
            .filter(|(share, _)| *share > 0.0)
            .collect();
        let wide = |of: &dyn Fn(&Look) -> f64| -> f64 {
            parts.iter().map(|(share, look)| share * of(look)).sum()
        };
        let one = |of: &dyn Fn(&Look) -> f32| -> f32 { wide(&|look| f64::from(of(look))) as f32 };
        let three = |of: &dyn Fn(&Look) -> [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|channel| one(&|look| of(look)[channel]))
        };
        Look {
            fog: Fog {
                start: wide(&|look| look.fog.start),
                end: wide(&|look| look.fog.end),
                density: one(&|look| look.fog.density),
                falloff_exp: one(&|look| look.fog.falloff_exp),
                height_base: wide(&|look| look.fog.height_base),
                height_falloff: one(&|look| look.fog.height_falloff),
                color: three(&|look| look.fog.color),
            },
            post: Post {
                bloom: Bloom {
                    strength: one(&|look| look.post.bloom.strength),
                    threshold: one(&|look| look.post.bloom.threshold),
                    width: one(&|look| look.post.bloom.width),
                    tint: three(&|look| look.post.bloom.tint),
                },
                grain: one(&|look| look.post.grain),
                vignette: one(&|look| look.post.vignette),
                saturation: one(&|look| look.post.saturation),
                cool_shadows: one(&|look| look.post.cool_shadows),
                haze: Haze {
                    tint: three(&|look| look.post.haze.tint),
                    near_cm: one(&|look| look.post.haze.near_cm),
                },
                ..self.post
            },
            exposure: one(&|look| look.exposure),
            ambient: three(&|look| look.ambient),
        }
    }
}

fn check_colour(name: &str, color: [f32; 3]) -> Result<(), String> {
    if color.iter().all(|v| v.is_finite() && *v >= 0.0) {
        Ok(())
    } else {
        Err(format!("{name} must be finite and at least 0"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(saturation: f32, fog_end: f64) -> Look {
        Look {
            fog: Fog {
                end: fog_end,
                density: 0.5,
                ..Fog::default()
            },
            post: Post {
                saturation,
                ..Post::default()
            },
            exposure: 1.0,
            ambient: [0.0; 3],
        }
    }

    #[test]
    fn a_place_has_its_own_look_and_gives_way_to_the_next_over_its_fade() {
        let wide = look(1.0, 1_000.0);
        let road = LookArea {
            min: [0.0, 0.0, 0.0],
            max: [300.0, 300.0, 300.0],
            fade: 200.0,
            look: look(0.5, 2_000.0),
        };
        let hall = LookArea {
            min: [300.0, 0.0, 0.0],
            max: [600.0, 300.0, 300.0],
            fade: 200.0,
            look: look(0.9, 3_000.0),
        };
        assert!(road.check().is_ok());
        assert_eq!(wide.at(&[], [0.0; 3]), wide);
        assert_eq!(wide.at(&[road], [900.0, 0.0, 0.0]), wide);
        assert_eq!(wide.at(&[road], [150.0, 150.0, 150.0]), road.look);
        let leaving = wide.at(&[road], [400.0, 150.0, 150.0]);
        assert!((leaving.post.saturation - 0.75).abs() < 1e-6);
        assert!((leaving.fog.end - 1_500.0).abs() < 1e-9);
        let between = wide.at(&[road, hall], [300.0, 150.0, 150.0]);
        assert!((between.post.saturation - 0.7).abs() < 1e-6);
        let before = wide.at(&[road, hall], [299.0, 150.0, 150.0]);
        let after = wide.at(&[road, hall], [301.0, 150.0, 150.0]);
        assert!((before.post.saturation - after.post.saturation).abs() < 0.01);
        let deep = wide.at(&[road, hall], [50.0, 150.0, 150.0]);
        assert_eq!(deep, road.look);
        let same = wide.at(
            &[
                road,
                LookArea {
                    min: [300.0, 0.0, 0.0],
                    ..road
                },
            ],
            [290.0, 150.0, 150.0],
        );
        assert!((same.post.saturation - 0.5).abs() < 1e-6);
        let mut wrong = road;
        wrong.fade = -1.0;
        assert!(wrong.check().is_err());
        wrong = road;
        wrong.look.post.saturation = 9.0;
        assert!(wrong.check().is_err());
    }

    #[test]
    fn the_defaults_switch_everything_off() {
        assert!(!Fog::default().active());
        assert!(!Post::default().active());
        assert!(Fog::default().check().is_ok());
        assert!(Post::default().check().is_ok());
    }

    #[test]
    fn fog_grows_from_start_to_end_and_stops_at_its_density() {
        let fog = Fog {
            start: 200.0,
            end: 1_000.0,
            density: 0.6,
            falloff_exp: 2.0,
            ..Fog::default()
        };
        assert_eq!(fog.amount(0.0, 1.0), 0.0);
        assert_eq!(fog.amount(200.0, 1.0), 0.0);
        assert!((fog.amount(600.0, 1.0) - 0.15).abs() < 1e-6);
        assert!((fog.amount(5_000.0, 1.0) - 0.6).abs() < 1e-6);
    }

    const AHEAD: Vec3 = [1.0, 0.0, 0.0];

    fn room() -> FogArea {
        FogArea {
            density: 0.8,
            end: 400.0,
            ..FogArea::new([100.0, -50.0, 0.0], [300.0, 50.0, 200.0])
        }
    }

    fn close(value: f64, wanted: f64) {
        assert!((value - wanted).abs() < 1e-3, "{value} {wanted}");
    }

    #[test]
    fn a_ray_counts_only_the_part_inside_the_box() {
        let room = room();
        let outside = [0.0, 0.0, 100.0];
        close(room.travelled(outside, AHEAD, 1_000.0), 200.0);
        close(room.travelled(outside, AHEAD, 250.0), 150.0);
        close(room.travelled(outside, AHEAD, 100.0), 0.0);
        close(room.travelled([200.0, 0.0, 100.0], AHEAD, 1_000.0), 100.0);
        close(room.travelled([200.0, 0.0, 100.0], AHEAD, 60.0), 60.0);
        close(room.travelled([400.0, 0.0, 100.0], AHEAD, 1_000.0), 0.0);
        close(room.travelled([0.0, 80.0, 100.0], AHEAD, 1_000.0), 0.0);
        close(
            room.travelled([200.0, 0.0, 500.0], [0.0, 0.0, -1.0], 1_000.0),
            200.0,
        );
        let slant = [0.6, 0.0, 0.8];
        close(
            room.travelled([100.0, 0.0, 0.0], slant, 1_000.0),
            200.0 / 0.8,
        );
    }

    #[test]
    fn a_hidden_backside_lets_fog_run_on_to_the_surface() {
        let hidden = FogArea {
            show_backside_inside: false,
            show_backside_outside: false,
            ..room()
        };
        let (outside, inside) = ([0.0, 0.0, 100.0], [200.0, 0.0, 100.0]);
        close(hidden.travelled(outside, AHEAD, 1_000.0), 900.0);
        close(hidden.travelled(inside, AHEAD, 1_000.0), 1_000.0);
        close(hidden.travelled(outside, [-1.0, 0.0, 0.0], 1_000.0), 0.0);
        let half = FogArea {
            show_backside_inside: true,
            ..hidden
        };
        close(half.travelled(inside, AHEAD, 1_000.0), 100.0);
        close(half.travelled(outside, AHEAD, 1_000.0), 900.0);
    }

    #[test]
    fn walking_through_a_face_changes_the_amount_smoothly() {
        let room = room();
        for direction in [AHEAD, [-1.0, 0.0, 0.0], [0.6, 0.64, 0.48]] {
            let at = |step: i32| {
                let eye = [f64::from(step) * 0.5, 3.0, 90.0];
                room.amount(eye, direction, 5_000.0)
            };
            for step in 0..800 {
                let change = (at(step + 1) - at(step)).abs();
                assert!(change < 0.003, "{direction:?} {step} {change}");
            }
        }
    }

    #[test]
    fn the_amount_follows_the_curve() {
        let mut room = room();
        let eye = [0.0, 0.0, 100.0];
        close(room.amount(eye, AHEAD, 400.0), 0.4);
        room.falloff_exp = 2.0;
        close(room.amount(eye, AHEAD, 400.0), 0.2);
        room.start = 200.0;
        close(room.amount(eye, AHEAD, 400.0), 0.0);
    }

    #[test]
    fn areas_are_sorted_from_the_eye_and_ties_keep_their_order() {
        let near = room();
        let far = FogArea {
            min: [500.0, 0.0, 0.0],
            max: [600.0, 10.0, 10.0],
            ..near
        };
        let twin = FogArea {
            color: [1.0; 3],
            ..near
        };
        let off = FogArea {
            density: 0.0,
            ..near
        };
        let sorted = farthest_first(&[near, off, far, twin], [0.0; 3]);
        assert_eq!(sorted, [far, near, twin]);
        close(near.distance_from([0.0, 0.0, 100.0]), 100.0);
        close(near.distance_from([200.0, 0.0, 100.0]), 0.0);
    }

    #[test]
    fn a_long_box_beside_the_eye_does_not_cover_the_box_ahead() {
        let ahead = FogArea {
            min: [300.0, -100.0, 0.0],
            max: [700.0, 120.0, 300.0],
            ..room()
        };
        let beside = FogArea {
            min: [-500.0, 150.0, 0.0],
            max: [3_000.0, 400.0, 300.0],
            ..room()
        };
        let eye = [0.0, 0.0, 150.0];
        assert!(beside.distance_from(eye) < ahead.distance_from(eye));
        assert!(ahead.covers(&beside, eye));
        assert!(!beside.covers(&ahead, eye));
        for areas in [[ahead, beside], [beside, ahead]] {
            assert_eq!(farthest_first(&areas, eye), [beside, ahead]);
        }
        let across = [500.0, 800.0, 150.0];
        for areas in [[ahead, beside], [beside, ahead]] {
            assert_eq!(farthest_first(&areas, across), [ahead, beside]);
        }
    }

    #[test]
    fn overlapping_boxes_cover_nothing_and_go_by_distance() {
        let near = room();
        let far = FogArea {
            min: [200.0, -50.0, 0.0],
            max: [900.0, 50.0, 200.0],
            ..near
        };
        let eye = [0.0, 0.0, 100.0];
        assert!(!near.covers(&far, eye) && !far.covers(&near, eye));
        assert_eq!(farthest_first(&[near, far], eye), [far, near]);
    }

    #[test]
    fn three_boxes_that_cover_each_other_in_a_ring_are_all_kept() {
        let bar = |min, max| FogArea { min, max, ..room() };
        let ring = [
            bar([10.0, 10.0, 0.0], [20.0, 20.0, 100.0]),
            bar([20.0, 0.0, 10.0], [30.0, 100.0, 20.0]),
            bar([0.0, 20.0, 20.0], [100.0, 30.0, 30.0]),
        ];
        let eyes = (0..8).map(|corner| {
            [0, 1, 2].map(|axis| {
                if corner >> axis & 1 == 0 {
                    -200.0
                } else {
                    200.0
                }
            })
        });
        let mut rings = 0;
        for eye in eyes {
            let covered = |area: &FogArea| ring.iter().filter(|a| area.covers(a, eye)).count();
            rings += usize::from(ring.iter().all(|area| covered(area) == 1));
            let sorted = farthest_first(&ring, eye);
            assert_eq!(sorted.len(), 3);
            assert!(ring.iter().all(|area| sorted.contains(area)));
        }
        assert!(rings > 0);
    }

    #[test]
    fn separate_boxes_are_sorted_as_every_ray_meets_them() {
        let mut state = 7_u64;
        let mut roll = |below: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % below
        };
        let (mut shared_rays, mut rings) = (0, 0);
        for _ in 0..400 {
            let mut areas: Vec<FogArea> = Vec::new();
            while areas.len() < 4 {
                let min = [0; 3].map(|_| roll(10) as f64 * 100.0);
                let max = min.map(|low| low + (1 + roll(6)) as f64 * 100.0);
                let apart = |other: &FogArea| {
                    (0..3).any(|axis| max[axis] <= other.min[axis] || min[axis] >= other.max[axis])
                };
                if areas.iter().all(apart) {
                    areas.push(FogArea { min, max, ..room() });
                }
            }
            let eye = [0; 3].map(|_| roll(1_600) as f64 + 0.5);
            let sorted = farthest_first(&areas, eye);
            let ringed = (0..4).any(|at| {
                sorted[at + 1..]
                    .iter()
                    .any(|later| sorted[at].covers(later, eye))
            });
            if ringed {
                rings += 1;
                continue;
            }
            for _ in 0..200 {
                let aim = [0; 3].map(|_| roll(1_600) as f64 + 0.25);
                let ray = [0, 1, 2].map(|axis| aim[axis] - eye[axis]);
                let length = ray.iter().map(|v| v * v).sum::<f64>().sqrt();
                let direction = ray.map(|v| v / length);
                let entries: Vec<f64> = sorted
                    .iter()
                    .filter(|area| area.travelled(eye, direction, 9_000.0) > 1e-6)
                    .map(|area| {
                        (0..3)
                            .map(|axis| {
                                let face = if direction[axis] > 0.0 {
                                    area.min[axis]
                                } else {
                                    area.max[axis]
                                };
                                (face - eye[axis]) / direction[axis]
                            })
                            .fold(0.0, f64::max)
                    })
                    .collect();
                shared_rays += usize::from(entries.len() > 1);
                assert!(
                    entries.windows(2).all(|pair| pair[0] >= pair[1]),
                    "{sorted:?} {eye:?} {direction:?} {entries:?}"
                );
            }
        }
        assert!(shared_rays > 1_000, "{shared_rays}");
        assert!(rings < 20, "{rings}");
    }

    #[test]
    fn a_core_box_becomes_a_fog_area_that_is_off() {
        use tickora_core::fx::Fx;
        let at = |x, y, z| Location::new(Fx::from_int(x), Fx::from_int(y), Fx::from_int(z));
        let area = FogArea::filling(&AreaBox::new(at(-10, 0, 5), at(20, 30, 40)));
        assert_eq!(area.min, [-10.0, 0.0, 5.0]);
        assert_eq!(area.max, [20.0, 30.0, 40.0]);
        assert!(!area.active());
        assert!(area.check().is_ok());
    }

    #[test]
    fn fog_area_mistakes_are_errors() {
        let changed = |change: fn(&mut FogArea)| {
            let mut area = room();
            change(&mut area);
            check_fog_areas(&[area])
        };
        assert!(changed(|_| {}).is_ok());
        assert!(changed(|a| a.max[1] = a.min[1]).is_err());
        assert!(changed(|a| a.min[2] = f64::NEG_INFINITY).is_err());
        assert!(changed(|a| a.max[0] = f64::NAN).is_err());
        assert!(changed(|a| a.start = -1.0).is_err());
        assert!(changed(|a| a.start = f64::NAN).is_err());
        assert!(changed(|a| a.end = a.start).is_err());
        assert!(changed(|a| a.density = 1.1).is_err());
        assert!(changed(|a| a.falloff_exp = 0.0).is_err());
        assert!(changed(|a| a.color[2] = -0.1).is_err());
        assert!(check_fog_areas(&[room(); MAX_FOG_AREAS]).is_ok());
        assert!(check_fog_areas(&[room(); MAX_FOG_AREAS + 1]).is_err());
        let off = FogArea {
            density: 0.0,
            ..room()
        };
        assert!(check_fog_areas(&[off; 30]).is_ok());
    }

    #[test]
    fn mistakes_are_errors() {
        let fog = |change: fn(&mut Fog)| {
            let mut fog = Fog::default();
            change(&mut fog);
            fog.check()
        };
        assert!(fog(|f| f.end = f.start).is_err());
        assert!(fog(|f| f.density = 1.5).is_err());
        assert!(fog(|f| f.falloff_exp = 0.0).is_err());
        assert!(fog(|f| f.height_falloff = -1.0).is_err());
        assert!(fog(|f| f.color = [f32::NAN, 0.0, 0.0]).is_err());
        let post = |change: fn(&mut Post)| {
            let mut post = Post::default();
            change(&mut post);
            post.check()
        };
        assert!(post(|p| p.grain = -0.1).is_err());
        assert!(post(|p| p.vignette = 2.0).is_err());
        assert!(post(|p| p.saturation = f32::INFINITY).is_err());
        assert!(post(|p| p.bloom.width = 0.0).is_err());
    }
}
