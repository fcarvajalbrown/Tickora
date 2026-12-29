use std::sync::Arc;

use super::layers::{Layered, Numbers};
use crate::image::Image;
use crate::texture::Content;

#[derive(Clone, Copy, Default)]
pub(super) struct Pictures<'a> {
    pub albedo: Option<&'a Arc<Image>>,
    pub normal: Option<&'a Arc<Image>>,
    pub surface: Option<&'a Arc<Image>>,
    pub glow: Option<&'a Arc<Image>>,
    pub height: Option<&'a Arc<Image>>,
    pub cut_out: bool,
    pub layered: Option<Layered<'a>>,
    pub stain: bool,
}

pub(super) fn bumped_layout(device: &wgpu::Device, more: &[u32]) -> wgpu::BindGroupLayout {
    let mut entries = vec![
        super::texture_entry(0),
        wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
        super::texture_entry(2),
        super::texture_entry(3),
        super::texture_entry(4),
    ];
    entries.extend(more.iter().map(|at| super::texture_entry(*at)));
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora albedo and normal map"),
        entries: &entries,
    })
}

pub(super) type Places = (Vec<usize>, Option<Numbers>);

impl<'a> Pictures<'a> {
    pub(super) fn with_contents(&self) -> Vec<(Option<&'a Arc<Image>>, Content)> {
        if let Some(layered) = &self.layered {
            let own = [
                (self.albedo, Content::Colour),
                (self.surface, Content::Data),
                (self.glow, Content::Normal),
            ];
            return match self.stain {
                true => own
                    .into_iter()
                    .chain(layered.without_colours())
                    .chain(layered.raised())
                    .collect(),
                false => layered.with_contents().chain(layered.raised()).collect(),
            };
        }
        let colour = match self.cut_out {
            true => Content::CutOut,
            false => Content::Colour,
        };
        let last = match self.stain {
            true => Content::Normal,
            false => Content::Colour,
        };
        let mut all = vec![
            (self.albedo, colour),
            (self.normal, Content::Normal),
            (self.surface, Content::Data),
            (self.glow, last),
        ];
        all.extend(self.height.map(|height| (Some(height), Content::Height)));
        all
    }

    pub(super) fn is_raised(&self) -> bool {
        self.height.is_some()
            || self
                .layered
                .is_some_and(|layered| layered.heights.is_some())
    }

    pub(super) fn is_empty(&self) -> bool {
        self.layered.is_none()
            && self
                .with_contents()
                .iter()
                .all(|(image, _)| image.is_none())
    }

    pub(super) fn places(&self) -> Places {
        let places = self
            .with_contents()
            .into_iter()
            .map(|(image, _)| image.map_or(0, |image| Arc::as_ptr(image) as usize));
        (
            places.collect(),
            self.layered.map(|layered| layered.numbers),
        )
    }
}

pub(super) const SURFACE_FUNCTIONS: &str = "
const LEAST_ROUGH: f32 = 0.089;
const MOST_SPREAD: f32 = 0.18;
const MOST_LIGHT: f32 = 60000.0;
const LAMP_IMAGE_CORE: f32 = 0.00006;
const LAMP_IMAGE_EDGE: f32 = 0.00013;
const LAMP_IMAGE_LIGHT: f32 = 60.0;
const LAMP_IMAGE_GLARE: f32 = 0.025;

struct Shade {
    f0: vec3<f32>,
    alpha_squared: f32,
    facing: f32,
    matte: vec3<f32>,
    mirror: vec3<f32>,
    corners: f32,
}

fn mirror_share(f0: vec3<f32>, rough: f32, facing: f32) -> vec3<f32> {
    let r = rough * vec4<f32>(-1.0, -0.0275, -0.572, 0.022) + vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let a004 = min(r.x * r.x, exp2(-9.28 * facing)) * r.x + r.y;
    let share = vec2<f32>(-1.04, 1.04) * a004 + r.zw;
    return saturate(f0 * share.x + share.y);
}

fn normal_spread(normal: vec3<f32>) -> f32 {
    let across = dpdx(normal);
    let down = dpdy(normal);
    return min(0.5 * (dot(across, across) + dot(down, down)), MOST_SPREAD);
}

fn shade_of(
    surface: vec4<f32>,
    data: vec4<f32>,
    colour: vec3<f32>,
    normal: vec3<f32>,
    to_camera: vec3<f32>,
    spread: f32,
) -> Shade {
    var shade: Shade;
    let metal = saturate(surface.x * data.b);
    let rough = clamp(surface.y * data.g, LEAST_ROUGH, 1.0);
    let alpha = rough * rough;
    shade.alpha_squared = min(alpha * alpha + spread, 1.0);
    shade.facing = max(abs(dot(normal, to_camera)), 0.0001);
    shade.f0 = mix(vec3<f32>(surface.z), colour, metal);
    shade.mirror = mirror_share(shade.f0, rough, shade.facing);
    shade.matte = colour * (1.0 - metal) * (1.0 - shade.mirror);
    shade.corners = mix(1.0, data.r, surface.w);
    return shade;
}

fn highlight(shade: Shade, normal: vec3<f32>, direction: vec3<f32>, to_camera: vec3<f32>) -> vec3<f32> {
    let n_l = dot(normal, direction);
    if n_l <= 0.0 {
        return vec3<f32>(0.0);
    }
    let half = normalize(direction + to_camera);
    let n_h = saturate(dot(normal, half));
    let v_h = saturate(dot(to_camera, half));
    let a2 = shade.alpha_squared;
    let n_v = shade.facing;
    let d = n_h * n_h * (a2 - 1.0) + 1.0;
    let spread = a2 / max(d * d, 0.0000000001);
    let seen = 0.5 / max(
        n_l * sqrt(n_v * n_v * (1.0 - a2) + a2) + n_v * sqrt(n_l * n_l * (1.0 - a2) + a2),
        0.00001,
    );
    let rim = 1.0 - v_h;
    let rim5 = rim * rim * rim * rim * rim;
    let fresnel = shade.f0 + (1.0 - shade.f0) * rim5;
    return fresnel * (spread * seen * n_l);
}

fn lamp_image(shade: Shade, normal: vec3<f32>, direction: vec3<f32>, to_camera: vec3<f32>) -> vec3<f32> {
    if dot(normal, direction) <= 0.0 {
        return vec3<f32>(0.0);
    }
    let away = 1.0 - dot(reflect(-to_camera, normal), direction);
    let disc = 1.0 - smoothstep(LAMP_IMAGE_CORE, LAMP_IMAGE_EDGE, away);
    let rim = 1.0 - shade.facing;
    let fresnel = shade.f0 + (1.0 - shade.f0) * rim * rim * rim * rim * rim;
    return fresnel * (disc * LAMP_IMAGE_LIGHT) + LAMP_IMAGE_GLARE * highlight(shade, normal, direction, to_camera);
}

fn mirrored_direction(normal: vec3<f32>, to_camera: vec3<f32>, rough: f32) -> vec3<f32> {
    let alpha = rough * rough;
    let straight = reflect(-to_camera, normal);
    return normalize(mix(straight, normal, alpha * alpha));
}
";
