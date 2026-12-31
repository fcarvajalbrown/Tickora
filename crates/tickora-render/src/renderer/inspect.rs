use std::sync::Arc;

use wgpu::util::DeviceExt;

use super::{DEPTH_FORMAT, FORMAT, GraphicsDevice, OffscreenSurface};
use crate::camera::PerspectiveCamera;
use crate::scene3::{self, Batch, MeshInstance, Scene3};

const POINT_BYTES: usize = 12;
const UNIFORM_BYTES: u64 = 80;
const WHOLE_SHAPES: usize = 6 * POINT_BYTES;
const MOST_BLOCK_BYTES: usize = (64 << 20) / WHOLE_SHAPES * WHOLE_SHAPES;
const LAYER: [u8; 3] = [56, 19, 5];
const BEHIND_SHARE: f32 = 0.25;

const SHADER: &str = "
struct Settings {
    view_projection: mat4x4<f32>,
    color: vec4<f32>,
}

@group(0) @binding(0) var<uniform> settings: Settings;

@vertex
fn vs(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    return settings.view_projection * vec4<f32>(position, 1.0);
}

@fragment
fn fs() -> @location(0) vec4<f32> {
    return settings.color;
}
";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lines {
    pub ends: Vec<[f32; 3]>,
    pub color: [u8; 4],
}

struct Built {
    layout: wgpu::BindGroupLayout,
    surfaces: wgpu::RenderPipeline,
    layers: wgpu::RenderPipeline,
    seen: wgpu::RenderPipeline,
    behind: wgpu::RenderPipeline,
}

struct Points {
    buffer: wgpu::Buffer,
    count: u32,
}

struct Kept {
    instances: Vec<MeshInstance>,
    moves: Vec<bool>,
    triangles: Vec<Points>,
    moving: Vec<Points>,
    edges: Option<Vec<Points>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Wanted {
    Surfaces,
    Whole,
    Edges,
}

struct Depth {
    view: wgpu::TextureView,
    size: (u32, u32),
}

pub struct Inspector {
    graphics: GraphicsDevice,
    built: Option<Built>,
    kept: Option<Kept>,
    depth: Option<Depth>,
}

pub fn layer_color(layers: u32) -> [u8; 3] {
    LAYER.map(|part| (u32::from(part).saturating_mul(layers)).min(255) as u8)
}

fn shares(color: [u8; 4]) -> [f32; 4] {
    color.map(|part| f32::from(part) / 255.0)
}

fn same_place(one: &MeshInstance, other: &MeshInstance) -> bool {
    Arc::ptr_eq(&one.mesh, &other.mesh)
        && one.location == other.location
        && one.rotation == other.rotation
        && one.scale == other.scale
}

fn same_places(one: &[MeshInstance], other: &[MeshInstance]) -> bool {
    let mut both = one.iter().zip(other);
    one.len() == other.len() && both.all(|(one, other)| same_place(one, other))
}

fn part(scene: &Scene3, moves: &[bool], wanted: bool) -> Vec<u8> {
    let mut part = scene.clone();
    let mut moves = moves.iter();
    part.instances.retain(|_| moves.next() == Some(&wanted));
    positions(&part.triangles())
}

impl Kept {
    fn whole(device: &wgpu::Device, scene: &Scene3) -> Kept {
        Kept {
            instances: scene.instances.clone(),
            moves: vec![false; scene.instances.len()],
            triangles: blocks(device, &positions(&scene.triangles())),
            moving: Vec::new(),
            edges: None,
        }
    }

    fn in_two_parts(before: Option<Kept>, device: &wgpu::Device, scene: &Scene3) -> Kept {
        let same_length = |kept: &Kept| kept.instances.len() == scene.instances.len();
        let Some(before) = before.filter(same_length) else {
            return Kept::whole(device, scene);
        };
        let both = before.instances.iter().zip(&scene.instances);
        let moved = both.map(|(one, other)| !same_place(one, other));
        let known = before.moves.iter();
        let moves: Vec<bool> = moved.zip(known).map(|(now, known)| now || *known).collect();
        let triangles = if moves == before.moves {
            before.triangles
        } else {
            blocks(device, &part(scene, &moves, false))
        };
        Kept {
            instances: scene.instances.clone(),
            moving: blocks(device, &part(scene, &moves, true)),
            triangles,
            moves,
            edges: None,
        }
    }
}

fn positions(batches: &[Batch]) -> Vec<u8> {
    let vertices = batches
        .iter()
        .flat_map(|batch| batch.vertices.chunks_exact(scene3::VERTEX_SIZE as usize));
    vertices
        .flat_map(|vertex| &vertex[..POINT_BYTES])
        .copied()
        .collect()
}

fn blocks(device: &wgpu::Device, bytes: &[u8]) -> Vec<Points> {
    bytes
        .chunks(MOST_BLOCK_BYTES)
        .map(|block| Points {
            buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("tickora inspected"),
                contents: block,
                usage: wgpu::BufferUsages::VERTEX,
            }),
            count: (block.len() / POINT_BYTES) as u32,
        })
        .collect()
}

