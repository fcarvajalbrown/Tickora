use super::scratch::{Scratch, Slot};

use super::{
    DEPTH_FORMAT, HALF_DEPTH_FORMAT, LIGHT_FORMAT, OPEN_FORMAT, OPEN_HALF_FORMAT, PLACE_SHADER,
    fullscreen_pass, fullscreen_pipeline, packed, uniform_entry,
};
use crate::camera::{NEAR_PLANE, PerspectiveCamera};
use crate::math::Vec3;
use crate::occlusion::{
    BLUR_ROUNDS, Lens, PHASES, half_size, phase_at, phase_turn, sample_offsets,
};
use crate::scene3::Scene3;

pub(super) const PIPELINES: u32 = 6;
const UNIFORM_SIZE: u64 = 4 * 16 + PHASES as u64 * 16;

const SURFACE_SHADER: &str = "
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
}

@group(0) @binding(0) var<uniform> view_projection: mat4x4<f32>;

@vertex
fn vs(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(6) row_x: vec4<f32>,
    @location(7) row_y: vec4<f32>,
    @location(8) row_z: vec4<f32>,
) -> Out {
    let place = Place(row_x, row_y, row_z);
    return Out(view_projection * vec4<f32>(placed(place, position), 1.0), straightened(place, normal));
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
const OPEN_STEPS: f32 = 4095.0;
const NORMAL_STEPS: f32 = 511.0;

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var scene_depth: texture_depth_2d;
@group(0) @binding(2) var normals: texture_2d<f32>;
@group(0) @binding(3) var half_depth: texture_2d<f32>;
@group(0) @binding(4) var previous: texture_2d<u32>;

struct Tap {
    open: f32,
    depth: f32,
    normal: vec3<f32>,
}

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index & 1u) * 4u) - 1.0;
    let y = f32((index >> 1u) * 4u) - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn away_from_zero(value: vec2<f32>) -> vec2<f32> {
    return select(vec2<f32>(-1.0), vec2<f32>(1.0), value >= vec2<f32>(0.0));
}

fn packed(tap: Tap) -> vec4<u32> {
    let length = abs(tap.normal.x) + abs(tap.normal.y) + abs(tap.normal.z);
    let flat = tap.normal / max(length, 0.000001);
    var folded = flat.xy;
    if flat.z < 0.0 {
        folded = (1.0 - abs(flat.yx)) * away_from_zero(flat.xy);
    }
    let turned = vec2<u32>(round(folded * NORMAL_STEPS) + NORMAL_STEPS);
    let open = u32(round(tap.open * OPEN_STEPS));
    return vec4<u32>(bitcast<u32>(tap.depth), open | (turned.x << 12u) | (turned.y << 22u), 0u, 0u);
}

