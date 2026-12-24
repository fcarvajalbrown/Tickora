use super::scratch::{Scratch, Slot};

use super::{
    DEPTH_FORMAT, LIGHT_FORMAT, OPEN_FORMAT, OPEN_HALF_FORMAT, fullscreen_pass,
    fullscreen_pipeline, scene3, uniform_entry,
};
use crate::camera::{NEAR_PLANE, PerspectiveCamera};
use crate::math::Vec3;
use crate::occlusion::{BLUR_ROUNDS, Lens, PHASES, half_size, phase_turn, sample_offsets};
use crate::scene3::Scene3;

const UNIFORM_SIZE: u64 = 4 * 16 + PHASES as u64 * 16;

const SURFACE_SHADER: &str = "
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
}

@group(0) @binding(0) var<uniform> view_projection: mat4x4<f32>;

@vertex
fn vs(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>) -> Out {
    return Out(view_projection * vec4<f32>(position, 1.0), normal);
}

@fragment
fn fs(input: Out) -> @location(0) vec4<f32> {
    let squared = dot(input.normal, input.normal);
    if squared > 0.000001 {
        return vec4<f32>(input.normal / sqrt(squared), 1.0);
    }
    return vec4<f32>(0.0);
}
";

const OCCLUSION_SHADER: &str = "
struct View {
    forward_near: vec4<f32>,
    right_radius: vec4<f32>,
    up_strength: vec4<f32>,
    width_height_reach_largest: vec4<f32>,
    offset_turn: array<vec4<f32>, 16>,
}

const SAMPLES: i32 = 16;
const BLUR_LIMIT_CM: f32 = 2.0;
const CM_PER_M: f32 = 100.0;
const UPSAMPLE_LIMIT_M: f32 = 0.1;
const LEAST_TAP_WEIGHT: f32 = 0.00001;

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var scene_depth: texture_depth_2d;
@group(0) @binding(2) var normals: texture_2d<f32>;
@group(0) @binding(3) var previous: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index & 1u) * 4u) - 1.0;
    let y = f32((index >> 1u) * 4u) - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn place(half: vec2<i32>, depth: f32) -> vec3<f32> {
    let size = view.width_height_reach_largest.xy;
    let centre = vec2<f32>(half * 2) + 0.5;
    let ndc = vec2<f32>(centre.x / size.x * 2.0 - 1.0, 1.0 - centre.y / size.y * 2.0);
    return (view.forward_near.xyz + view.right_radius.xyz * ndc.x + view.up_strength.xyz * ndc.y) * depth;
}

fn half_extent() -> vec2<i32> {
    return (vec2<i32>(view.width_height_reach_largest.xy) + 1) / 2;
}

fn outside(half: vec2<i32>) -> bool {
    return any(half < vec2<i32>(0)) || any(half >= half_extent());
}

fn phase_at(half: vec2<i32>) -> i32 {
    var order = array<i32, 16>(0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5);
    return order[(half.y & 3) * 4 + (half.x & 3)];
}

@fragment
fn fs_openness(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let half = vec2<i32>(position.xy);
    let stored = textureLoad(scene_depth, half * 2, 0);
    if stored <= 0.0 {
        return vec4<f32>(1.0, 0.0, 0.0, 1.0);
    }
    let near = view.forward_near.w;
    let radius = view.right_radius.w;
    let depth = near / stored;
    let centre = place(half, depth);
    let normal = textureLoad(normals, half * 2, 0).xyz;
    let circle = min(view.width_height_reach_largest.z / depth, view.width_height_reach_largest.w);
    let turn = view.offset_turn[phase_at(half)].zw;
    var sum = 0.0;
    for (var index = 0; index < SAMPLES; index = index + 1) {
        let offset = view.offset_turn[index].xy;
        let turned = vec2<f32>(
            offset.x * turn.x - offset.y * turn.y,
            offset.x * turn.y + offset.y * turn.x,
        );
        let tap = half + vec2<i32>(floor(turned * circle + 0.5));
        if outside(tap) || all(tap == half) {
            continue;
        }
        let other = textureLoad(scene_depth, tap * 2, 0);
        if other <= 0.0 {
            continue;
        }
        let away = place(tap, near / other) - centre;
        let distance = length(away);
        if distance > 0.0 {
            sum = sum + max(dot(away, normal) / distance, 0.0) * max(1.0 - distance / radius, 0.0);
        }
    }
    return vec4<f32>(max(1.0 - sum / f32(SAMPLES), 0.0), depth, 0.0, 1.0);
}

