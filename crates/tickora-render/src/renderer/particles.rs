use std::ops::Range;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use super::cost::{self, FrameCost};
use super::mirrors::Area;
use super::stream::Stream;
use super::{DEPTH_FORMAT, LIGHT_FORMAT, air, device, mesh_shader, uniform_entry};
use crate::particles::{ParticleLook, Sprite};

const SPRITE_FLOATS: usize = 18;
const SPRITE_BYTES: u64 = SPRITE_FLOATS as u64 * 4;
const LEAST_SPRITES: u64 = 16 << 10;

pub(super) const LIGHT_IN_THE_AIR: &str = "
fn light_in_the_air(point: vec3<f32>) -> vec3<f32> {
    let above = starting_light(point, vec3<f32>(0.0, 0.0, 1.0));
    let below = starting_light(point, vec3<f32>(0.0, 0.0, -1.0));
    var light = 0.5 * (above + below);
    for (var index = 0u; index < frame.counts.x; index = index + 1u) {
        let source = frame.lights[index];
        let distance = length(source.position_radius.xyz - point);
        let falloff = distance_falloff(distance, source.position_radius.w, source.falloff.x);
        light = light + source.color_intensity.rgb * source.color_intensity.w * falloff;
    }
    for (var index = 0u; index < frame.counts.y; index = index + 1u) {
        let spot = frame.spots[index];
        let to_light = spot.position_radius.xyz - point;
        let distance = length(to_light);
        if distance >= spot.position_radius.w {
            continue;
        }
        var shape: vec3<f32>;
        if spot.falloff_cone_layer_near.z >= 0.0 {
            shape = spot_gobo(spot, point);
        } else if spot.square_fade.x > 0.5 {
            shape = spot_square(spot, point);
        } else {
            shape = spot_cone(spot, -to_light / max(distance, 0.0001));
        }
        if all(shape <= vec3<f32>(0.0)) {
            continue;
        }
        if spot.shadow_layer_side_texel_far.x >= 0.0 {
            shape = shape * mix(1.0, haze_shadow(spot, point), spot.square_fade.y);
        }
        let falloff = distance_falloff(distance, spot.position_radius.w, spot.falloff_cone_layer_near.x);
        light = light + spot.color_intensity.rgb * spot.color_intensity.w * shape * falloff;
    }
    return light;
}
";

const PARTICLE_SHADER: &str = "
struct Particle {
    @builtin(position) position: vec4<f32>,
    @location(0) across: vec2<f32>,
    @location(1) depth: f32,
    @location(2) shown: vec4<f32>,
    @location(3) veil: vec4<f32>,
    @location(4) @interpolate(flat) soft_puff_chance: vec3<f32>,
}

@vertex
fn vs_particle(
    @builtin(vertex_index) index: u32,
    @location(0) place_width: vec4<f32>,
    @location(1) streak_turned: vec4<f32>,
    @location(2) colour_opacity: vec4<f32>,
    @location(3) glow_hides_soft_lit: vec4<f32>,
    @location(4) puff_chance: vec2<f32>,
) -> Particle {
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u)) * 2.0 - 1.0;
    let middle = place_width.xyz;
    let radius = 0.5 * place_width.w;
    let streak = streak_turned.xyz;
    let streak_length = length(streak);
    var reach: vec3<f32>;
    if streak_length > 0.0 {
        let along = streak / streak_length;
        let beside = cross(along, air.eye_near.xyz - middle);
        let aside = beside / max(length(beside), 0.0001);
        reach = aside * corner.x * radius + along * corner.y * (radius + 0.5 * streak_length);
    } else {
        let cosine = cos(streak_turned.w);
        let sine = sin(streak_turned.w);
        let turned = vec2<f32>(corner.x * cosine - corner.y * sine, corner.x * sine + corner.y * cosine);
        reach = (normalize(air.right_area_count.xyz) * turned.x + normalize(air.up.xyz) * turned.y) * radius;
    }
    let world = middle + reach;
    var light = vec3<f32>(glow_hides_soft_lit.x);
    if glow_hides_soft_lit.w > 0.5 {
        light = light + light_in_the_air(middle + 0.5 * reach);
    }
    let from_eye = middle - air.eye_near.xyz;
    let distance = max(length(from_eye), 0.0001);
    let direction = from_eye / distance;
    let veil = seen_through_fog(vec3<f32>(0.0), direction, distance);
    let clear = seen_through_fog(vec3<f32>(1.0), direction, distance) - veil;
    var made: Particle;
    made.position = frame.view_projection * vec4<f32>(world, 1.0);
    made.across = corner;
    made.depth = dot(world - air.eye_near.xyz, air.forward.xyz);
    made.shown = vec4<f32>(colour_opacity.rgb * light * clear, colour_opacity.a);
    made.veil = vec4<f32>(veil, glow_hides_soft_lit.y);
    made.soft_puff_chance = vec3<f32>(glow_hides_soft_lit.z, puff_chance);
    return made;
}

fn cell_chance(cell: vec2<i32>, salt: u32) -> f32 {
    var bits = u32(cell.x) * 374761393u + u32(cell.y) * 668265263u + salt * 2246822519u;
    bits = (bits ^ (bits >> 13u)) * 1274126177u;
    return f32((bits ^ (bits >> 16u)) & 65535u) / 65535.0;
}

fn cloudy(at: vec2<f32>, salt: u32) -> f32 {
    let first = floor(at);
    let cell = vec2<i32>(first);
    let part = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), at - first);
    let low = mix(cell_chance(cell, salt), cell_chance(cell + vec2<i32>(1, 0), salt), part.x);
    let high = mix(cell_chance(cell + vec2<i32>(0, 1), salt), cell_chance(cell + vec2<i32>(1, 1), salt), part.x);
    return mix(low, high, part.y);
}

