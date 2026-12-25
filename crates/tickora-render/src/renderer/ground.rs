use std::sync::OnceLock;

use super::uniforms::{Uniform, Uniforms};
use super::{DEPTH_FORMAT, FORMAT, FrameCost};
use crate::camera::PerspectiveCamera;

const UNIFORM_SIZE: u64 = 144;

const SHADER: &str = "
struct Settings {
    view_projection: mat4x4<f32>,
    eye: vec4<f32>,
    line: vec4<f32>,
    x_axis: vec4<f32>,
    y_axis: vec4<f32>,
    step: vec4<f32>,
}

@group(0) @binding(0) var<uniform> settings: Settings;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
}

@vertex
fn vs(@builtin(vertex_index) index: u32) -> Out {
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u)) * 2.0 - 1.0;
    let at = settings.eye.xy + corner * settings.eye.w;
    return Out(settings.view_projection * vec4<f32>(at, 0.0, 1.0), at);
}

fn thin(off: f32, pixel: f32) -> f32 {
    return saturate(1.0 - off / pixel);
}

fn lines(at: vec2<f32>, pixel: vec2<f32>, step: f32) -> f32 {
    let off = abs(fract(at / step - 0.5) - 0.5) * step;
    let clear = saturate(1.5 - 6.0 * pixel / step);
    return max(thin(off.x, pixel.x) * clear.x, thin(off.y, pixel.y) * clear.y);
}

@fragment
fn fs(input: Out) -> @location(0) vec4<f32> {
    let pixel = max(fwidth(input.at), vec2<f32>(0.000001));
    let fine = lines(input.at, pixel, settings.step.x) * 0.45;
    let coarse = lines(input.at, pixel, settings.step.x * settings.step.y);
    let far = saturate(1.0 - distance(input.at, settings.eye.xy) / settings.eye.w);
    var colour = vec4<f32>(settings.line.rgb, settings.line.a * max(fine, coarse));
    let along_x = thin(abs(input.at.y), pixel.y * 1.5);
    colour = mix(colour, settings.x_axis, along_x);
    let along_y = thin(abs(input.at.x), pixel.x * 1.5);
    colour = mix(colour, settings.y_axis, along_y);
    return vec4<f32>(colour.rgb, colour.a * far);
}
";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub step_cm: f32,
    pub steps_between_strong_lines: u32,
    pub reach_cm: f32,
    pub line: [u8; 4],
    pub x_axis: [u8; 4],
    pub y_axis: [u8; 4],
}

struct Built {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

#[derive(Default)]
pub(super) struct GroundPipeline {
    built: OnceLock<Built>,
}

pub(super) struct GroundFrame<'a> {
    pub ground: &'a Ground,
    pub camera: &'a PerspectiveCamera,
    pub size: (u32, u32),
    pub output: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
}

fn settings(frame: &GroundFrame<'_>) -> Vec<u8> {
    let ground = frame.ground;
    let [x, y, z] = frame.camera.location.map(|part| part as f32);
    let shares = |color: [u8; 4]| color.map(|part| f32::from(part) / 255.0);
    let (width, height) = frame.size;
    let mut numbers = Vec::from(
        frame
            .camera
            .view_projection(width, height)
            .column_major_f32(),
    );
    numbers.extend([x, y, z, ground.reach_cm]);
    for color in [ground.line, ground.x_axis, ground.y_axis] {
        numbers.extend(shares(color));
    }
    let between = ground.steps_between_strong_lines.max(1) as f32;
    numbers.extend([ground.step_cm, between, 0.0, 0.0]);
    numbers
        .iter()
        .flat_map(|number| number.to_le_bytes())
        .collect()
}

fn build(device: &wgpu::Device) -> Built {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora ground"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora ground"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(UNIFORM_SIZE),
            },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("tickora ground"),
        bind_group_layouts: &[Some(&layout)],
        ..Default::default()
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("tickora ground"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: Default::default(),
            bias: wgpu::DepthBiasState {
                constant: -64,
                slope_scale: -2.0,
                clamp: 0.0,
            },
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: FORMAT,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    Built { pipeline, layout }
}

impl GroundPipeline {
    pub(super) fn record(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        uniforms: &mut Uniforms,
        cost: &mut FrameCost,
        encoder: &mut wgpu::CommandEncoder,
        frame: GroundFrame<'_>,
    ) {
        let built = self.built.get_or_init(|| {
            let _building = super::device::lock_building();
            cost.pipelines_created += 1;
            build(device)
        });
        let buffer = uniforms.buffer(device, queue, Uniform::Ground, &settings(&frame), cost);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tickora ground"),
            layout: &built.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("tickora ground"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: frame.output,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: frame.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&built.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..4, 0..1);
    }
}