fn tap_at(half: vec2<i32>) -> Tap {
    let stored = textureLoad(previous, half, 0).xy;
    let turned = vec2<f32>(vec2<u32>(stored.y >> 12u, stored.y >> 22u) & vec2<u32>(1023u));
    let folded = turned / NORMAL_STEPS - 1.0;
    var normal = vec3<f32>(folded, 1.0 - abs(folded.x) - abs(folded.y));
    if normal.z < 0.0 {
        normal = vec3<f32>((1.0 - abs(folded.yx)) * away_from_zero(folded), normal.z);
    }
    return Tap(f32(stored.y & 4095u) / OPEN_STEPS, bitcast<f32>(stored.x), normalize(normal));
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

fn outside(half: vec2<i32>, extent: vec2<i32>) -> bool {
    return any(half < vec2<i32>(0)) || any(half >= extent);
}

fn alike(one: vec3<f32>, other: vec3<f32>) -> f32 {
    let cosine = max(dot(one, other), 0.0);
    return cosine * cosine * cosine * cosine;
}

@fragment
fn fs_half_depth(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let stored = textureLoad(scene_depth, vec2<i32>(position.xy) * 2, 0);
    if stored <= 0.0 {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(view.forward_near.w / stored);
}

@fragment
fn fs_openness(@builtin(position) position: vec4<f32>) -> @location(0) vec4<u32> {
    let half = vec2<i32>(position.xy);
    let depth = textureLoad(half_depth, half, 0).x;
    if depth <= 0.0 {
        return packed(Tap(1.0, 0.0, vec3<f32>(0.0, 0.0, 1.0)));
    }
    let radius = view.right_radius.w;
    let extent = half_extent();
    let centre = place(half, depth);
    let normal = textureLoad(normals, half * 2, 0).xyz;
    let circle = min(view.width_height_reach_largest.z / depth, view.width_height_reach_largest.w);
    let turn = view.offset_turn[(half.y & 3) * 4 + (half.x & 3)].zw;
    var sum = 0.0;
    for (var index = 0; index < SAMPLES; index = index + 1) {
        let offset = view.offset_turn[index].xy;
        let turned = vec2<f32>(
            offset.x * turn.x - offset.y * turn.y,
            offset.x * turn.y + offset.y * turn.x,
        );
        let tap = half + vec2<i32>(floor(turned * circle + 0.5));
        if outside(tap, extent) || all(tap == half) {
            continue;
        }
        let other = textureLoad(half_depth, tap, 0).x;
        if other <= 0.0 {
            continue;
        }
        let away = place(tap, other) - centre;
        let distance = length(away);
        if distance > 0.0 {
            sum = sum + max(dot(away, normal) / distance, 0.0) * max(1.0 - distance / radius, 0.0);
        }
    }
    return packed(Tap(max(1.0 - sum / f32(SAMPLES), 0.0), depth, normal));
}

fn blurred(half: vec2<i32>, along: vec2<i32>) -> vec4<u32> {
    let own = tap_at(half);
    if own.depth <= 0.0 {
        return textureLoad(previous, half, 0);
    }
    let extent = half_extent();
    let centre = place(half, own.depth);
    var sum = own.open * 2.0;
    var total = 2.0;
    for (var steps = -2; steps <= 2; steps = steps + 1) {
        let at = half + along * steps;
        if steps == 0 || outside(at, extent) {
            continue;
        }
        let tap = tap_at(at);
        if tap.depth <= 0.0 {
            continue;
        }
        if abs(dot(place(at, tap.depth) - centre, own.normal)) <= BLUR_LIMIT_CM {
            let weight = select(2.0, 1.0, abs(steps) == 2) * alike(own.normal, tap.normal);
            sum = sum + tap.open * weight;
            total = total + weight;
        }
    }
    return packed(Tap(sum / total, own.depth, own.normal));
}

@fragment
fn fs_blur_across(@builtin(position) position: vec4<f32>) -> @location(0) vec4<u32> {
    return blurred(vec2<i32>(position.xy), vec2<i32>(1, 0));
}

@fragment
fn fs_blur_down(@builtin(position) position: vec4<f32>) -> @location(0) vec4<u32> {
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
            let tap = tap_at(min(base + vec2<i32>(x, y), last));
            if tap.depth <= 0.0 {
                continue;
            }
            let across = select(1.0 - part.x, part.x, x == 1);
            let down = select(1.0 - part.y, part.y, y == 1);
            let close = UPSAMPLE_LIMIT_M - abs(tap.depth - depth) / CM_PER_M;
            let near = max(close * alike(normal, tap.normal), LEAST_TAP_WEIGHT);
            let weight = across * down * near;
            sum = sum + tap.open * weight;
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
    half_depth: wgpu::RenderPipeline,
    openness: wgpu::RenderPipeline,
    blur: [wgpu::RenderPipeline; 2],
    upsample: wgpu::RenderPipeline,
    half_depth_layout: wgpu::BindGroupLayout,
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
        source: wgpu::ShaderSource::Wgsl([PLACE_SHADER, SURFACE_SHADER].concat().into()),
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
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: packed::POSITION_BYTES,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3],
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: packed::SHADING_BYTES,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![1 => Float32x3],
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: packed::PLACED_BYTES,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        6 => Float32x4,
                        7 => Float32x4,
                        8 => Float32x4
                    ],
                }),
            ],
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
    let half_depth = texture_entry(3, values);
    let previous = texture_entry(4, wgpu::TextureSampleType::Uint);
    let view = uniform_entry(0, UNIFORM_SIZE);
    let half_depth_layout = layout(&[view, depth]);
    let openness_layout = layout(&[view, normals, half_depth]);
    let blur_layout = layout(&[view, previous]);
    let upsample_layout = layout(&[view, depth, normals, previous]);
    let build = |layout, fragment, format| {
        fullscreen_pipeline(device, &module, &[Some(layout)], ("vs", fragment), format)
    };
    SsaoPipelines {
        surfaces: surface_pipeline(device, frame_layout),
        half_depth: build(&half_depth_layout, "fs_half_depth", HALF_DEPTH_FORMAT),
        openness: build(&openness_layout, "fs_openness", OPEN_HALF_FORMAT),
        blur: ["fs_blur_across", "fs_blur_down"]
            .map(|fragment| build(&blur_layout, fragment, OPEN_HALF_FORMAT)),
        upsample: build(&upsample_layout, "fs_upsample", OPEN_FORMAT),
        half_depth_layout,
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
    for (cell, [x, y]) in (0..).zip(sample_offsets(0)) {
        let [cos, sin] = phase_turn(phase_at(cell % 4, cell / 4));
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
        let half_depth = scratch.view(device, Slot::HalfDepth, half);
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
            &self.half_depth,
            &self.half_depth_layout,
            &[(1, depth)],
            &half_depth,
        );
        run(
            &self.openness,
            &self.openness_layout,
            &[(2, normals), (3, &half_depth)],
            &first,
        );
        for _ in 0..BLUR_ROUNDS {
            for (pipeline, from, to) in [
                (&self.blur[0], &first, &second),
                (&self.blur[1], &second, &first),
            ] {
                run(pipeline, &self.blur_layout, &[(4, from)], to);
            }
        }
        run(
            &self.upsample,
            &self.upsample_layout,
            &[(1, depth), (2, normals), (4, &first)],
            &whole,
        );
        whole
    }
}