fn pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    topology: wgpu::PrimitiveTopology,
    depth: (bool, wgpu::CompareFunction, wgpu::DepthBiasState),
    (blend, write_mask): (Option<wgpu::BlendState>, wgpu::ColorWrites),
) -> wgpu::RenderPipeline {
    let attributes = wgpu::vertex_attr_array![0 => Float32x3];
    let (writes, compare, bias) = depth;
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("tickora inspector"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: POINT_BYTES as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attributes,
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(writes),
            depth_compare: Some(compare),
            stencil: wgpu::StencilState::default(),
            bias,
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: FORMAT,
                blend,
                write_mask,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn build(device: &wgpu::Device) -> Built {
    use wgpu::CompareFunction::{Always, Greater, GreaterEqual};
    use wgpu::PrimitiveTopology::{LineList, TriangleList};
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora inspector"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora inspector"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(UNIFORM_BYTES),
            },
            count: None,
        }],
    });
    let pipelines = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("tickora inspector"),
        bind_group_layouts: &[Some(&layout)],
        ..Default::default()
    });
    let make =
        |topology, depth, color| pipeline(device, &module, &pipelines, topology, depth, color);
    let level = wgpu::DepthBiasState::default();
    let away = wgpu::DepthBiasState {
        constant: -64,
        slope_scale: -2.0,
        clamp: 0.0,
    };
    let add = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    let added = wgpu::BlendState {
        color: add,
        alpha: add,
    };
    let over = (
        Some(wgpu::BlendState::ALPHA_BLENDING),
        wgpu::ColorWrites::COLOR,
    );
    Built {
        surfaces: make(
            TriangleList,
            (true, Greater, away),
            (None, wgpu::ColorWrites::empty()),
        ),
        layers: make(
            TriangleList,
            (true, Greater, level),
            (Some(added), wgpu::ColorWrites::COLOR),
        ),
        seen: make(LineList, (false, GreaterEqual, level), over),
        behind: make(LineList, (false, Always, level), over),
        layout,
    }
}

struct Step<'a> {
    pipeline: &'a wgpu::RenderPipeline,
    points: &'a [Points],
    color: [f32; 4],
}

impl Inspector {
    pub fn new(graphics: &GraphicsDevice) -> Inspector {
        Inspector {
            graphics: graphics.clone(),
            built: None,
            kept: None,
            depth: None,
        }
    }

    pub fn edges(
        &mut self,
        target: &OffscreenSurface,
        scene: &Scene3,
        camera: &PerspectiveCamera,
        color: [u8; 4],
    ) {
        self.prepare(target, scene, Wanted::Edges);
        let (Some(built), Some(kept)) = (&self.built, &self.kept) else {
            return;
        };
        let steps = [
            Step {
                pipeline: &built.surfaces,
                points: &kept.triangles,
                color: [0.0; 4],
            },
            Step {
                pipeline: &built.seen,
                points: kept.edges.as_deref().unwrap_or_default(),
                color: shares(color),
            },
        ];
        self.run(target, camera, wgpu::LoadOp::Load, &steps);
    }

    pub fn layers(
        &mut self,
        target: &OffscreenSurface,
        scene: &Scene3,
        camera: &PerspectiveCamera,
    ) {
        self.prepare(target, scene, Wanted::Whole);
        let (Some(built), Some(kept)) = (&self.built, &self.kept) else {
            return;
        };
        let [red, green, blue] = LAYER;
        let steps = [Step {
            pipeline: &built.layers,
            points: &kept.triangles,
            color: shares([red, green, blue, 255]),
        }];
        self.run(
            target,
            camera,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            &steps,
        );
    }

