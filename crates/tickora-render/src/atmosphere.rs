use crate::tone;

pub const HAZE_STEPS: u32 = 32;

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
        let along = ((distance - self.start) / (self.end - self.start)).clamp(0.0, 1.0);
        let curve = if along > 0.0 {
            along.powf(f64::from(self.falloff_exp))
        } else {
            0.0
        };
        curve * f64::from(self.density) * height_factor
    }

    pub fn check(&self) -> Result<(), String> {
        if !(self.start.is_finite() && self.end.is_finite() && self.end > self.start) {
            return Err("fog end must be finite and beyond its start".to_string());
        }
        if !(0.0..=1.0).contains(&self.density) {
            return Err(format!(
                "fog density must be from 0 to 1, got {}",
                self.density
            ));
        }
        tone::check_positive("fog falloff_exp", f64::from(self.falloff_exp))?;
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
pub struct Post {
    pub bloom: Bloom,
    pub grain: f32,
    pub vignette: f32,
    pub saturation: f32,
}

impl Default for Post {
    fn default() -> Self {
        Post {
            bloom: Bloom::default(),
            grain: 0.0,
            vignette: 0.0,
            saturation: 1.0,
        }
    }
}

impl Post {
    pub fn active(&self) -> bool {
        self.bloom.strength > 0.0
            || self.grain > 0.0
            || self.vignette > 0.0
            || self.saturation != 1.0
    }

    pub fn check(&self) -> Result<(), String> {
        for (name, value, most) in [
            ("bloom strength", self.bloom.strength, f32::MAX),
            ("bloom threshold", self.bloom.threshold, f32::MAX),
            ("grain", self.grain, 1.0),
            ("vignette", self.vignette, 1.0),
            ("saturation", self.saturation, 4.0),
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
