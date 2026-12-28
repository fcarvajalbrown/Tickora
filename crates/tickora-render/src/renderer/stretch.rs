use super::{fullscreen_pass, fullscreen_pipeline};

const STRETCH_SHADER: &str = "
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;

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

fn tap(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(picture, smooth_sampler, uv, 0.0).rgb;
}

fn near(at: vec2<i32>) -> vec3<f32> {
    let last = vec2<i32>(textureDimensions(picture)) - 1;
    return textureLoad(picture, clamp(at, vec2<i32>(0), last), 0).rgb;
}

@fragment
fn fs(input: Out) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(picture));
    let at = input.uv * size;
    let centre = floor(at - 0.5) + 0.5;
    let part = at - centre;
    let before = part * (part * (1.0 - 0.5 * part) - 0.5);
    let first = 1.0 + part * part * (1.5 * part - 2.5);
    let second = part * (0.5 + part * (2.0 - 1.5 * part));
    let after = part * part * (0.5 * part - 0.5);
    let middle = first + second;
    let low = (centre - 1.0) / size;
    let mid = (centre + second / middle) / size;
    let high = (centre + 2.0) / size;
    let left = before.x * middle.y;
    let right = after.x * middle.y;
    let above = middle.x * before.y;
    let below = middle.x * after.y;
    let inside = middle.x * middle.y;
    let sum = tap(mid) * inside
        + tap(vec2<f32>(low.x, mid.y)) * left
        + tap(vec2<f32>(high.x, mid.y)) * right
        + tap(vec2<f32>(mid.x, low.y)) * above
        + tap(vec2<f32>(mid.x, high.y)) * below;
    let whole = inside + left + right + above + below;
    let corner = vec2<i32>(floor(centre));
    let one = near(corner);
    let two = near(corner + vec2<i32>(1, 0));
    let three = near(corner + vec2<i32>(0, 1));
    let four = near(corner + vec2<i32>(1, 1));
    let darkest = min(min(one, two), min(three, four));
    let brightest = max(max(one, two), max(three, four));
    return vec4<f32>(clamp(sum / whole, darkest, brightest), 1.0);
}
";

pub(super) struct StretchPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

pub(super) fn pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> StretchPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora stretch"),
        source: wgpu::ShaderSource::Wgsl(STRETCH_SHADER.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora stretch"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("tickora stretch"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    StretchPipeline {
        pipeline: fullscreen_pipeline(device, &module, &[Some(&layout)], ("vs", "fs"), format),
        layout,
        sampler,
    }
}

impl StretchPipeline {
    pub(super) fn record(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        drawn: &wgpu::TextureView,
        output: &wgpu::TextureView,
    ) {
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tickora stretch"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(drawn),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        fullscreen_pass(
            encoder,
            "tickora stretch",
            output,
            &self.pipeline,
            &[&group],
        );
    }
}
