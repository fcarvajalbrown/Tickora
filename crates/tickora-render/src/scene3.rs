use std::collections::BTreeMap;
use std::sync::Arc;

use crate::ambient::Indirect;
use crate::atmosphere::{Fog, FogArea, Post, check_fog_areas};
use crate::camera::{PerspectiveCamera, Rotator};
use crate::decal::Marks;
use crate::grade::Effects;
use crate::image::Image;
use crate::lamp_box::LampBox;
use crate::light::{self, GoboAnim, RasterBias, ShadowQuality, ShadowResolution, SpotShape};
use crate::math::{Mat4, Vec3};
use crate::mesh::Mesh;
use crate::occlusion::Ssao;
use crate::renderer::Needs;
use crate::scene::Color;
pub use crate::surface::{MATERIAL_BYTES_SIZE, Material};
use crate::texture::Sampling;
use crate::tone::{self, Display};

pub const VERTEX_SIZE: u64 = 48;
pub const TANGENT_SIZE: u64 = 16;
pub const MAX_LIGHTS: usize = 16;
pub const MAX_SPOTS: usize = 16;
pub const MAX_GOBO_FRAMES: usize = 64;
pub const MIN_GOBO_SIDE: u32 = 16;
pub const MAX_GOBO_SIDE: u32 = 256;
pub const DEFAULT_SPOT_RADIUS: f64 = 10000.0;
pub const MAX_SHADOW_SPOTS: usize = 6;
pub const POINT_LIGHT_SIZE: usize = 64;
pub const SPOT_LIGHT_SIZE: usize = 192;
pub const LIGHT_BYTES_SIZE: usize =
    48 + MAX_LIGHTS * POINT_LIGHT_SIZE + MAX_SPOTS * SPOT_LIGHT_SIZE;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointLight {
    pub location: Vec3,
    pub color: [f32; 3],
    pub intensity: f32,
    pub attenuation_radius: f64,
    pub falloff_pow: f32,
    pub specular_color: Option<[f32; 3]>,
    pub cast_specular: bool,
    pub affected_by_ssao: bool,
    pub kept_in: Option<LampBox>,
}

fn reach_of(radius: f64, intensity: f32) -> f32 {
    if intensity > 0.0 { radius as f32 } else { 0.0 }
}

fn specular_of(color: [f32; 3], specular_color: Option<[f32; 3]>, cast_specular: bool) -> [f32; 3] {
    match (cast_specular, specular_color) {
        (false, _) => [0.0; 3],
        (true, Some(specular)) => specular,
        (true, None) => color,
    }
}

fn check_specular_color(kind: &str, specular_color: Option<[f32; 3]>) -> Result<(), String> {
    match specular_color {
        Some(c) if c.iter().any(|v| !v.is_finite() || *v < 0.0) => Err(format!(
            "{kind} specular_color must be finite and at least 0"
        )),
        _ => Ok(()),
    }
}

impl PointLight {
    pub fn specular(&self) -> [f32; 3] {
        specular_of(self.color, self.specular_color, self.cast_specular)
    }

    fn check(&self) -> Result<(), String> {
        let numbers = self
            .location
            .iter()
            .copied()
            .chain(self.color.map(f64::from))
            .chain([
                f64::from(self.intensity),
                self.attenuation_radius,
                f64::from(self.falloff_pow),
            ]);
        if numbers.into_iter().any(|v| !v.is_finite()) {
            return Err("point light values must be finite".to_string());
        }
        if self.attenuation_radius <= 0.0 || self.intensity < 0.0 {
            return Err(
                "point light attenuation_radius must be above 0 and intensity at least 0"
                    .to_string(),
            );
        }
        if self.falloff_pow <= 0.0 {
            return Err("point light falloff_pow must be above 0".to_string());
        }
        check_specular_color("point light", self.specular_color)?;
        self.kept_in.map_or(Ok(()), |lamp_box| lamp_box.check())
    }

