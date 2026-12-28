use std::sync::{Arc, OnceLock};
use std::time::Instant;

use wgpu::util::DeviceExt;

use super::{
    FrameCost, MeshPipelines, Renderer, Surfaced, TRIANGLES, Variant, cost, device, relief, shade,
    shelf,
};
use crate::image::Image;
use crate::relief::Relief;
use crate::scene::ViewMode;
use crate::scene3::{Group, Material, Scene3};
use crate::surface::{
    self, Drawn, LAYERS, bumps_picture_name, layer_hardness, layer_name, surface_picture_name,
};
use crate::texture::{Content, Sampling};

const NUMBERS: usize = LAYERS * 8 + 12;
const PICTURES_OF_LAYERS: [u32; 3 * LAYERS] = [6, 7, 8, 9, 10, 11, 12, 13, 14];
const PICTURES_UNDER_A_STAIN: [u32; 3 + 2 * LAYERS] = [0, 3, 4, 9, 10, 11, 12, 13, 14];

pub(super) const PAINT_FUNCTIONS: &str = "
const WHOLE_SHINE: f32 = 0.998;

fn painted(color: vec4<f32>, tint: vec4<f32>, paint: vec4<f32>, cut_at: f32) -> vec4<f32> {
    let seen = mix(vec4<f32>(1.0), paint, tint.w);
    let clear = select(1.0, color.a, cut_at > 0.0);
    return vec4<f32>(color.rgb * tint.rgb * seen.rgb, clear * seen.a);
}

fn shine_left(painted: f32, cut_at: f32) -> f32 {
    if cut_at > 0.0 || painted > WHOLE_SHINE {
        return 1.0;
    }
    return painted;
}
";

pub(super) const LAYERS_SHADER: &str = "
const LEAST_WEIGHT: f32 = 2.0 / 255.0;
const POOL_EDGE: f32 = 0.14;
const POOL_BLUR: f32 = 0.006;
const POOL_ROUGH: f32 = 0.1;
const POOL_REFLECTANCE: f32 = 0.02;
const POOL_TURBID: f32 = 2.0;
const LEVEL: vec3<f32> = vec3<f32>(0.0, 0.0, 1.0);
const DAMP_DARK: f32 = 0.45;
const DAMP_ROUGH: f32 = 0.45;
const DAMP_FULL_AT: f32 = 0.5;

struct Layer {
    metal_rough_shine_corners: vec4<f32>,
    tint_bumps: vec4<f32>,
}

struct Layers {
    layers: array<Layer, 3>,
    repeats_hardness: vec4<f32>,
    pools: vec4<f32>,
    depths: vec4<f32>,
}

@group(1) @binding(5) var<uniform> layers: Layers;
@group(1) @binding(6) var color_1: texture_2d<f32>;
@group(1) @binding(7) var color_2: texture_2d<f32>;
@group(1) @binding(8) var color_3: texture_2d<f32>;
@group(1) @binding(9) var surface_1: texture_2d<f32>;
@group(1) @binding(10) var surface_2: texture_2d<f32>;
@group(1) @binding(11) var surface_3: texture_2d<f32>;
@group(1) @binding(12) var bumps_1: texture_2d<f32>;
@group(1) @binding(13) var bumps_2: texture_2d<f32>;
@group(1) @binding(14) var bumps_3: texture_2d<f32>;

struct Layered {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec3<f32>,
    @location(4) paint: vec3<f32>,
    @location(5) tangent: vec3<f32>,
    @location(6) bitangent: vec3<f32>,
}

@vertex
fn vs_layered(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(5) tangent: vec4<f32>,
    @location(6) row_x: vec4<f32>,
    @location(7) row_y: vec4<f32>,
    @location(8) row_z: vec4<f32>,
    @location(9) bump_hand: vec4<f32>,
    @location(12) tint: vec4<f32>,
    @location(13) paint: vec4<f32>,
) -> Layered {
    let place = Place(row_x, row_y, row_z);
    let world = placed(place, position);
    let raised_tangent = turned(place, tangent.xyz) * bump_hand.x;
    var out: Layered;
    out.position = frame.view_projection * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = straightened(place, normal);
    out.uv = uv;
    out.color = color.rgb * tint.rgb * paint.a;
    out.paint = paint.rgb;
    out.tangent = raised_tangent;
    out.bitangent = cross(out.normal, raised_tangent) * tangent.w * bump_hand.y;
    return out;
}

