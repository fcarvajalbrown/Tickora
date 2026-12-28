use super::post::{NOISE_FUNCTION, Recording, TICK_WRAP};
use super::uniforms::Uniform;
use super::{fullscreen_pass, fullscreen_pipeline, uniform_entry};

const SETTINGS_SIZE: u64 = 16;

const SMOOTH_SHADER: &str = "
const LEAST_CONTRAST: f32 = 0.0312;
const LEAST_SHARE: f32 = 0.125;
const STEPS: i32 = 12;
const BLUR_OF_POINTS: f32 = 0.75;

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var<uniform> grain_gamma_tick: vec4<f32>;

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index & 1u) * 4u) - 1.0;
    let y = f32((index >> 1u) * 4u) - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn stride(step: i32) -> f32 {
    if step < 5 {
        return 1.0;
    }
    if step == 5 {
        return 1.5;
    }
    if step < 10 {
        return 2.0;
    }
    if step == 10 {
        return 4.0;
    }
    return 8.0;
}

fn grained(colour: vec3<f32>, at: vec2<f32>) -> vec3<f32> {
    let settings = grain_gamma_tick;
    if settings.x <= 0.0 {
        return colour;
    }
    let grain = grain_of(at, textureDimensions(picture).y, u32(settings.z)) - 0.5;
    let strength = max(1.0 + 2.0 * settings.x * grain, 0.0);
    return saturate(colour * pow(strength, 1.0 / settings.y));
}

fn luma_of(colour: vec3<f32>) -> f32 {
    return dot(colour, vec3<f32>(0.299, 0.587, 0.114));
}

fn luma_at(uv: vec2<f32>) -> f32 {
    return luma_of(textureSampleLevel(picture, smooth_sampler, uv, 0.0).rgb);
}

