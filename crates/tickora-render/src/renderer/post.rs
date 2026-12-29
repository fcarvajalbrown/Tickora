use std::sync::Arc;

use super::cost::{FrameCost, kilobytes};
use super::scratch::{Scratch, Slot};
use super::uniforms::{Uniform, Uniforms};
use super::{ENCODE_FUNCTION, LIGHT_FORMAT, fullscreen_pass, fullscreen_pipeline, uniform_entry};
use crate::atmosphere::Post;
use crate::grade::{GRADE_SIDE, GradeTable};
use crate::tone::Encode;

const BLOOM_LEVELS: usize = 3;
const BLOOM_UNIFORM_SIZE: u64 = 16;
const GRADE_UNIFORM_SIZE: u64 = 48;
const TABLE_CELL_SIZE: u32 = 8;
const REFERENCE_HEIGHT: f32 = 720.0;
const BLOOM_BLOCK: u32 = 4;
const USUAL_HEIGHT: u32 = 1080;

fn coarseness(height: u32) -> u32 {
    ((height + USUAL_HEIGHT / 2) / USUAL_HEIGHT).max(1)
}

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
    let side = i32(settings.x);
    let first = vec2<i32>(position.xy) * side;
    var sum = vec3<f32>(0.0);
    for (var y = 0; y < side; y = y + 1) {
        for (var x = 0; x < side; x = x + 1) {
            let at = min(first + vec2<i32>(x, y), last);
            let colour = textureLoad(source, at, 0).rgb * settings.w;
            let peak = max(colour.r, max(colour.g, colour.b));
            if peak > settings.z {
                sum = sum + colour * ((peak - settings.z) / peak);
            }
        }
    }
    return vec4<f32>(sum / f32(side * side), 1.0);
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

const CONTENT_GAMMA: f32 = 2.2;
const HALF_A_STEP: f32 = 0.5 / 255.0;
const COOL_BELOW: vec2<f32> = vec2<f32>(0.012, 0.07);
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
@group(0) @binding(6) var grade_table: texture_3d<f32>;
@group(0) @binding(7) var table_sampler: sampler;

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index & 1u) * 4u) - 1.0;
    let y = f32((index >> 1u) * 4u) - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn hable(x: vec3<f32>) -> vec3<f32> {
    return (x * (A * x + C * B) + D * E) / (x * (A * x + B) + D * F) - E / F;
}

fn picture_place(position: vec4<f32>) -> vec2<f32> {
    return position.xy / vec2<f32>(textureDimensions(light_buffer));
}

fn toned(position: vec4<f32>) -> vec3<f32> {
    let settings = grade.exposure_white_gamma_saturation;
    let uv = picture_place(position);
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
    return colour;
}

fn finished(toned: vec3<f32>, position: vec4<f32>) -> vec3<f32> {
    let effects = grade.vignette_grain_tick;
    let uv = picture_place(position);
    var colour = toned;
    let radius = length(uv * 2.0 - 1.0) / sqrt(2.0);
    colour = colour * (1.0 - effects.x * smoothstep(0.35, 1.0, radius));
    let grain = grain_of(position.xy, textureDimensions(light_buffer).y, u32(effects.z)) - 0.5;
    return colour * max(1.0 + 2.0 * effects.y * grain, 0.0);
}

fn decoded(shown: vec3<f32>, srgb: bool) -> vec3<f32> {
    if srgb {
        let low = shown / 12.92;
        let high = pow((shown + 0.055) / 1.055, vec3<f32>(2.4));
        return select(high, low, shown <= vec3<f32>(0.04045));
    }
    return pow(shown, vec3<f32>(CONTENT_GAMMA));
}

@fragment
fn fs(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let gamma = grade.exposure_white_gamma_saturation.z;
    let colour = finished(toned(position), position);
    return vec4<f32>(encoded(colour, gamma, grade.bloom.w > 0.5), 1.0);
}