struct Step {
    uv: vec2<f32>,
    across: vec2<f32>,
    down: vec2<f32>,
}

struct Mixed {
    base: vec3<f32>,
    surface: vec4<f32>,
    bent: vec3<f32>,
    high: f32,
    still: f32,
}

fn layer_weights(paint: vec3<f32>, hardness: f32) -> vec3<f32> {
    let raw = paint + LEAST_WEIGHT;
    let most = max(raw.x, max(raw.y, raw.z));
    let kept = max(vec3<f32>(0.0), raw - most * hardness);
    return kept / (kept.x + kept.y + kept.z);
}

fn with_layer(
    before: Mixed,
    weight: f32,
    which: u32,
    step: Step,
    colors: texture_2d<f32>,
    surfaces: texture_2d<f32>,
    bumps: texture_2d<f32>,
) -> Mixed {
    if weight <= 0.0 {
        return before;
    }
    let layer = layers.layers[which];
    let repeat = layers.repeats_hardness[which];
    let uv = step.uv * repeat;
    let across = step.across * repeat;
    let down = step.down * repeat;
    let color = textureSampleGrad(colors, albedo_sampler, uv, across, down).rgb;
    let data = textureSampleGrad(surfaces, albedo_sampler, uv, across, down);
    let bump = textureSampleGrad(bumps, albedo_sampler, uv, across, down).xyz * 2.0 - 1.0;
    let numbers = layer.metal_rough_shine_corners;
    let surface = vec4<f32>(numbers.x * data.b, numbers.y * data.g, numbers.z, mix(1.0, data.r, numbers.w));
    var high = color;
    if layers.pools.x > 0.0 {
        let wide_across = across + vec2<f32>(POOL_BLUR, 0.0);
        let wide_down = down + vec2<f32>(0.0, POOL_BLUR);
        high = textureSampleGrad(colors, albedo_sampler, uv, wide_across, wide_down).rgb;
    }
    return Mixed(
        before.base + weight * layer.tint_bumps.rgb * pow(color, vec3<f32>(CONTENT_GAMMA)),
        before.surface + weight * surface,
        before.bent + weight * vec3<f32>(bump.xy * layer.tint_bumps.w, bump.z),
        before.high + weight * max(high.r, max(high.g, high.b)),
        before.still,
    );
}

fn pooled(dry: Mixed, painted: f32) -> Mixed {
    let level = painted * layers.pools.x;
    let damp = saturate(level / DAMP_FULL_AT);
    let standing = smoothstep(-POOL_EDGE, POOL_EDGE, level - dry.high);
    let colour = mix(1.0, DAMP_DARK, damp) * mix(1.0, POOL_TURBID, standing);
    let still = standing * standing * standing;
    let rough = mix(dry.surface.y * mix(1.0, DAMP_ROUGH, damp), POOL_ROUGH, still * still * still);
    return Mixed(
        dry.base * colour,
        vec4<f32>(
            dry.surface.x * (1.0 - standing),
            rough,
            mix(dry.surface.z, POOL_REFLECTANCE, standing),
            mix(dry.surface.w, 1.0, standing),
        ),
        mix(dry.bent, vec3<f32>(0.0, 0.0, 1.0), standing),
        dry.high,
        still,
    );
}

fn shown_weights(paint: vec3<f32>) -> vec3<f32> {
    if layers.pools.x > 0.0 {
        let dry = layer_weights(vec3<f32>(paint.xy, 0.0), layers.repeats_hardness.w);
        return vec3<f32>(dry.xy / (dry.x + dry.y), 0.0);
    }
    return layer_weights(paint, layers.repeats_hardness.w);
}

