use super::cost::FrameCost;
use super::scratch::{Scratch, Slot};
use super::uniforms::{Uniform, Uniforms};
use super::{ENCODE_FUNCTION, LIGHT_FORMAT, fullscreen_pass, fullscreen_pipeline, uniform_entry};
use crate::atmosphere::Post;
use crate::tone::Encode;

const BLOOM_LEVELS: usize = 3;
const BLOOM_UNIFORM_SIZE: u64 = 16;
const GRADE_UNIFORM_SIZE: u64 = 48;
const REFERENCE_HEIGHT: f32 = 720.0;

const BLOOM_SHADER: &str = "
struct Bloom {
    step_threshold_exposure: vec4<f32>,
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var<uniform> bloom: Bloom;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs(@builtin(vertex_index) index: u32) -> Out {
    let x = f32((index & 1u) * 4u) - 1.0;
    let y = f32((index >> 1u) * 4u) - 1.0;
    return Out(vec4<f32>(x, y, 0.0, 1.0), vec2<f32>(0.5 * x + 0.5, 0.5 - 0.5 * y));
}

@fragment
fn fs_bright(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let settings = bloom.step_threshold_exposure;
    let last = vec2<i32>(textureDimensions(source)) - 1;
    let first = vec2<i32>(position.xy) * 4;
    var sum = vec3<f32>(0.0);
    for (var y = 0; y < 4; y = y + 1) {
        for (var x = 0; x < 4; x = x + 1) {
            let at = min(first + vec2<i32>(x, y), last);
            let colour = textureLoad(source, at, 0).rgb * settings.w;
            let peak = max(colour.r, max(colour.g, colour.b));
            if peak > settings.z {
                sum = sum + colour * ((peak - settings.z) / peak);
            }
        }
    }
    return vec4<f32>(sum / 16.0, 1.0);
}

@fragment
fn fs_blur(input: Out) -> @location(0) vec4<f32> {
    let weights = array<f32, 5>(0.204164, 0.180174, 0.123832, 0.066282, 0.027630);
    let step = bloom.step_threshold_exposure.xy;
    var sum = textureSampleLevel(source, smooth_sampler, input.uv, 0.0).rgb * weights[0];
    for (var index = 1; index < 5; index = index + 1) {
        let offset = step * f32(index);
        let ahead = textureSampleLevel(source, smooth_sampler, input.uv + offset, 0.0).rgb;
        let behind = textureSampleLevel(source, smooth_sampler, input.uv - offset, 0.0).rgb;
        sum = sum + (ahead + behind) * weights[index];
    }
    return vec4<f32>(sum, 1.0);
}

@fragment
fn fs_half(input: Out) -> @location(0) vec4<f32> {
    return textureSampleLevel(source, smooth_sampler, input.uv, 0.0);
}
";

const GRADE_SHADER: &str = "
const A: f32 = 0.15;
const B: f32 = 0.50;
const C: f32 = 0.10;
const D: f32 = 0.20;
const E: f32 = 0.02;
const F: f32 = 0.30;

const COOL_BELOW: vec2<f32> = vec2<f32>(0.008, 0.035);
const COOL_SHADOW: vec3<f32> = vec3<f32>(0.93, 1.0, 1.12);

struct Grade {
    exposure_white_gamma_saturation: vec4<f32>,
    bloom: vec4<f32>,
    vignette_grain_tick: vec4<f32>,
}

@group(0) @binding(0) var light_buffer: texture_2d<f32>;
@group(0) @binding(1) var<uniform> grade: Grade;
@group(0) @binding(2) var bloom_near: texture_2d<f32>;
@group(0) @binding(3) var bloom_middle: texture_2d<f32>;
@group(0) @binding(4) var bloom_far: texture_2d<f32>;
@group(0) @binding(5) var smooth_sampler: sampler;

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index & 1u) * 4u) - 1.0;
    let y = f32((index >> 1u) * 4u) - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn hable(x: vec3<f32>) -> vec3<f32> {
    return (x * (A * x + C * B) + D * E) / (x * (A * x + B) + D * F) - E / F;
}