fn alike(normal: vec3<f32>, half: vec2<i32>) -> f32 {
    let cosine = max(dot(textureLoad(normals, half * 2, 0).xyz, normal), 0.0);
    return cosine * cosine * cosine * cosine;
}

fn blurred(half: vec2<i32>, along: vec2<i32>) -> vec4<f32> {
    let own = textureLoad(previous, half, 0).xy;
    if own.y <= 0.0 {
        return vec4<f32>(1.0, 0.0, 0.0, 1.0);
    }
    let centre = place(half, own.y);
    let normal = textureLoad(normals, half * 2, 0).xyz;
    var sum = own.x * 2.0;
    var total = 2.0;
    for (var steps = -2; steps <= 2; steps = steps + 1) {
        let tap = half + along * steps;
        if steps == 0 || outside(tap) {
            continue;
        }
        let other = textureLoad(previous, tap, 0).xy;
        if other.y <= 0.0 {
            continue;
        }
        if abs(dot(place(tap, other.y) - centre, normal)) <= BLUR_LIMIT_CM {
            let weight = select(2.0, 1.0, abs(steps) == 2) * alike(normal, tap);
            sum = sum + other.x * weight;
            total = total + weight;
        }
    }
    return vec4<f32>(sum / total, own.y, 0.0, 1.0);
}

@fragment
fn fs_blur_across(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return blurred(vec2<i32>(position.xy), vec2<i32>(1, 0));
}

@fragment
fn fs_blur_down(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return blurred(vec2<i32>(position.xy), vec2<i32>(0, 1));
}

@fragment
fn fs_upsample(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    let stored = textureLoad(scene_depth, at, 0);
    if stored <= 0.0 {
        return vec4<f32>(1.0);
    }
    let depth = view.forward_near.w / stored;
    let normal = textureLoad(normals, at, 0).xyz;
    let last = half_extent() - 1;
    let base = at / 2;
    let part = vec2<f32>(at - base * 2) * 0.5;
    var sum = 0.0;
    var total = 0.0;
    for (var y = 0; y < 2; y = y + 1) {
        for (var x = 0; x < 2; x = x + 1) {
            let half = min(base + vec2<i32>(x, y), last);
            let tap = textureLoad(previous, half, 0).xy;
            if tap.y <= 0.0 {
                continue;
            }
            let across = select(1.0 - part.x, part.x, x == 1);
            let down = select(1.0 - part.y, part.y, y == 1);
            let close = UPSAMPLE_LIMIT_M - abs(tap.y - depth) / CM_PER_M;
            let near = max(close * alike(normal, half), LEAST_TAP_WEIGHT);
            let weight = across * down * near;
            sum = sum + tap.x * weight;
            total = total + weight;
        }
    }
    var open = 1.0;
    if total > 0.0 {
        open = sum / total;
    }
    return vec4<f32>(max(1.0 - view.up_strength.w * (1.0 - open), 0.0));
}
";

pub(super) struct SsaoPipelines {
    pub surfaces: wgpu::RenderPipeline,
    openness: wgpu::RenderPipeline,
    blur: [wgpu::RenderPipeline; 2],
    upsample: wgpu::RenderPipeline,
    openness_layout: wgpu::BindGroupLayout,
    blur_layout: wgpu::BindGroupLayout,
    upsample_layout: wgpu::BindGroupLayout,
}