fn mixed_layers(input: Layered) -> Mixed {
    return mixed_at(input.paint, Step(input.uv, dpdx(input.uv), dpdy(input.uv)));
}

fn mixed_at(paint: vec3<f32>, step: Step) -> Mixed {
    let weights = shown_weights(paint);
    var mixed = Mixed(vec3<f32>(0.0), vec4<f32>(0.0), vec3<f32>(0.0), 0.0, 1.0);
    mixed = with_layer(mixed, weights.x, 0u, step, color_1, surface_1, bumps_1);
    mixed = with_layer(mixed, weights.y, 1u, step, color_2, surface_2, bumps_2);
    mixed = with_layer(mixed, weights.z, 2u, step, color_3, surface_3, bumps_3);
    if layers.pools.x > 0.0 {
        mixed = pooled(mixed, paint.z);
    }
    return mixed;
}

fn layered_normal(input: Layered, mixed: Mixed, geometric: vec3<f32>) -> vec3<f32> {
    let bent = input.tangent * mixed.bent.x + input.bitangent * mixed.bent.y + geometric * mixed.bent.z;
    if dot(bent, bent) > 0.000001 {
        if layers.pools.x > 0.0 {
            return normalize(mix(normalize(bent), LEVEL, mixed.still));
        }
        return normalize(bent);
    }
    return geometric;
}

fn layered_surface(input: Layered, mixed: Mixed) -> Out {
    return Out(
        input.position,
        input.world,
        input.normal,
        input.uv,
        vec4<f32>(input.color, 1.0),
        vec4<f32>(0.0, 0.0, 0.0, layers.pools.y * mixed.still),
        vec4<f32>(mixed.surface.x, max(mixed.surface.y, LEAST_ROUGH), mixed.surface.z, 1.0),
        vec4<f32>(0.0),
    );
}

fn layered_skin(mixed: Mixed) -> Skin {
    return Skin(mixed.base, 1.0, vec4<f32>(mixed.surface.w, 1.0, 1.0, 1.0), vec3<f32>(0.0));
}

@fragment
fn fs_layered(input: Layered) -> @location(0) vec4<f32> {
    let mixed = mixed_layers(input);
    let geometric = normalize(input.normal);
    let normal = layered_normal(input, mixed, geometric);
    let plain = layered_surface(input, mixed);
    return lit_skin(plain, layered_skin(mixed), normal, geometric, frame.ambient.rgb, frame.ambient.rgb);
}

@fragment
fn fs_layered_probed(input: Layered) -> @location(0) vec4<f32> {
    let mixed = mixed_layers(input);
    let geometric = normalize(input.normal);
    let normal = layered_normal(input, mixed, geometric);
    let plain = layered_surface(input, mixed);
    return lit_skin(
        plain,
        layered_skin(mixed),
        normal,
        geometric,
        starting_light(input.world, normal),
        mirrored_start(plain, normal),
    );
}
";

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Numbers([u32; NUMBERS]);