@fragment
fn fs(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let settings = grade.exposure_white_gamma_saturation;
    let size = vec2<f32>(textureDimensions(light_buffer));
    let uv = position.xy / size;
    var colour = textureLoad(light_buffer, vec2<i32>(position.xy), 0).rgb * settings.x;
    if any(grade.bloom.rgb > vec3<f32>(0.0)) {
        let glow = textureSampleLevel(bloom_near, smooth_sampler, uv, 0.0).rgb
            + textureSampleLevel(bloom_middle, smooth_sampler, uv, 0.0).rgb
            + textureSampleLevel(bloom_far, smooth_sampler, uv, 0.0).rgb;
        colour = colour + glow / 3.0 * grade.bloom.rgb;
    }
    colour = saturate(hable(colour) / hable(vec3<f32>(settings.y)));
    let luma = dot(colour, vec3<f32>(0.2126, 0.7152, 0.0722));
    colour = max(mix(vec3<f32>(luma), colour, settings.w), vec3<f32>(0.0));
    let effects = grade.vignette_grain_tick;
    if effects.w > 0.0 {
        let dark = 1.0 - smoothstep(COOL_BELOW.x, COOL_BELOW.y, luma);
        colour = mix(colour, luma * COOL_SHADOW, effects.w * dark);
    }
    let radius = length(uv * 2.0 - 1.0) / sqrt(2.0);
    colour = colour * (1.0 - effects.x * smoothstep(0.35, 1.0, radius));
    let grain = noise(vec2<u32>(position.xy), u32(effects.z)) - 0.5;
    colour = colour * max(1.0 + 2.0 * effects.y * grain, 0.0);
    return vec4<f32>(encoded(colour, settings.z, grade.bloom.w > 0.5), 1.0);
}
";

pub(super) const NOISE_FUNCTION: &str = "
fn noise(at: vec2<u32>, tick: u32) -> f32 {
    var value = at.x * 1597334677u ^ at.y * 3812015801u ^ tick * 2798796415u;
    value = value * 747796405u + 2891336453u;
    value = ((value >> ((value >> 28u) + 4u)) ^ value) * 277803737u;
    value = (value >> 22u) ^ value;
    return f32(value >> 8u) / 16777216.0;
}
";

pub(super) const TICK_WRAP: u64 = 1 << 24;

pub(super) struct BloomPipelines {
    bright: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    half: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

pub(super) struct GradePipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

fn smooth_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("tickora smooth clamp"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

fn shader(device: &wgpu::Device, label: &str, source: &str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

pub(super) fn bloom_pipelines(device: &wgpu::Device) -> BloomPipelines {
    let module = shader(device, "tickora bloom", BLOOM_SHADER);
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora bloom"),
        entries: &[
            texture_entry(0),
            sampler_entry(1),
            uniform_entry(2, BLOOM_UNIFORM_SIZE),
        ],
    });
    let build = |fragment| {
        fullscreen_pipeline(
            device,
            &module,
            &[Some(&layout)],
            ("vs", fragment),
            LIGHT_FORMAT,
        )
    };
    BloomPipelines {
        bright: build("fs_bright"),
        blur: build("fs_blur"),
        half: build("fs_half"),
        layout,
        sampler: smooth_sampler(device),
    }
}

pub(super) fn grade_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> GradePipeline {
    let source = [GRADE_SHADER, NOISE_FUNCTION, ENCODE_FUNCTION].concat();
    let module = shader(device, "tickora grade", &source);
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora grade"),
        entries: &[
            texture_entry(0),
            uniform_entry(1, GRADE_UNIFORM_SIZE),
            texture_entry(2),
            texture_entry(3),
            texture_entry(4),
            sampler_entry(5),
        ],
    });
    let pipeline = fullscreen_pipeline(device, &module, &[Some(&layout)], ("vs", "fs"), format);
    GradePipeline {
        pipeline,
        layout,
        sampler: smooth_sampler(device),
    }
}