fn cover_of(across: vec2<f32>, puff: f32, chance: f32) -> f32 {
    let edge = dot(across, across);
    if edge >= 1.0 {
        return 0.0;
    }
    if puff < 0.5 {
        return (1.0 - edge) * (1.0 - edge);
    }
    let salt = u32(chance * 65535.0);
    let thick = 0.65 * cloudy(across * 2.0, salt) + 0.35 * cloudy(across * 4.5, salt + 1u);
    return (1.0 - smoothstep(0.1, 1.0, sqrt(edge))) * smoothstep(0.15, 0.75, thick);
}

@fragment
fn fs_particle(input: Particle) -> @location(0) vec4<f32> {
    var cover = cover_of(input.across, input.soft_puff_chance.y, input.soft_puff_chance.z);
    let soft = input.soft_puff_chance.x;
    let behind = textureLoad(scene_depth, vec2<i32>(input.position.xy), 0);
    if soft > 0.0 && behind > 0.0 {
        cover = cover * saturate((air.eye_near.w / behind - input.depth) / soft);
    }
    let opacity = input.shown.a * cover;
    if opacity <= 0.0 {
        discard;
    }
    let colour = (input.shown.rgb + input.veil.rgb * input.veil.a) * opacity;
    return vec4<f32>(min(colour, vec3<f32>(MOST_LIGHT)), opacity * input.veil.a);
}
";

struct Built {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

pub(super) struct Particles {
    built: OnceLock<Built>,
    kept: Mutex<Stream>,
}

impl Default for Particles {
    fn default() -> Self {
        Particles {
            built: OnceLock::new(),
            kept: Mutex::new(Stream::vertices("tickora particles", LEAST_SPRITES)),
        }
    }
}

pub(super) struct ParticlePass<'a> {
    pub frame_group: &'a wgpu::BindGroup,
    pub air: &'a wgpu::Buffer,
    pub depth: &'a wgpu::TextureView,
    pub output: &'a wgpu::TextureView,
    pub area: Option<Area>,
}

pub(super) struct Listed<'a> {
    built: &'a Built,
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
}

fn numbers(sprite: &Sprite) -> [f32; SPRITE_FLOATS] {
    let [x, y, z] = sprite.at.map(|part| part as f32);
    let [ahead, aside, above] = sprite.streak.map(|part| part as f32);
    let [red, green, blue] = sprite.color;
    [
        x,
        y,
        z,
        sprite.width as f32,
        ahead,
        aside,
        above,
        sprite.turned as f32,
        red,
        green,
        blue,
        sprite.opacity as f32,
        sprite.glow,
        sprite.hides as f32,
        sprite.soft as f32,
        f32::from(u8::from(sprite.catches_light)),
        f32::from(u8::from(sprite.look == ParticleLook::Puff)),
        sprite.chance as f32,
    ]
}

fn build(device: &wgpu::Device, frame_layout: &wgpu::BindGroupLayout) -> Built {
    let shader = [
        mesh_shader(false).as_str(),
        air::AIR_SHADER,
        LIGHT_IN_THE_AIR,
        PARTICLE_SHADER,
    ]
    .concat();
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora particles"),
        source: wgpu::ShaderSource::Wgsl(shader.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora particles"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ..uniform_entry(5, air::UNIFORM_SIZE)
            },
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("tickora particles"),
        bind_group_layouts: &[Some(frame_layout), Some(&layout)],
        ..Default::default()
    });
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x4,
        1 => Float32x4,
        2 => Float32x4,
        3 => Float32x4,
        4 => Float32x2,
    ];
    let over = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    };
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("tickora particles"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_particle"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: SPRITE_BYTES,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_particle"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: LIGHT_FORMAT,
                blend: Some(wgpu::BlendState {
                    color: over,
                    alpha: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::Zero,
                        dst_factor: wgpu::BlendFactor::One,
                        operation: wgpu::BlendOperation::Add,
                    },
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    Built { pipeline, layout }
}

impl Particles {
    pub(super) fn list(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        frame_layout: &wgpu::BindGroupLayout,
        sprites: &[Sprite],
        asked: &ParticlePass<'_>,
        cost: &mut FrameCost,
    ) -> Option<Listed<'_>> {
        if sprites.is_empty() {
            return None;
        }
        let built = self.built.get_or_init(|| {
            let _building = device::lock_building();
            let start = Instant::now();
            let built = build(device, frame_layout);
            cost.pipelines_created += 1;
            cost.pipelines_ms += cost::milliseconds(start);
            built
        });
        let mut kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        kept.bytes.clear();
        for number in sprites.iter().flat_map(numbers) {
            kept.bytes.extend_from_slice(&number.to_le_bytes());
        }
        let buffer = kept.upload(device, queue, cost)?;
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tickora particles"),
            layout: &built.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(asked.depth),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: asked.air.as_entire_binding(),
                },
            ],
        });
        Some(Listed {
            built,
            buffer,
            group,
        })
    }
}

impl Listed<'_> {
    pub(super) fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        asked: &ParticlePass<'_>,
        shown: Range<u32>,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("tickora particles"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: asked.output,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: asked.depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.built.pipeline);
        pass.set_bind_group(0, asked.frame_group, &[]);
        pass.set_bind_group(1, &self.group, &[]);
        Area::keep_to(asked.area, &mut pass);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..4, shown);
    }
}