#[derive(Clone, Copy)]
pub(super) struct Layered<'a> {
    pub pictures: [[Option<&'a Arc<Image>>; LAYERS]; 3],
    pub heights: Option<[Option<&'a Arc<Image>>; LAYERS]>,
    pub numbers: Numbers,
}

impl<'a> Layered<'a> {
    pub(super) fn of(
        scene: &'a Scene3,
        name: &str,
        material: &Material,
        level: Relief,
    ) -> Layered<'a> {
        let names: [String; LAYERS] = std::array::from_fn(|at| layer_name(name, at));
        let named = |name: &dyn Fn(&str) -> String| {
            std::array::from_fn(|at| scene.textures.get(&name(&names[at])))
        };
        let bumps: [Option<&Arc<Image>>; LAYERS] = named(&bumps_picture_name);
        let heights: [Option<&Arc<Image>>; LAYERS] = std::array::from_fn(|at| {
            relief::height(scene, &names[at], &scene.material(&names[at]), level)
        });
        let mut numbers = Vec::with_capacity(NUMBERS);
        for (at, name) in names.iter().enumerate() {
            let layer = scene.material(name);
            numbers.extend(layer.surface_numbers());
            numbers.extend(layer.color);
            numbers.push(bumps[at].map_or(0.0, |_| layer.bumps));
        }
        numbers.extend(material.repeats);
        numbers.push(layer_hardness(material.smoothness));
        numbers.extend([material.pools, material.mirror, 0.0, 0.0]);
        numbers.extend(
            names
                .iter()
                .zip(heights)
                .map(|(name, height)| height.map_or(0.0, |_| scene.material(name).depth)),
        );
        Layered {
            pictures: [named(&str::to_string), named(&surface_picture_name), bumps],
            heights: heights.iter().any(Option::is_some).then_some(heights),
            numbers: Numbers(std::array::from_fn(|at| {
                numbers.get(at).map_or(0, |number| number.to_bits())
            })),
        }
    }

    pub(super) fn with_contents(&self) -> impl Iterator<Item = (Option<&'a Arc<Image>>, Content)> {
        [Content::Colour, Content::Data, Content::Normal]
            .into_iter()
            .zip(self.pictures)
            .flat_map(|(content, pictures)| pictures.map(|picture| (picture, content)))
    }

    pub(super) fn raised(&self) -> impl Iterator<Item = (Option<&'a Arc<Image>>, Content)> {
        let heights = self.heights.into_iter().flatten();
        heights.map(|height| (height, Content::Height))
    }

    pub(super) fn without_colours(
        &self,
    ) -> impl Iterator<Item = (Option<&'a Arc<Image>>, Content)> {
        self.with_contents().skip(LAYERS)
    }
}

pub(super) fn has_layers(scene: &Scene3, name: &str) -> bool {
    scene.material(name).drawn == Drawn::Layers
}

pub(super) fn lit_material(scene: &Scene3, name: &str, bumped: bool) -> Material {
    if has_layers(scene, name) && !bumped {
        return Material {
            drawn: Drawn::Layers,
            ..scene.material(&layer_name(name, 0))
        };
    }
    scene.material(name)
}

pub(super) fn material(scene: &Scene3, group: &Group<'_>, view_mode: ViewMode) -> Material {
    let name = group.material;
    if view_mode == ViewMode::Lit {
        return lit_material(scene, name, group.normal_map.is_some());
    }
    let Material { paint, drawn, .. } = scene.material(name);
    Material {
        paint,
        drawn: match drawn {
            Drawn::Layers => Drawn::Layers,
            Drawn::Solid | Drawn::CutOut => Drawn::default(),
        },
        ..Material::default()
    }
}

pub(super) fn pictures<'a>(
    scene: &'a Scene3,
    group: &Group<'a>,
    material: &Material,
    view_mode: ViewMode,
    level: Relief,
) -> shade::Pictures<'a> {
    let lit = view_mode == ViewMode::Lit;
    let layered = material.drawn == Drawn::Layers;
    if lit && layered && group.normal_map.is_some() {
        return shade::Pictures {
            layered: Some(Layered::of(scene, group.material, material, level)),
            ..shade::Pictures::default()
        };
    }
    let first = layered.then(|| layer_name(group.material, 0));
    let name = first.as_deref().unwrap_or(group.material);
    let more = |of: fn(&str) -> String| {
        (lit && material.needs_pictures())
            .then(|| scene.textures.get(&of(name)))
            .flatten()
    };
    shade::Pictures {
        albedo: (view_mode != ViewMode::Wireframe)
            .then(|| scene.textures.get(name))
            .flatten(),
        normal: group.normal_map.filter(|_| lit),
        surface: more(surface_picture_name),
        glow: more(surface::glow_picture_name),
        height: (lit && group.normal_map.is_some())
            .then(|| relief::height(scene, name, material, level))
            .flatten(),
        cut_out: lit && material.drawn == Drawn::CutOut,
        layered: None,
        stain: false,
    }
}