fn bytes_of(values: &[f32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

pub(super) struct Recording<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub uniforms: &'a mut Uniforms,
    pub cost: &'a mut FrameCost,
}

impl Recording<'_> {
    pub(super) fn uniform(&mut self, which: Uniform, values: &[f32]) -> wgpu::Buffer {
        self.uniforms
            .buffer(self.device, self.queue, which, &bytes_of(values), self.cost)
    }
}

pub(super) struct BloomFrame<'a> {
    pub source: &'a wgpu::TextureView,
    pub size: (u32, u32),
    pub post: Post,
    pub exposure: f32,
}

impl BloomPipelines {
    pub(super) fn record(
        &self,
        recording: &mut Recording<'_>,
        scratch: &Scratch,
        encoder: &mut wgpu::CommandEncoder,
        frame: BloomFrame<'_>,
    ) -> [wgpu::TextureView; BLOOM_LEVELS] {
        let (width, height) = frame.size;
        let spread = frame.post.bloom.width * height as f32 / REFERENCE_HEIGHT;
        let device = recording.device;
        let mut pass = 0;
        let mut run = |pipeline: &wgpu::RenderPipeline,
                       from: &wgpu::TextureView,
                       to: &wgpu::TextureView,
                       settings: [f32; 4]| {
            let buffer = recording.uniform(Uniform::Bloom(pass), &settings);
            pass += 1;
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tickora bloom"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(from),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: buffer.as_entire_binding(),
                    },
                ],
            });
            fullscreen_pass(encoder, "tickora bloom", to, pipeline, &[&group]);
        };
        let mut levels: Vec<wgpu::TextureView> = Vec::with_capacity(BLOOM_LEVELS);
        for level in 0..BLOOM_LEVELS {
            let size = (
                (width >> (level + 2)).max(1),
                (height >> (level + 2)).max(1),
            );
            let blurred = scratch.view(device, Slot::Bloom(level), size);
            let across = scratch.view(device, Slot::BloomAcross(level), size);
            let threshold = [0.0, 0.0, frame.post.bloom.threshold, frame.exposure];
            match levels.last() {
                None => run(&self.bright, frame.source, &blurred, threshold),
                Some(previous) => run(&self.half, previous, &blurred, threshold),
            }
            let step = [spread / size.0 as f32, 0.0, 0.0, 0.0];
            run(&self.blur, &blurred, &across, step);
            let step = [0.0, spread / size.1 as f32, 0.0, 0.0];
            run(&self.blur, &across, &blurred, step);
            levels.push(blurred);
        }
        levels
            .try_into()
            .unwrap_or_else(|_| unreachable!("one view per bloom level"))
    }
}

pub(super) struct GradeFrame<'a> {
    pub light: &'a wgpu::TextureView,
    pub bloom: Option<&'a [wgpu::TextureView; BLOOM_LEVELS]>,
    pub output: &'a wgpu::TextureView,
    pub post: Post,
    pub exposure: f32,
    pub white_point: f32,
    pub gamma: f32,
    pub tick: u64,
}

impl GradePipeline {
    pub(super) fn record(
        &self,
        recording: &mut Recording<'_>,
        encoder: &mut wgpu::CommandEncoder,
        frame: GradeFrame<'_>,
    ) {
        let post = frame.post;
        let glow = post.bloom.tint.map(|tint| tint * post.bloom.strength);
        let device = recording.device;
        let buffer = recording.uniform(
            Uniform::Grade,
            &[
                frame.exposure,
                frame.white_point,
                frame.gamma,
                post.saturation,
                glow[0],
                glow[1],
                glow[2],
                f32::from(u8::from(post.encode == Encode::Srgb)),
                post.vignette,
                post.grain,
                (frame.tick % TICK_WRAP) as f32,
                post.cool_shadows,
            ],
        );
        let level = |index: usize| {
            wgpu::BindingResource::TextureView(
                frame.bloom.map_or(frame.light, |levels| &levels[index]),
            )
        };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tickora grade"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(frame.light),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: level(0),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: level(1),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: level(2),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        fullscreen_pass(
            encoder,
            "tickora grade",
            frame.output,
            &self.pipeline,
            &[&group],
        );
    }
}