@fragment
fn fs_graded(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let gamma = grade.exposure_white_gamma_saturation.z;
    let srgb = grade.bloom.w > 0.5;
    let shown = encoded(toned(position), CONTENT_GAMMA, srgb);
    let side = f32(textureDimensions(grade_table).x);
    let at = (shown * (side - 1.0) + 0.5) / side;
    let graded = textureSampleLevel(grade_table, table_sampler, at, 0.0).rgb;
    let colour = encoded(finished(decoded(graded, srgb), position), gamma, srgb);
    let unbanded = HALF_A_STEP * (noise(vec2<u32>(position.xy), 0u) - 0.5);
    return vec4<f32>(colour + unbanded, 1.0);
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

fn grain_of(at: vec2<f32>, height: u32, tick: u32) -> f32 {
    let side = max((height + 540u) / 1080u, 1u);
    return noise(vec2<u32>(at) / side, tick);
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
    texture_entry_of(binding, wgpu::TextureViewDimension::D2)
}

fn texture_entry_of(
    binding: u32,
    view_dimension: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension,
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

pub(super) fn grade_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    with_table: bool,
) -> GradePipeline {
    let source = [GRADE_SHADER, NOISE_FUNCTION, ENCODE_FUNCTION].concat();
    let module = shader(device, "tickora grade", &source);
    let mut entries = vec![
        texture_entry(0),
        uniform_entry(1, GRADE_UNIFORM_SIZE),
        texture_entry(2),
        texture_entry(3),
        texture_entry(4),
        sampler_entry(5),
    ];
    if with_table {
        entries.push(texture_entry_of(6, wgpu::TextureViewDimension::D3));
        entries.push(sampler_entry(7));
    }
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora grade"),
        entries: &entries,
    });
    let fragment = if with_table { "fs_graded" } else { "fs" };
    let pipeline = fullscreen_pipeline(device, &module, &[Some(&layout)], ("vs", fragment), format);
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
        let finer = coarseness(height);
        let block = BLOOM_BLOCK * finer;
        let spread = frame.post.bloom.width * height as f32 / REFERENCE_HEIGHT / finer as f32;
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
                ((width / block) >> level).max(1),
                ((height / block) >> level).max(1),
            );
            let blurred = scratch.view(device, Slot::Bloom(level), size);
            let across = scratch.view(device, Slot::BloomAcross(level), size);
            let threshold = [
                block as f32,
                0.0,
                frame.post.bloom.threshold,
                frame.exposure,
            ];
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

#[derive(Default)]
pub(super) struct KeptTable(Option<(Arc<GradeTable>, wgpu::Texture)>);

impl KeptTable {
    pub(super) fn view(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        table: &Arc<GradeTable>,
        cost: &mut FrameCost,
    ) -> wgpu::TextureView {
        let kept = self.0.take();
        let sent = kept
            .as_ref()
            .is_some_and(|(before, _)| Arc::ptr_eq(before, table));
        let texture = kept.map_or_else(
            || {
                cost.allocations += 1;
                table_texture(device)
            },
            |(_, texture)| texture,
        );
        if !sent {
            let bytes = table.half_floats();
            cost.uploaded_kb += kilobytes(bytes.len());
            send_table(queue, &texture, &bytes);
        }
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.0 = Some((table.clone(), texture));
        view
    }
}

fn table_size() -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: GRADE_SIDE as u32,
        height: GRADE_SIDE as u32,
        depth_or_array_layers: GRADE_SIDE as u32,
    }
}

fn table_texture(device: &wgpu::Device) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("tickora grade table"),
        size: table_size(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: LIGHT_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn send_table(queue: &wgpu::Queue, texture: &wgpu::Texture, bytes: &[u8]) {
    queue.write_texture(
        texture.as_image_copy(),
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(GRADE_SIDE as u32 * TABLE_CELL_SIZE),
            rows_per_image: Some(GRADE_SIDE as u32),
        },
        table_size(),
    );
}

pub(super) struct GradeFrame<'a> {
    pub table: Option<&'a wgpu::TextureView>,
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
        let mut resources = vec![
            wgpu::BindingResource::TextureView(frame.light),
            buffer.as_entire_binding(),
            level(0),
            level(1),
            level(2),
            wgpu::BindingResource::Sampler(&self.sampler),
        ];
        if let Some(table) = frame.table {
            resources.push(wgpu::BindingResource::TextureView(table));
            resources.push(wgpu::BindingResource::Sampler(&self.sampler));
        }
        let entries: Vec<wgpu::BindGroupEntry<'_>> = (0..)
            .zip(resources)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tickora grade"),
            layout: &self.layout,
            entries: &entries,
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