    pub fn lines(
        &mut self,
        target: &OffscreenSurface,
        scene: &Scene3,
        camera: &PerspectiveCamera,
        sets: &[Lines],
    ) {
        if sets.iter().all(|set| set.ends.is_empty()) {
            return;
        }
        self.prepare(target, scene, Wanted::Surfaces);
        let (Some(built), Some(kept)) = (&self.built, &self.kept) else {
            return;
        };
        let uploaded: Vec<(Vec<Points>, [f32; 4])> = sets
            .iter()
            .map(|set| {
                let whole = set.ends.len() / 2 * 2;
                let numbers = set.ends[..whole].iter().flatten();
                let bytes: Vec<u8> = numbers.flat_map(|part| part.to_le_bytes()).collect();
                (blocks(self.graphics.device(), &bytes), shares(set.color))
            })
            .collect();
        let mut steps: Vec<Step> = [&kept.triangles, &kept.moving]
            .into_iter()
            .map(|points| Step {
                pipeline: &built.surfaces,
                points,
                color: [0.0; 4],
            })
            .collect();
        for (points, [red, green, blue, alpha]) in &uploaded {
            steps.push(Step {
                pipeline: &built.behind,
                points,
                color: [*red, *green, *blue, alpha * BEHIND_SHARE],
            });
            steps.push(Step {
                pipeline: &built.seen,
                points,
                color: [*red, *green, *blue, *alpha],
            });
        }
        self.run(target, camera, wgpu::LoadOp::Load, &steps);
    }

    fn prepare(&mut self, target: &OffscreenSurface, scene: &Scene3, wanted: Wanted) {
        let _frame = self.graphics.lock_frame();
        let device = self.graphics.device();
        if self.built.is_none() {
            self.built = Some(self.graphics.build(build));
        }
        let is_known = |kept: &Kept| {
            let is_enough = wanted == Wanted::Surfaces || kept.moving.is_empty();
            is_enough && same_places(&kept.instances, &scene.instances)
        };
        if !self.kept.as_ref().is_some_and(is_known) {
            let before = self.kept.take().filter(|_| wanted == Wanted::Surfaces);
            self.kept = Some(Kept::in_two_parts(before, device, scene));
        }
        if let Some(kept) = &mut self.kept
            && wanted == Wanted::Edges
            && kept.edges.is_none()
        {
            kept.edges = Some(blocks(device, &positions(&scene.lines())));
        }
        let size = target.size();
        if self.depth.as_ref().is_none_or(|depth| depth.size != size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("tickora inspector depth"),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            self.depth = Some(Depth {
                view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
                size,
            });
        }
    }

    fn run(
        &self,
        target: &OffscreenSurface,
        camera: &PerspectiveCamera,
        load: wgpu::LoadOp<wgpu::Color>,
        steps: &[Step<'_>],
    ) {
        let (Some(built), Some(depth)) = (&self.built, &self.depth) else {
            return;
        };
        let _frame = self.graphics.lock_frame();
        let device = self.graphics.device();
        let (width, height) = target.size();
        let view_projection = camera.view_projection(width, height).column_major_f32();
        let groups: Vec<wgpu::BindGroup> = steps
            .iter()
            .map(|step| {
                let numbers = view_projection.iter().chain(&step.color);
                let bytes: Vec<u8> = numbers.flat_map(|number| number.to_le_bytes()).collect();
                let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("tickora inspector"),
                    contents: &bytes,
                    usage: wgpu::BufferUsages::UNIFORM,
                });
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("tickora inspector"),
                    layout: &built.layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    }],
                })
            })
            .collect();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("tickora inspector"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tickora inspector"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target.view(),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            for (step, group) in steps.iter().zip(&groups) {
                pass.set_pipeline(step.pipeline);
                pass.set_bind_group(0, group, &[]);
                for points in step.points {
                    pass.set_vertex_buffer(0, points.buffer.slice(..));
                    pass.draw(0..points.count, 0..1);
                }
            }
        }
        self.graphics.queue().submit([encoder.finish()]);
        if self.graphics.software() {
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_layers_are_never_darker_and_the_first_ones_differ() {
        assert_eq!(layer_color(0), [0, 0, 0]);
        assert_eq!(layer_color(1), LAYER);
        assert_eq!(layer_color(u32::MAX), [255; 3]);
        for layers in 0..51 {
            let (less, more) = (layer_color(layers), layer_color(layers + 1));
            assert_ne!(less, more, "{layers}");
            assert!(less.iter().zip(more).all(|(less, more)| *less <= more));
        }
    }

    #[test]
    fn a_block_holds_whole_triangles_and_whole_lines() {
        assert_eq!(MOST_BLOCK_BYTES % (3 * POINT_BYTES), 0);
        assert_eq!(MOST_BLOCK_BYTES % (2 * POINT_BYTES), 0);
    }
}