@fragment
fn fs(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(picture));
    let uv = position.xy * texel;
    let centre = textureSampleLevel(picture, smooth_sampler, uv, 0.0);
    let luma = luma_of(centre.rgb);
    let down = luma_at(uv + vec2<f32>(0.0, -1.0) * texel);
    let up = luma_at(uv + vec2<f32>(0.0, 1.0) * texel);
    let left = luma_at(uv + vec2<f32>(-1.0, 0.0) * texel);
    let right = luma_at(uv + vec2<f32>(1.0, 0.0) * texel);
    let darkest = min(luma, min(min(down, up), min(left, right)));
    let brightest = max(luma, max(max(down, up), max(left, right)));
    let contrast = brightest - darkest;
    if contrast < max(LEAST_CONTRAST, brightest * LEAST_SHARE) {
        return vec4<f32>(grained(centre.rgb, position.xy), centre.a);
    }
    let down_left = luma_at(uv + vec2<f32>(-1.0, -1.0) * texel);
    let up_right = luma_at(uv + vec2<f32>(1.0, 1.0) * texel);
    let up_left = luma_at(uv + vec2<f32>(-1.0, 1.0) * texel);
    let down_right = luma_at(uv + vec2<f32>(1.0, -1.0) * texel);
    let down_up = down + up;
    let left_right = left + right;
    let left_corners = down_left + up_left;
    let down_corners = down_left + down_right;
    let right_corners = down_right + up_right;
    let up_corners = up_right + up_left;
    let across = abs(-2.0 * left + left_corners)
        + abs(-2.0 * luma + down_up) * 2.0
        + abs(-2.0 * right + right_corners);
    let along = abs(-2.0 * up + up_corners)
        + abs(-2.0 * luma + left_right) * 2.0
        + abs(-2.0 * down + down_corners);
    let lies_flat = across >= along;
    var step_length = select(texel.x, texel.y, lies_flat);
    let first = select(left, down, lies_flat);
    let second = select(right, up, lies_flat);
    let first_slope = first - luma;
    let second_slope = second - luma;
    let first_is_steeper = abs(first_slope) >= abs(second_slope);
    let slope = 0.25 * max(abs(first_slope), abs(second_slope));
    var local = 0.5 * (second + luma);
    if first_is_steeper {
        step_length = -step_length;
        local = 0.5 * (first + luma);
    }
    var start = uv;
    var offset = vec2<f32>(0.0, 0.0);
    if lies_flat {
        start.y = start.y + step_length * 0.5;
        offset.x = texel.x;
    } else {
        start.x = start.x + step_length * 0.5;
        offset.y = texel.y;
    }
    var back = start - offset;
    var ahead = start + offset;
    var back_end = luma_at(back) - local;
    var ahead_end = luma_at(ahead) - local;
    var back_reached = abs(back_end) >= slope;
    var ahead_reached = abs(ahead_end) >= slope;
    if !back_reached {
        back = back - offset;
    }
    if !ahead_reached {
        ahead = ahead + offset;
    }
    if !(back_reached && ahead_reached) {
        for (var step = 2; step < STEPS; step = step + 1) {
            if !back_reached {
                back_end = luma_at(back) - local;
            }
            if !ahead_reached {
                ahead_end = luma_at(ahead) - local;
            }
            back_reached = abs(back_end) >= slope;
            ahead_reached = abs(ahead_end) >= slope;
            if !back_reached {
                back = back - offset * stride(step);
            }
            if !ahead_reached {
                ahead = ahead + offset * stride(step);
            }
            if back_reached && ahead_reached {
                break;
            }
        }
    }
    let back_distance = select(uv.y - back.y, uv.x - back.x, lies_flat);
    let ahead_distance = select(ahead.y - uv.y, ahead.x - uv.x, lies_flat);
    let back_is_nearer = back_distance < ahead_distance;
    let nearest = min(back_distance, ahead_distance);
    let length_of_edge = back_distance + ahead_distance;
    let centre_is_darker = luma < local;
    let back_fits = (back_end < 0.0) != centre_is_darker;
    let ahead_fits = (ahead_end < 0.0) != centre_is_darker;
    let fits = select(ahead_fits, back_fits, back_is_nearer);
    var shift = select(0.0, 0.5 - nearest / length_of_edge, fits);
    let around = (1.0 / 12.0) * (2.0 * (down_up + left_right) + left_corners + right_corners);
    let apart = clamp(abs(around - luma) / contrast, 0.0, 1.0);
    let eased = (-2.0 * apart + 3.0) * apart * apart;
    shift = max(shift, eased * eased * BLUR_OF_POINTS);
    var moved = uv;
    if lies_flat {
        moved.y = moved.y + shift * step_length;
    } else {
        moved.x = moved.x + shift * step_length;
    }
    let smoothed = textureSampleLevel(picture, smooth_sampler, moved, 0.0).rgb;
    return vec4<f32>(grained(smoothed, position.xy), centre.a);
}
";

pub(super) struct SmoothPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

pub(super) fn pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> SmoothPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora smooth edges"),
        source: wgpu::ShaderSource::Wgsl([SMOOTH_SHADER, NOISE_FUNCTION].concat().into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora smooth edges"),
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
            uniform_entry(2, SETTINGS_SIZE),
        ],
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("tickora smooth edges"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    SmoothPipeline {
        pipeline: fullscreen_pipeline(device, &module, &[Some(&layout)], ("vs", "fs"), format),
        layout,
        sampler,
    }
}

pub(super) struct SmoothFrame<'a> {
    pub source: &'a wgpu::TextureView,
    pub output: &'a wgpu::TextureView,
    pub grain: f32,
    pub gamma: f32,
    pub tick: u64,
}

impl SmoothPipeline {
    pub(super) fn record(
        &self,
        recording: &mut Recording<'_>,
        encoder: &mut wgpu::CommandEncoder,
        frame: SmoothFrame<'_>,
    ) {
        let tick = (frame.tick % TICK_WRAP) as f32;
        let settings =
            recording.uniform(Uniform::SmoothEdges, &[frame.grain, frame.gamma, tick, 0.0]);
        let group = recording
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tickora smooth edges"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(frame.source),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: settings.as_entire_binding(),
                    },
                ],
            });
        fullscreen_pass(
            encoder,
            "tickora smooth edges",
            frame.output,
            &self.pipeline,
            &[&group],
        );
    }
}