    pub fn falloff(&self, distance: f64) -> f64 {
        light::distance_falloff(
            distance,
            self.attenuation_radius,
            f64::from(self.falloff_pow),
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GoboRef {
    pub name: String,
    pub anim: GoboAnim,
    pub frame_ticks: u32,
    pub start_tick: u64,
}

impl GoboRef {
    pub fn still(name: &str) -> Self {
        GoboRef {
            name: name.to_string(),
            anim: GoboAnim::None,
            frame_ticks: 1,
            start_tick: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpotLight {
    pub location: Vec3,
    pub rotation: Rotator,
    pub color: [f32; 3],
    pub intensity: f32,
    pub attenuation_radius: f64,
    pub falloff_pow: f32,
    pub near_soft: f32,
    pub fov: f64,
    pub aspect: f64,
    pub near_plane: f64,
    pub spot_falloff_pow: f32,
    pub shape: SpotShape,
    pub gobo: Option<GoboRef>,
    pub cast_shadows: bool,
    pub shadow_resolution: ShadowResolution,
    pub shadow_bias_mul: f32,
    pub shadow_slope_bias_mul: f32,
    pub shadow_fade: f32,
    pub specular_color: Option<[f32; 3]>,
    pub cast_specular: bool,
    pub affected_by_ssao: bool,
    pub haze: f32,
    pub shade: f32,
    pub shade_keeps: f32,
    pub kept_in: Option<LampBox>,
}

impl SpotLight {
    pub fn new(location: Vec3, rotation: Rotator) -> Self {
        SpotLight {
            location,
            rotation,
            color: [1.0; 3],
            intensity: 1.0,
            attenuation_radius: DEFAULT_SPOT_RADIUS,
            falloff_pow: light::DEFAULT_FALLOFF_POW as f32,
            near_soft: 0.0,
            fov: light::DEFAULT_SPOT_FOV,
            aspect: light::DEFAULT_SPOT_ASPECT,
            near_plane: light::DEFAULT_SPOT_NEAR_PLANE,
            spot_falloff_pow: light::DEFAULT_SPOT_FALLOFF_POW as f32,
            shape: SpotShape::default(),
            gobo: None,
            cast_shadows: false,
            shadow_resolution: ShadowResolution::default(),
            shadow_bias_mul: 1.0,
            shadow_slope_bias_mul: 1.0,
            shadow_fade: 1.0,
            specular_color: None,
            cast_specular: true,
            affected_by_ssao: false,
            haze: 0.0,
            shade: 0.0,
            shade_keeps: 0.0,
            kept_in: None,
        }
    }

    pub fn specular(&self) -> [f32; 3] {
        specular_of(self.color, self.specular_color, self.cast_specular)
    }

    pub fn shadow_raster_bias(&self) -> RasterBias {
        RasterBias::new(self.shadow_bias_mul, self.shadow_slope_bias_mul)
    }

    pub fn shadow_projection(&self) -> Mat4 {
        light::spot_shadow_projection(
            self.location,
            self.rotation,
            self.fov,
            self.aspect,
            self.near_plane,
            self.attenuation_radius,
        )
    }

    pub fn shadow_texel_slope(&self) -> f64 {
        light::shadow_texel_slope(self.fov, self.aspect, self.shadow_resolution.side())
    }

    pub fn view_projection(&self) -> Mat4 {
        light::spot_view_projection(
            self.location,
            self.rotation,
            self.fov,
            self.aspect,
            self.near_plane,
        )
    }

    fn check(&self) -> Result<(), String> {
        let numbers = self
            .location
            .iter()
            .copied()
            .chain([self.rotation.pitch, self.rotation.yaw, self.rotation.roll])
            .chain(self.color.map(f64::from))
            .chain([f64::from(self.intensity)]);
        if numbers.into_iter().any(|v| !v.is_finite()) {
            return Err("spot light values must be finite".to_string());
        }
        if self.intensity < 0.0 {
            return Err("spot light intensity must be at least 0".to_string());
        }
        let fov_range = light::MIN_SPOT_FOV..=light::MAX_SPOT_FOV;
        if !(self.fov.is_finite() && fov_range.contains(&self.fov)) {
            return Err(format!(
                "spot light fov must be from {} to {} degrees",
                light::MIN_SPOT_FOV,
                light::MAX_SPOT_FOV
            ));
        }
        for (name, value) in [
            ("attenuation_radius", self.attenuation_radius),
            ("falloff_pow", f64::from(self.falloff_pow)),
            ("aspect", self.aspect),
            ("near_plane", self.near_plane),
            ("spot_falloff_pow", f64::from(self.spot_falloff_pow)),
        ] {
            if !(value.is_finite() && value > 0.0) {
                return Err(format!("spot light {name} must be a finite number above 0"));
            }
        }
        for (name, value) in [
            ("shadow_bias_mul", self.shadow_bias_mul),
            ("shadow_slope_bias_mul", self.shadow_slope_bias_mul),
        ] {
            if !(value.is_finite() && value >= 0.0) {
                return Err(format!("spot light {name} must be finite and at least 0"));
            }
        }
        if self.cast_shadows && self.near_plane >= self.attenuation_radius {
            return Err(
                "a shadow-casting spot light needs near_plane below attenuation_radius".to_string(),
            );
        }
        if !(self.shadow_fade.is_finite() && (0.0..=1.0).contains(&self.shadow_fade)) {
            return Err("spot light shadow_fade must be from 0 to 1".to_string());
        }
        if !(self.near_soft.is_finite() && self.near_soft >= 0.0) {
            return Err("spot light near_soft must be finite and at least 0".to_string());
        }
        if !(self.haze.is_finite() && self.haze >= 0.0) {
            return Err("spot light haze must be finite and at least 0".to_string());
        }
        if !(self.shade.is_finite() && (0.0..=1.0).contains(&self.shade)) {
            return Err("spot light shade must be from 0 to 1".to_string());
        }
        if !(self.shade_keeps.is_finite() && (0.0..=1.0).contains(&self.shade_keeps)) {
            return Err("spot light shade_keeps must be from 0 to 1".to_string());
        }
        check_specular_color("spot light", self.specular_color)?;
        self.kept_in.map_or(Ok(()), |lamp_box| lamp_box.check())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShadowLayers {
    pub side: u32,
    pub sides: [u32; MAX_SHADOW_SPOTS],
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoboLayers<'a> {
    pub width: u32,
    pub height: u32,
    pub frames: Vec<&'a Image>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeshInstance {
    pub mesh: Arc<Mesh>,
    pub location: Vec3,
    pub rotation: Rotator,
    pub scale: f64,
    pub color: Option<[f32; 4]>,
    pub hides: Option<[Vec3; 2]>,
    pub marks: Option<Arc<Marks>>,
    pub drawn_in: DrawnIn,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DrawnIn {
    #[default]
    Both,
    Picture,
    Shadows,
}

impl DrawnIn {
    pub fn picture(self) -> bool {
        self != DrawnIn::Shadows
    }

    pub fn shadows(self) -> bool {
        self != DrawnIn::Picture
    }
}

impl MeshInstance {
    pub fn new(mesh: Arc<Mesh>, location: Vec3) -> Self {
        MeshInstance {
            mesh,
            location,
            rotation: Rotator::default(),
            scale: 1.0,
            color: None,
            hides: None,
            marks: None,
            drawn_in: Default::default(),
        }
    }

    pub fn model(&self) -> Mat4 {
        self.model_with(|degrees| degrees.to_radians().sin_cos())
    }

    pub(crate) fn model_with(&self, sin_cos: impl Fn(f64) -> (f64, f64)) -> Mat4 {
        let [forward, right, up] = self.rotation.axes_with(sin_cos);
        let s = self.scale;
        Mat4::from_rows([
            [forward[0] * s, right[0] * s, up[0] * s, self.location[0]],
            [forward[1] * s, right[1] * s, up[1] * s, self.location[1]],
            [forward[2] * s, right[2] * s, up[2] * s, self.location[2]],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }

    pub(crate) fn corners(&self) -> Vec<[f64; 4]> {
        let Some((low, high)) = self.mesh.bounds() else {
            return Vec::new();
        };
        let model = self.model();
        (0..8)
            .map(|bits| {
                let pick = |axis: usize| {
                    f64::from(if bits & (1 << axis) == 0 {
                        low[axis]
                    } else {
                        high[axis]
                    })
                };
                model.apply([pick(0), pick(1), pick(2), 1.0])
            })
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scene3 {
    pub background: Color,
    pub ambient: [f32; 3],
    pub exposure: f32,
    pub white_point: f32,
    pub instances: Vec<MeshInstance>,
    pub lights: Vec<PointLight>,
    pub spots: Vec<SpotLight>,
    pub textures: BTreeMap<String, Arc<Image>>,
    pub gobos: BTreeMap<String, Vec<Arc<Image>>>,
    pub materials: BTreeMap<String, Material>,
    pub sampling: Sampling,
    pub fog: Fog,
    pub fog_areas: Vec<FogArea>,
    pub indirect: Indirect,
    pub ssao: Ssao,
    pub post: Post,
    pub effects: Effects,
    pub tick: u64,
    pub camera: PerspectiveCamera,
    pub lamp_boxes_ahead: bool,
    pub levels_ahead: Vec<Needs>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Batch {
    pub material: String,
    pub vertices: Vec<u8>,
    pub bump: Option<Bump>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bump {
    pub normal_map: Arc<Image>,
    pub tangents: Vec<u8>,
}

impl Batch {
    pub fn vertex_count(&self) -> u32 {
        (self.vertices.len() as u64 / VERTEX_SIZE) as u32
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Chunk {
    pub instance: usize,
    pub primitive: usize,
}

pub(crate) struct Group<'a> {
    pub material: &'a str,
    pub normal_map: Option<&'a Arc<Image>>,
    pub chunks: Vec<Chunk>,
}

pub(crate) fn edge_indices(indices: &[u32]) -> Vec<u32> {
    let mut edges = std::collections::BTreeSet::new();
    for triangle in indices.chunks(3) {
        for (a, b) in [
            (triangle[0], triangle[1]),
            (triangle[1], triangle[2]),
            (triangle[2], triangle[0]),
        ] {
            edges.insert((a.min(b), a.max(b)));
        }
    }
    edges.into_iter().flat_map(|(a, b)| [a, b]).collect()
}

fn tangent_bytes(
    instance: &MeshInstance,
    rows: &[[f64; 4]; 4],
    [x, y, z, hand]: [f32; 4],
    strength: f32,
) -> [u8; TANGENT_SIZE as usize] {
    let size = instance.scale.abs();
    let fit = if size > 0.0 {
        f64::from(strength) / size
    } else {
        0.0
    };
    let [x, y, z] = [x, y, z].map(f64::from);
    let turned = [0, 1, 2]
        .map(|row| ((rows[row][0] * x + rows[row][1] * y + rows[row][2] * z) * fit) as f32);
    let hand = if instance.scale < 0.0 { -hand } else { hand };
    let mut bytes = [0; TANGENT_SIZE as usize];
    for (slot, value) in bytes
        .chunks_exact_mut(4)
        .zip([turned[0], turned[1], turned[2], hand])
    {
        slot.copy_from_slice(&value.to_le_bytes());
    }
    bytes
}

impl Scene3 {
    pub fn new(camera: PerspectiveCamera) -> Self {
        Scene3 {
            background: [0, 0, 0, 255],
            ambient: [0.0; 3],
            exposure: 1.0,
            white_point: crate::tone::DEFAULT_WHITE_POINT as f32,
            instances: Vec::new(),
            lights: Vec::new(),
            spots: Vec::new(),
            textures: BTreeMap::new(),
            gobos: BTreeMap::new(),
            materials: BTreeMap::new(),
            sampling: Sampling::default(),
            fog: Fog::default(),
            fog_areas: Vec::new(),
            indirect: Indirect::default(),
            ssao: Default::default(),
            post: Post::default(),
            effects: Effects::default(),
            tick: 0,
            camera,
            lamp_boxes_ahead: false,
            levels_ahead: Vec::new(),
        }
    }

    pub fn gobo_layers(&self) -> Result<GoboLayers<'_>, String> {
        let side_ok =
            |side: u32| side.is_power_of_two() && (MIN_GOBO_SIDE..=MAX_GOBO_SIDE).contains(&side);
        let mut size: Option<(u32, u32)> = None;
        let mut frames = Vec::new();
        for (name, images) in &self.gobos {
            if images.is_empty() {
                return Err(format!("gobo {name:?} has no frames"));
            }
            for image in images {
                let this = (image.width, image.height);
                if !side_ok(this.0) || !side_ok(this.1) {
                    return Err(format!(
                        "gobo {name:?} is {}x{}; each side must be a power of two from {MIN_GOBO_SIDE} to {MAX_GOBO_SIDE}",
                        this.0, this.1
                    ));
                }
                let first = *size.get_or_insert(this);
                if first != this {
                    return Err(format!(
                        "gobo {name:?} is {}x{}; every gobo frame must be {}x{} like the first",
                        this.0, this.1, first.0, first.1
                    ));
                }
                frames.push(image.as_ref());
            }
        }
        if frames.len() > MAX_GOBO_FRAMES {
            return Err(format!(
                "{} gobo frames; at most {MAX_GOBO_FRAMES} per frame",
                frames.len()
            ));
        }
        let (width, height) = size.unwrap_or((0, 0));
        Ok(GoboLayers {
            width,
            height,
            frames,
        })
    }

    pub fn gobo_layer(&self, gobo: &GoboRef) -> Result<usize, String> {
        let mut first = 0;
        for (name, images) in &self.gobos {
            if *name == gobo.name {
                let frame = light::gobo_frame(
                    gobo.anim,
                    images.len(),
                    gobo.frame_ticks,
                    gobo.start_tick,
                    self.tick,
                );
                return Ok(first + frame);
            }
            first += images.len();
        }
        Err(format!("no gobo named {:?}", gobo.name))
    }

    pub fn material(&self, name: &str) -> Material {
        self.materials.get(name).copied().unwrap_or_default()
    }

    pub fn shadow_layers(&self) -> Result<ShadowLayers, String> {
        let casting: Vec<&SpotLight> = self.spots.iter().filter(|s| s.cast_shadows).collect();
        if casting.len() > MAX_SHADOW_SPOTS {
            return Err(format!(
                "{} shadow-casting spot lights; at most {MAX_SHADOW_SPOTS} per frame",
                casting.len()
            ));
        }
        let mut sides = [0; MAX_SHADOW_SPOTS];
        for (slot, spot) in sides.iter_mut().zip(&casting) {
            *slot = spot.shadow_resolution.side();
        }
        Ok(ShadowLayers {
            side: sides.iter().copied().max().unwrap_or(0),
            sides,
            count: casting.len(),
        })
    }

    pub(crate) fn check_lights(&self) -> Result<(), String> {
        for light in &self.lights {
            light.check()?;
        }
        for spot in &self.spots {
            spot.check()?;
        }
        Ok(())
    }

    pub fn check(&self, display: &Display) -> Result<(), String> {
        self.check_settings(display)?;
        self.check_what_is_lit().map(drop)
    }

    pub(crate) fn check_settings(&self, display: &Display) -> Result<(), String> {
        tone::check_positive("exposure", f64::from(self.exposure))?;
        tone::check_positive("white_point", f64::from(self.white_point))?;
        display.check()?;
        self.sampling.check()?;
        self.fog.check()?;
        check_fog_areas(&self.fog_areas)?;
        self.indirect.check()?;
        self.ssao.check()?;
        self.post.check()
    }

    pub(crate) fn check_how_many_lights(&self) -> Result<(), String> {
        if self.lights.len() > MAX_LIGHTS {
            return Err(format!(
                "{} point lights; at most {MAX_LIGHTS} per frame",
                self.lights.len()
            ));
        }
        if self.spots.len() > MAX_SPOTS {
            return Err(format!(
                "{} spot lights; at most {MAX_SPOTS} per frame",
                self.spots.len()
            ));
        }
        Ok(())
    }

    fn check_what_is_lit(&self) -> Result<Vec<f32>, String> {
        self.check_how_many_lights()?;
        self.check_lights()?;
        for (name, material) in &self.materials {
            material.check(name)?;
        }
        self.gobo_layers()?;
        let mut layers = Vec::with_capacity(self.spots.len());
        for spot in &self.spots {
            layers.push(match &spot.gobo {
                Some(gobo) => self.gobo_layer(gobo)? as f32,
                None => -1.0,
            });
        }
        self.shadow_layers()?;
        Ok(layers)
    }

    pub fn light_bytes(
        &self,
        camera: &PerspectiveCamera,
        quality: ShadowQuality,
    ) -> Result<Vec<u8>, String> {
        let layers = self.check_what_is_lit()?;
        let mut bytes = Vec::with_capacity(LIGHT_BYTES_SIZE);
        let eye = camera.location.map(|v| v as f32);
        for value in eye.into_iter().chain([quality.offset_texels() as f32]) {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for value in self.ambient.into_iter().chain([0.0]) {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let counts = [
            self.lights.len() as u32,
            self.spots.len() as u32,
            quality.kernel() as u32,
            0,
        ];
        for value in counts {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let mut put = |values: &[f32]| {
            for value in values {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        };
        for index in 0..MAX_LIGHTS {
            match self.lights.get(index) {
                Some(light) => {
                    let specular = light.specular();
                    put(&[
                        light.location[0] as f32,
                        light.location[1] as f32,
                        light.location[2] as f32,
                        reach_of(light.attenuation_radius, light.intensity),
                        light.color[0],
                        light.color[1],
                        light.color[2],
                        light.intensity,
                        light.falloff_pow,
                        f32::from(u8::from(light.affected_by_ssao)),
                        0.0,
                        0.0,
                        specular[0],
                        specular[1],
                        specular[2],
                        0.0,
                    ]);
                }
                None => put(&[0.0; POINT_LIGHT_SIZE / 4]),
            }
        }
        let mut shadow_layer = 0.0;
        for index in 0..MAX_SPOTS {
            match self.spots.get(index).zip(layers.get(index)) {
                Some((spot, layer)) => {
                    let specular = spot.specular();
                    let shadow = if spot.cast_shadows {
                        shadow_layer += 1.0;
                        shadow_layer - 1.0
                    } else {
                        -1.0
                    };
                    let forward = spot.rotation.axes()[0];
                    let cos_half = (spot.fov.to_radians() / 2.0).cos();
                    put(&spot.view_projection().column_major_f32());
                    put(&[
                        spot.location[0] as f32,
                        spot.location[1] as f32,
                        spot.location[2] as f32,
                        reach_of(spot.attenuation_radius, spot.intensity),
                        spot.color[0],
                        spot.color[1],
                        spot.color[2],
                        spot.intensity,
                        forward[0] as f32,
                        forward[1] as f32,
                        forward[2] as f32,
                        cos_half as f32,
                        spot.falloff_pow,
                        spot.spot_falloff_pow,
                        *layer,
                        spot.near_plane as f32,
                        specular[0],
                        specular[1],
                        specular[2],
                        f32::from(u8::from(spot.affected_by_ssao)),
                        shadow,
                        spot.shadow_resolution.side() as f32,
                        spot.shadow_texel_slope() as f32,
                        spot.attenuation_radius as f32,
                        f32::from(u8::from(spot.shape == SpotShape::Square)),
                        spot.shadow_fade,
                        spot.shade,
                        spot.shade_keeps,
                        spot.near_soft,
                        0.0,
                        0.0,
                        0.0,
                    ]);
                }
                None => put(&[0.0; SPOT_LIGHT_SIZE / 4]),
            }
        }
        Ok(bytes)
    }

    pub fn triangles(&self) -> Vec<Batch> {
        self.batches(false)
    }

    pub fn lines(&self) -> Vec<Batch> {
        self.batches(true)
    }

    pub fn off_screen(&self, camera: &PerspectiveCamera, width: u32, height: u32) -> usize {
        let view_projection = camera.view_projection(width, height);
        self.instances
            .iter()
            .filter(|instance| {
                let clips: Vec<[f64; 4]> = instance
                    .corners()
                    .into_iter()
                    .map(|corner| view_projection.apply(corner))
                    .collect();
                let all = |outside: fn(&[f64; 4]) -> bool| clips.iter().all(outside);
                clips.is_empty()
                    || all(|c| c[0] > c[3])
                    || all(|c| c[0] < -c[3])
                    || all(|c| c[1] > c[3])
                    || all(|c| c[1] < -c[3])
                    || all(|c| c[2] > c[3])
            })
            .count()
    }

    pub(crate) fn groups(&self) -> Vec<Group<'_>> {
        let mut normal_maps: Vec<&Arc<Image>> = Vec::new();
        let mut grouped: BTreeMap<(&str, usize), Vec<Chunk>> = BTreeMap::new();
        for (instance, placed) in self.instances.iter().enumerate() {
            for (primitive, part) in placed.mesh.primitives.iter().enumerate() {
                let slot = part.normal_map.as_ref().map_or(0, |map| {
                    let known = normal_maps.iter().position(|image| **image == map.image);
                    1 + known.unwrap_or_else(|| {
                        normal_maps.push(&map.image);
                        normal_maps.len() - 1
                    })
                });
                grouped
                    .entry((&part.material, slot))
                    .or_default()
                    .push(Chunk {
                        instance,
                        primitive,
                    });
            }
        }
        grouped
            .into_iter()
            .map(|((material, slot), chunks)| Group {
                material,
                normal_map: slot.checked_sub(1).map(|at| normal_maps[at]),
                chunks,
            })
            .collect()
    }

    pub(crate) fn bake(
        &self,
        chunk: Chunk,
        lines: bool,
        bytes: &mut Vec<u8>,
        tangents: &mut Vec<u8>,
    ) {
        let instance = &self.instances[chunk.instance];
        let primitive = &instance.mesh.primitives[chunk.primitive];
        let model = instance.model();
        let rows = model.rows();
        let turn = |v: [f64; 3]| {
            let turned = [0, 1, 2]
                .map(|row| rows[row][0] * v[0] + rows[row][1] * v[1] + rows[row][2] * v[2]);
            let length = turned.iter().map(|v| v * v).sum::<f64>().sqrt();
            turned.map(|v| if length > 0.0 { v / length } else { v })
        };
        let color = instance.color.unwrap_or(primitive.base_color);
        let edges;
        let indices: &[u32] = if lines {
            edges = edge_indices(&primitive.indices);
            &edges
        } else {
            &primitive.indices
        };
        for &index in indices {
            let index = index as usize;
            let p = primitive.positions[index].map(f64::from);
            let n = primitive.normals[index].map(f64::from);
            let world = model.apply([p[0], p[1], p[2], 1.0]);
            for value in [world[0], world[1], world[2]]
                .into_iter()
                .chain(turn(n))
                .map(|v| v as f32)
                .chain(primitive.uvs[index])
                .chain(color)
            {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            if let Some(map) = &primitive.normal_map {
                tangents.extend_from_slice(&tangent_bytes(
                    instance,
                    &rows,
                    map.tangents[index],
                    map.scale,
                ));
            }
        }
    }

    fn batches(&self, lines: bool) -> Vec<Batch> {
        self.groups()
            .into_iter()
            .filter_map(|group| {
                let mut vertices = Vec::new();
                let mut tangents = Vec::new();
                for chunk in group.chunks {
                    self.bake(chunk, lines, &mut vertices, &mut tangents);
                }
                (!vertices.is_empty()).then(|| Batch {
                    material: group.material.to_string(),
                    vertices,
                    bump: group.normal_map.map(|normal_map| Bump {
                        normal_map: normal_map.clone(),
                        tangents,
                    }),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{NormalMap, Primitive};

    fn quad_mesh(material: &str) -> Arc<Mesh> {
        Arc::new(Mesh {
            name: "quad".to_string(),
            primitives: vec![Primitive {
                material: material.to_string(),
                base_color: [0.5, 0.25, 1.0, 1.0],
                positions: vec![
                    [0.0, 0.0, 0.0],
                    [0.0, 10.0, 0.0],
                    [0.0, 10.0, 10.0],
                    [0.0, 0.0, 10.0],
                ],
                normals: vec![[-1.0, 0.0, 0.0]; 4],
                uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                indices: vec![0, 1, 2, 0, 2, 3],
                colors: Vec::new(),
                normal_map: None,
            }],
        })
    }

    fn scene(instances: Vec<MeshInstance>) -> Scene3 {
        Scene3 {
            background: [0, 0, 0, 255],
            ambient: [0.0; 3],
            exposure: 1.0,
            white_point: 11.2,
            instances,
            lights: Vec::new(),
            spots: Vec::new(),
            textures: BTreeMap::new(),
            gobos: BTreeMap::new(),
            materials: BTreeMap::new(),
            sampling: Sampling::default(),
            fog: Default::default(),
            fog_areas: Vec::new(),
            indirect: Default::default(),
            ssao: Default::default(),
            post: Default::default(),
            effects: Default::default(),
            tick: 0,
            camera: PerspectiveCamera::new([0.0, 0.0, 0.0], Rotator::default(), 90.0).unwrap(),
            lamp_boxes_ahead: false,
            levels_ahead: Vec::new(),
        }
    }

    fn packed(scene: &Scene3) -> Result<Vec<u8>, String> {
        scene.light_bytes(&scene.camera, ShadowQuality::default())
    }

    fn floats(bytes: &[u8]) -> Vec<f32> {
        bytes
            .chunks(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    }

    #[test]
    fn model_places_scales_and_turns_the_mesh() {
        let mut instance = MeshInstance::new(quad_mesh("a"), [100.0, 0.0, 5.0]);
        instance.scale = 2.0;
        instance.rotation = Rotator::new(0.0, 90.0, 0.0);
        let moved = instance.model().apply([10.0, 0.0, 1.0, 1.0]);
        assert!((moved[0] - 100.0).abs() < 1e-9);
        assert!((moved[1] - 20.0).abs() < 1e-9);
        assert!((moved[2] - 7.0).abs() < 1e-9);
    }

    #[test]
    fn triangles_carry_world_position_normal_uv_and_colour() {
        let mut instance = MeshInstance::new(quad_mesh("a"), [100.0, 0.0, 0.0]);
        instance.color = Some([1.0, 0.0, 0.0, 1.0]);
        let batches = scene(vec![instance]).triangles();
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].vertex_count(), 6);
        let first = floats(&batches[0].vertices[..VERTEX_SIZE as usize]);
        assert_eq!(
            first,
            [
                100.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0
            ]
        );
    }

    #[test]
    fn equal_normal_maps_share_a_batch_apart_from_unmapped_surfaces() {
        let mapped = || {
            let mut mesh = Mesh::clone(&quad_mesh("stone"));
            let primitive = &mut mesh.primitives[0];
            primitive.normal_map = Some(NormalMap {
                image: gobo(2, 2),
                scale: 0.5,
                tangents: crate::mesh::vertex_tangents(
                    &primitive.positions,
                    &primitive.normals,
                    &primitive.uvs,
                    &primitive.indices,
                ),
            });
            Arc::new(mesh)
        };
        let plain = scene(vec![MeshInstance::new(quad_mesh("stone"), [1.0, 0.0, 0.0])]);
        let mixed = scene(vec![
            MeshInstance::new(mapped(), [2.0, 0.0, 0.0]),
            MeshInstance::new(quad_mesh("stone"), [1.0, 0.0, 0.0]),
            MeshInstance::new(mapped(), [3.0, 0.0, 0.0]),
        ])
        .triangles();
        assert_eq!(mixed.len(), 2);
        assert_eq!(mixed[0], plain.triangles()[0]);
        assert_eq!(mixed[1].vertex_count(), 12);
        let bump = mixed[1].bump.as_ref().unwrap();
        assert_eq!(bump.tangents.len() as u64, 12 * TANGENT_SIZE);
        assert_eq!(
            floats(&bump.tangents[..TANGENT_SIZE as usize]),
            [0.0, 0.5, 0.0, 1.0]
        );
    }

    #[test]
    fn batches_group_by_material_in_name_order() {
        let batches = scene(vec![
            MeshInstance::new(quad_mesh("stone"), [100.0, 0.0, 0.0]),
            MeshInstance::new(quad_mesh("dirt"), [200.0, 0.0, 0.0]),
            MeshInstance::new(quad_mesh("stone"), [300.0, 0.0, 0.0]),
        ])
        .triangles();
        let names: Vec<(&str, u32)> = batches
            .iter()
            .map(|b| (b.material.as_str(), b.vertex_count()))
            .collect();
        assert_eq!(names, [("dirt", 6), ("stone", 12)]);
    }

    fn light(distance_radius: f64) -> PointLight {
        PointLight {
            location: [0.0; 3],
            color: [1.0; 3],
            intensity: 1.0,
            attenuation_radius: distance_radius,
            falloff_pow: 1.0,
            specular_color: None,
            cast_specular: true,
            affected_by_ssao: false,
            kept_in: None,
        }
    }

    fn gobo(width: u32, height: u32) -> Arc<Image> {
        Arc::new(Image::new(width, height, vec![255; (width * height * 4) as usize]).unwrap())
    }

    fn spot() -> SpotLight {
        SpotLight::new([0.0; 3], Rotator::default())
    }

    #[test]
    fn falloff_follows_hpl3_in_centimetres() {
        let mut lamp = light(1000.0);
        assert_eq!(lamp.falloff(0.0), 1.0);
        assert!((lamp.falloff(250.0) - 0.75).abs() < 1e-12);
        assert!((lamp.falloff(500.0) - 0.5).abs() < 1e-12);
        assert_eq!(lamp.falloff(1000.0), 0.0);
        assert_eq!(lamp.falloff(2000.0), 0.0);
        lamp.falloff_pow = 2.0;
        assert!((lamp.falloff(500.0) - 0.25).abs() < 1e-12);
    }

    #[test]
    fn spot_defaults_follow_hpl3() {
        let spot = spot();
        assert_eq!(spot.fov, 60.0);
        assert_eq!(spot.aspect, 1.0);
        assert_eq!(spot.near_plane, 10.0);
        assert_eq!(spot.falloff_pow, 1.0);
        assert_eq!(spot.spot_falloff_pow, 1.0);
        assert_eq!(spot.attenuation_radius, 10000.0);
        assert_eq!(spot.gobo, None);
    }

    #[test]
    fn light_bytes_pack_ambient_counts_lights_and_spots() {
        let mut scene = scene(Vec::new());
        scene.ambient = [0.25, 0.5, 1.0];
        scene.lights.push(PointLight {
            location: [1.0, 2.0, 3.0],
            color: [1.0, 0.5, 0.0],
            intensity: 4.0,
            attenuation_radius: 500.0,
            falloff_pow: 2.0,
            specular_color: None,
            cast_specular: true,
            affected_by_ssao: false,
            kept_in: None,
        });
        let mut lamp = SpotLight::new([5.0, 6.0, 7.0], Rotator::new(-90.0, 0.0, 0.0));
        lamp.color = [0.0, 1.0, 0.5];
        lamp.intensity = 3.0;
        lamp.attenuation_radius = 800.0;
        lamp.fov = 90.0;
        lamp.spot_falloff_pow = 4.0;
        lamp.cast_shadows = true;
        lamp.shadow_resolution = ShadowResolution::Low;
        lamp.shadow_bias_mul = 2.0;
        lamp.shadow_slope_bias_mul = 0.5;
        lamp.specular_color = Some([0.25, 0.5, 0.75]);
        scene.spots.push(lamp.clone());
        scene.camera.location = [10.0, 20.0, 30.0];
        let bytes = scene
            .light_bytes(&scene.camera, ShadowQuality::High)
            .unwrap();
        assert_eq!(bytes.len(), LIGHT_BYTES_SIZE);
        assert_eq!(
            floats(&bytes[..16]),
            [10.0, 20.0, 30.0, ShadowQuality::High.offset_texels() as f32]
        );
        assert_eq!(floats(&bytes[16..32]), [0.25, 0.5, 1.0, 0.0]);
        assert_eq!(&bytes[32..36], &1u32.to_le_bytes());
        assert_eq!(&bytes[36..40], &1u32.to_le_bytes());
        assert_eq!(&bytes[40..44], &6u32.to_le_bytes());
        assert_eq!(
            floats(&bytes[48..112]),
            [
                1.0, 2.0, 3.0, 500.0, 1.0, 0.5, 0.0, 4.0, 2.0, 0.0, 0.0, 0.0, 1.0, 0.5, 0.0, 0.0
            ]
        );
        let spots = 48 + MAX_LIGHTS * POINT_LIGHT_SIZE;
        assert!(bytes[112..spots].iter().all(|&b| b == 0));
        assert_eq!(
            floats(&bytes[spots..spots + 64]),
            lamp.view_projection().column_major_f32()
        );
        let values = floats(&bytes[spots + 64..spots + SPOT_LIGHT_SIZE]);
        assert_eq!(values[..8], [5.0, 6.0, 7.0, 800.0, 0.0, 1.0, 0.5, 3.0]);
        assert!(values[8].abs() < 1e-6 && values[9].abs() < 1e-6);
        assert!((values[10] + 1.0).abs() < 1e-6);
        assert!((values[11] - 45f32.to_radians().cos()).abs() < 1e-6);
        assert_eq!(values[12..16], [1.0, 4.0, -1.0, 10.0]);
        assert_eq!(values[16..20], [0.25, 0.5, 0.75, 0.0]);
        assert_eq!(
            values[20..24],
            [0.0, 256.0, lamp.shadow_texel_slope() as f32, 800.0]
        );
        assert_eq!(values[24..28], [0.0, 1.0, 0.0, 0.0]);
        assert_eq!(values[28..], [0.0; 4]);
        assert!(bytes[spots + SPOT_LIGHT_SIZE..].iter().all(|&b| b == 0));
        scene.spots[0].shape = SpotShape::Square;
        scene.spots[0].shadow_fade = 0.25;
        scene.spots[0].shade = 0.125;
        scene.spots[0].near_soft = 100.0;
        let bytes = scene
            .light_bytes(&scene.camera, ShadowQuality::High)
            .unwrap();
        let values = floats(&bytes[spots + 64..spots + SPOT_LIGHT_SIZE]);
        assert_eq!(values[24..28], [1.0, 0.25, 0.125, 0.0]);
        assert_eq!(values[28..], [100.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn specular_colour_defaults_to_the_light_colour_and_turns_off() {
        let mut lamp = light(100.0);
        lamp.color = [1.0, 0.5, 0.25];
        assert_eq!(lamp.specular(), [1.0, 0.5, 0.25]);
        lamp.specular_color = Some([0.0, 1.0, 0.0]);
        assert_eq!(lamp.specular(), [0.0, 1.0, 0.0]);
        lamp.cast_specular = false;
        assert_eq!(lamp.specular(), [0.0; 3]);
        let mut cone = spot();
        assert_eq!(
            (cone.cast_shadows, cone.cast_specular, cone.specular()),
            (false, true, [1.0; 3])
        );
        assert_eq!(cone.shadow_resolution, ShadowResolution::High);
        assert_eq!(cone.shadow_raster_bias(), RasterBias::new(1.0, 1.0));
        cone.cast_specular = false;
        assert_eq!(cone.specular(), [0.0; 3]);
    }

    #[test]
    fn casting_spots_take_shadow_layers_in_order() {
        let mut scene = scene(Vec::new());
        let mut low = spot();
        low.cast_shadows = true;
        low.shadow_resolution = ShadowResolution::Low;
        let mut high = spot();
        high.cast_shadows = true;
        scene.spots = vec![low, spot(), high];
        let layers = scene.shadow_layers().unwrap();
        assert_eq!(
            (layers.side, layers.sides, layers.count),
            (1024, [256, 1024, 0, 0, 0, 0], 2)
        );
        let bytes = packed(&scene).unwrap();
        let shadow = |index: usize| {
            let at = 48 + MAX_LIGHTS * POINT_LIGHT_SIZE + index * SPOT_LIGHT_SIZE + 144;
            floats(&bytes[at..at + 4])[0]
        };
        assert_eq!([shadow(0), shadow(1), shadow(2)], [0.0, -1.0, 1.0]);
        let mut caster = spot();
        caster.cast_shadows = true;
        scene.spots = vec![caster.clone(); MAX_SHADOW_SPOTS];
        assert!(packed(&scene).is_ok());
        scene.spots.push(caster);
        assert!(packed(&scene).is_err());
        scene.spots = vec![spot(); MAX_SPOTS];
        assert_eq!(scene.shadow_layers().unwrap().count, 0);
    }

    #[test]
    fn materials_default_to_no_specular_and_pack_their_old_shine_first() {
        let mut scene = scene(Vec::new());
        assert_eq!(scene.material("stone"), Material::default());
        let gloss = Material {
            specular: [0.5, 0.25, 1.0],
            specular_power: 0.75,
            ..Material::MATTE
        };
        scene.materials.insert("stone".to_string(), gloss);
        assert_eq!(scene.material("stone"), gloss);
        assert_eq!(gloss.bytes().len(), MATERIAL_BYTES_SIZE);
        assert_eq!(floats(&gloss.bytes())[..4], [0.5, 0.25, 1.0, 0.75]);
        assert!(packed(&scene).is_ok());
    }

    #[test]
    fn light_bytes_reject_bad_materials_and_specular_colours() {
        let mut scene = scene(Vec::new());
        for bad in [
            Material {
                specular: [-0.1, 0.0, 0.0],
                specular_power: 0.5,
                ..Material::MATTE
            },
            Material {
                specular: [f32::NAN, 0.0, 0.0],
                specular_power: 0.5,
                ..Material::MATTE
            },
            Material {
                specular: [1.0; 3],
                specular_power: 1.5,
                ..Material::MATTE
            },
            Material {
                specular: [1.0; 3],
                specular_power: -0.1,
                ..Material::MATTE
            },
            Material {
                specular: [1.0; 3],
                specular_power: f32::NAN,
                ..Material::MATTE
            },
        ] {
            scene.materials = BTreeMap::from([("m".to_string(), bad)]);
            assert!(packed(&scene).is_err(), "{bad:?}");
        }
        for power in [0.0, 1.0] {
            scene.materials = BTreeMap::from([(
                "m".to_string(),
                Material {
                    specular: [1.0; 3],
                    specular_power: power,
                    ..Material::MATTE
                },
            )]);
            assert!(packed(&scene).is_ok(), "{power}");
        }
        scene.materials.clear();
        let mut lamp = light(100.0);
        lamp.specular_color = Some([f32::INFINITY, 0.0, 0.0]);
        scene.lights = vec![lamp];
        assert!(packed(&scene).is_err());
    }

    #[test]
    fn light_bytes_reject_too_many_or_bad_lights() {
        let mut scene = scene(Vec::new());
        scene.lights = vec![light(100.0); MAX_LIGHTS + 1];
        assert!(packed(&scene).is_err());
        scene.lights = vec![light(0.0)];
        assert!(packed(&scene).is_err());
        scene.lights = vec![light(f64::NAN)];
        assert!(packed(&scene).is_err());
        let mut flat = light(100.0);
        flat.falloff_pow = 0.0;
        scene.lights = vec![flat];
        assert!(packed(&scene).is_err());
        flat.falloff_pow = f32::INFINITY;
        scene.lights = vec![flat];
        assert!(packed(&scene).is_err());
    }

    #[test]
    fn light_bytes_reject_bad_spots() {
        let mut scene = scene(Vec::new());
        scene.spots = vec![spot(); MAX_SPOTS + 1];
        assert!(packed(&scene).is_err());
        let bad: [fn(&mut SpotLight); 21] = [
            |s| {
                s.cast_shadows = true;
                s.near_plane = s.attenuation_radius;
            },
            |s| s.shadow_bias_mul = -1.0,
            |s| s.shadow_bias_mul = f32::NAN,
            |s| s.shadow_slope_bias_mul = -0.5,
            |s| s.shadow_slope_bias_mul = f32::INFINITY,
            |s| s.specular_color = Some([0.0, -1.0, 0.0]),
            |s| s.fov = 0.5,
            |s| s.fov = 179.5,
            |s| s.fov = f64::NAN,
            |s| s.aspect = 0.0,
            |s| s.aspect = f64::INFINITY,
            |s| s.near_plane = -1.0,
            |s| s.attenuation_radius = 0.0,
            |s| s.falloff_pow = 0.0,
            |s| s.near_soft = -1.0,
            |s| s.near_soft = f32::NAN,
            |s| s.spot_falloff_pow = f32::NAN,
            |s| s.intensity = -1.0,
            |s| s.location[0] = f64::NAN,
            |s| s.rotation.yaw = f64::INFINITY,
            |s| s.gobo = Some(GoboRef::still("missing")),
        ];
        for (index, spoil) in bad.iter().enumerate() {
            let mut lamp = spot();
            spoil(&mut lamp);
            scene.spots = vec![lamp];
            assert!(packed(&scene).is_err(), "case {index}");
        }
        for fov in [1.0, 179.0] {
            let mut lamp = spot();
            lamp.fov = fov;
            scene.spots = vec![lamp];
            assert!(packed(&scene).is_ok(), "fov {fov}");
        }
    }

    #[test]
    fn gobo_layers_follow_name_order_and_the_tick() {
        let mut scene = scene(Vec::new());
        scene
            .gobos
            .insert("flicker".to_string(), vec![gobo(16, 16); 4]);
        scene.gobos.insert("bars".to_string(), vec![gobo(16, 16)]);
        let layers = scene.gobo_layers().unwrap();
        assert_eq!(
            (layers.width, layers.height, layers.frames.len()),
            (16, 16, 5)
        );
        let flicker = GoboRef {
            name: "flicker".to_string(),
            anim: GoboAnim::Loop,
            frame_ticks: 6,
            start_tick: 0,
        };
        assert_eq!(scene.gobo_layer(&GoboRef::still("bars")), Ok(0));
        assert_eq!(scene.gobo_layer(&flicker), Ok(1));
        scene.tick = 13;
        assert_eq!(scene.gobo_layer(&flicker), Ok(3));
        let mut lamp = spot();
        lamp.gobo = Some(flicker);
        scene.spots.push(lamp);
        let bytes = packed(&scene).unwrap();
        let at = 48 + MAX_LIGHTS * POINT_LIGHT_SIZE + 64 + 14 * 4;
        assert_eq!(floats(&bytes[at..at + 4]), [3.0]);
    }

    #[test]
    fn gobo_layers_reject_bad_sizes_counts_and_empty_gobos() {
        let mut scene = scene(Vec::new());
        assert_eq!(scene.gobo_layers().unwrap().frames.len(), 0);
        for (width, height) in [(8, 16), (16, 512), (24, 32)] {
            scene.gobos = BTreeMap::from([("g".to_string(), vec![gobo(width, height)])]);
            assert!(scene.gobo_layers().is_err(), "{width}x{height}");
        }
        scene.gobos = BTreeMap::from([("g".to_string(), vec![gobo(32, 16)])]);
        assert!(scene.gobo_layers().is_ok());
        scene.gobos = BTreeMap::from([
            ("a".to_string(), vec![gobo(16, 16)]),
            ("b".to_string(), vec![gobo(32, 32)]),
        ]);
        assert!(scene.gobo_layers().is_err());
        scene.gobos = BTreeMap::from([("g".to_string(), Vec::new())]);
        assert!(scene.gobo_layers().is_err());
        scene.gobos = BTreeMap::from([("g".to_string(), vec![gobo(16, 16); MAX_GOBO_FRAMES])]);
        assert!(scene.gobo_layers().is_ok());
        scene.gobos = BTreeMap::from([("g".to_string(), vec![gobo(16, 16); MAX_GOBO_FRAMES + 1])]);
        assert!(scene.gobo_layers().is_err());
        assert!(packed(&scene).is_err());
    }

    #[test]
    fn lines_list_each_edge_once() {
        let batches = scene(vec![MeshInstance::new(quad_mesh("a"), [100.0, 0.0, 0.0])]).lines();
        assert_eq!(batches[0].vertex_count(), 10);
    }

    #[test]
    fn counts_instances_outside_the_frustum() {
        let scene = scene(vec![
            MeshInstance::new(quad_mesh("a"), [100.0, -5.0, -5.0]),
            MeshInstance::new(quad_mesh("a"), [-100.0, 0.0, 0.0]),
            MeshInstance::new(quad_mesh("a"), [100.0, 500.0, 0.0]),
            MeshInstance::new(quad_mesh("a"), [5.0, -5.0, -5.0]),
        ]);
        assert_eq!(scene.off_screen(&scene.camera, 64, 64), 3);
    }
}