fn surface_pipeline(
    device: &wgpu::Device,
    frame_layout: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora ssao surfaces"),
        source: wgpu::ShaderSource::Wgsl(SURFACE_SHADER.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("tickora ssao surfaces"),
        bind_group_layouts: &[Some(frame_layout)],
        ..Default::default()
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("tickora ssao surfaces"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: scene3::VERTEX_SIZE,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
            })],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: LIGHT_FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) fn texture_entry(
    binding: u32,
    sample_type: wgpu::TextureSampleType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

pub(super) fn pipelines(
    device: &wgpu::Device,
    frame_layout: &wgpu::BindGroupLayout,
) -> SsaoPipelines {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora ssao"),
        source: wgpu::ShaderSource::Wgsl(OCCLUSION_SHADER.into()),
    });
    let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tickora ssao"),
            entries,
        })
    };
    let values = wgpu::TextureSampleType::Float { filterable: false };
    let depth = texture_entry(1, wgpu::TextureSampleType::Depth);
    let normals = texture_entry(2, values);
    let previous = texture_entry(3, values);
    let view = uniform_entry(0, UNIFORM_SIZE);
    let openness_layout = layout(&[view, depth, normals]);
    let blur_layout = layout(&[view, normals, previous]);
    let upsample_layout = layout(&[view, depth, normals, previous]);
    let build = |layout, fragment, format| {
        fullscreen_pipeline(device, &module, &[Some(layout)], ("vs", fragment), format)
    };
    SsaoPipelines {
        surfaces: surface_pipeline(device, frame_layout),
        openness: build(&openness_layout, "fs_openness", OPEN_HALF_FORMAT),
        blur: ["fs_blur_across", "fs_blur_down"]
            .map(|fragment| build(&blur_layout, fragment, OPEN_HALF_FORMAT)),
        upsample: build(&upsample_layout, "fs_upsample", OPEN_FORMAT),
        openness_layout,
        blur_layout,
        upsample_layout,
    }
}

pub(super) fn uniforms(
    scene: &Scene3,
    camera: &PerspectiveCamera,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let lens = Lens::new(camera, width, height);
    let ssao = scene.ssao;
    let row = |v: Vec3, w: f64| [v[0], v[1], v[2], w];
    let mut values = vec![
        row(lens.forward, NEAR_PLANE),
        row(lens.right, ssao.radius),
        row(lens.up, f64::from(ssao.strength)),
        [
            f64::from(width),
            f64::from(height),
            lens.reach_at_one_cm(ssao.radius),
            lens.largest_circle(),
        ],
    ];
    for (phase, [x, y]) in sample_offsets(0).into_iter().enumerate() {
        let [cos, sin] = phase_turn(phase);
        values.push([x, y, cos, sin]);
    }
    values
        .into_iter()
        .flatten()
        .flat_map(|value| (value as f32).to_le_bytes())
        .collect()
}

pub(super) struct Recording<'a> {
    pub device: &'a wgpu::Device,
    pub scratch: &'a Scratch,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub view: &'a wgpu::Buffer,
    pub size: (u32, u32),
    pub depth: &'a wgpu::TextureView,
    pub normals: &'a wgpu::TextureView,
}

impl SsaoPipelines {
    pub(super) fn record(&self, frame: Recording<'_>) -> wgpu::TextureView {
        let Recording {
            device,
            scratch,
            encoder,
            view,
            size,
            depth,
            normals,
        } = frame;
        let half = half_size(size.0, size.1);
        let first = scratch.view(device, Slot::OpenHalf(0), half);
        let second = scratch.view(device, Slot::OpenHalf(1), half);
        let whole = scratch.view(device, Slot::Open, size);
        let mut run = |pipeline, layout, textures: &[(u32, &wgpu::TextureView)], output| {
            let mut entries = vec![wgpu::BindGroupEntry {
                binding: 0,
                resource: view.as_entire_binding(),
            }];
            entries.extend(
                textures
                    .iter()
                    .map(|&(binding, texture)| wgpu::BindGroupEntry {
                        binding,
                        resource: wgpu::BindingResource::TextureView(texture),
                    }),
            );
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tickora ssao"),
                layout,
                entries: &entries,
            });
            fullscreen_pass(encoder, "tickora ssao", output, pipeline, &[&group]);
        };
        run(
            &self.openness,
            &self.openness_layout,
            &[(1, depth), (2, normals)],
            &first,
        );
        for _ in 0..BLUR_ROUNDS {
            for (pipeline, from, to) in [
                (&self.blur[0], &first, &second),
                (&self.blur[1], &second, &first),
            ] {
                run(pipeline, &self.blur_layout, &[(2, normals), (3, from)], to);
            }
        }
        run(
            &self.upsample,
            &self.upsample_layout,
            &[(1, depth), (2, normals), (3, &first)],
            &whole,
        );
        whole
    }
}