struct BothLayered {
    lit: wgpu::RenderPipeline,
    probed: wgpu::RenderPipeline,
}

pub(super) struct LayeredPipelines {
    texture_layout: wgpu::BindGroupLayout,
    pub stain_layout: wgpu::BindGroupLayout,
    modules: [OnceLock<wgpu::ShaderModule>; Variant::COUNT],
    pipelines: [OnceLock<BothLayered>; Variant::COUNT],
}

fn bindings(stain: bool) -> &'static [u32] {
    match stain {
        true => &PICTURES_UNDER_A_STAIN,
        false => &PICTURES_OF_LAYERS,
    }
}

impl LayeredPipelines {
    pub(super) fn layout(
        device: &wgpu::Device,
        stain: bool,
        more: &[u32],
    ) -> wgpu::BindGroupLayout {
        let mut entries = vec![
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            super::uniform_entry(5, (NUMBERS * size_of::<f32>()) as u64),
        ];
        let pictures = bindings(stain).iter().chain(more);
        entries.extend(pictures.map(|at| super::texture_entry(*at)));
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tickora layers"),
            entries: &entries,
        })
    }

    pub(super) fn new(device: &wgpu::Device) -> LayeredPipelines {
        LayeredPipelines {
            texture_layout: LayeredPipelines::layout(device, false, &[]),
            stain_layout: LayeredPipelines::layout(device, true, &[]),
            modules: Default::default(),
            pipelines: Default::default(),
        }
    }
}

impl MeshPipelines {
    pub(super) fn layered(
        &self,
        device: &wgpu::Device,
        probed: bool,
        variant: Variant,
        cost: &mut FrameCost,
    ) -> &wgpu::RenderPipeline {
        let both = self.layered.pipelines[variant.index()].get_or_init(|| {
            let _building = device::lock_building();
            let start = Instant::now();
            let module = self.layered.modules[variant.index()].get_or_init(|| {
                device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("tickora layers"),
                    source: wgpu::ShaderSource::Wgsl(
                        [&super::mesh_shader(variant), LAYERS_SHADER]
                            .concat()
                            .into(),
                    ),
                })
            });
            let mut groups = vec![&self.frame_layout, &self.layered.texture_layout];
            if variant.occluded {
                groups.push(&self.occluded.openness_layout);
            }
            let made = |fragment| {
                super::mesh_pipeline(device, module, &groups, TRIANGLES, "vs_layered", fragment)
            };
            let both = BothLayered {
                lit: made("fs_layered"),
                probed: made("fs_layered_probed"),
            };
            cost.pipelines_created += 2;
            cost.pipelines_ms += cost::milliseconds(start);
            both
        });
        if probed { &both.probed } else { &both.lit }
    }
}

impl Renderer {
    pub(super) fn layers_group(
        &self,
        pictures: shade::Pictures<'_>,
        numbers: &Numbers,
        sampling: Sampling,
        shelf: &mut shelf::Shelf,
    ) -> Surfaced {
        let white = self.white_view(shelf);
        let held = self.shelved(shelf, pictures, sampling);
        let bytes: Vec<u8> = numbers
            .0
            .iter()
            .flat_map(|bits| bits.to_le_bytes())
            .collect();
        let buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("tickora layers"),
                contents: &bytes,
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let sampler = self.sampler(sampling);
        let mut entries = vec![
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: buffer.as_entire_binding(),
            },
        ];
        let layout = match (pictures.is_raised(), pictures.stain) {
            (false, true) => &self.mesh.layered.stain_layout,
            (false, false) => &self.mesh.layered.texture_layout,
            (true, true) => &self.mesh.relief.stained_layers,
            (true, false) => &self.mesh.relief.layered,
        };
        let places = bindings(pictures.stain).iter().chain(&relief::HEIGHTS);
        entries.extend(places.zip(&held).map(|(&binding, picture)| {
            let view = picture.as_ref().map_or(&white, |picture| &picture.view);
            wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            }
        }));
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tickora layers"),
            layout,
            entries: &entries,
        });
        Surfaced { group, held }
    }
}
