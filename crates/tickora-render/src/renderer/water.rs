use std::sync::OnceLock;
use std::time::Instant;

use super::cost::{self, FrameCost};
use super::glass::{self, Region};
use super::mirrors::BEFORE_ITS_OWN_FOG;
use super::particles::LIGHT_IN_THE_AIR;
use super::scratch::{Scratch, Slot};
use super::{DEPTH_FORMAT, LIGHT_FORMAT, MeshPipelines, air, device, mesh_shader, uniform_entry};
use crate::camera::PerspectiveCamera;
use crate::mirror::Seen;
use crate::scene3::Scene3;
use crate::water::{MOST_WATERS, Water};

const TICKS_PER_SECOND: f64 = 60.0;
const TIME_BEGINS_AGAIN_AFTER: f64 = 3_600.0;
const BYTES: u64 = 5 * 16;
const CORNERS_OF_A_POOL: u32 = 6 * 32 * 32;
const CORNERS_OF_THE_VIEW: u32 = 6 * 32 * 18;
const POOL: u32 = 8;
const MIRRORED: u32 = 9;

const WATER_SHADER: &str = "
struct Pool {
    middle_deep: vec4<f32>,
    half_sin_cos: vec4<f32>,
    murk_clear: vec4<f32>,
    waves_seconds_mirrored: vec4<f32>,
    part: vec4<f32>,
}

@group(2) @binding(8) var<uniform> pool: Pool;
@group(2) @binding(9) var mirrored_room: texture_2d<f32>;

const WATER: vec4<f32> = vec4<f32>(0.0, 0.1, 0.06, 0.0);
const CELLS_OF_A_POOL: vec2<u32> = vec2<u32>(32u, 32u);
const CELLS_OF_THE_VIEW: vec2<u32> = vec2<u32>(32u, 18u);
const TOO_FAINT_TO_SEE: f32 = 0.002;
const AIR_TO_WATER: f32 = 1.33;
const MOST_ASIDE: f32 = 0.08;
const HARDLY_ANYTHING_LEFT: f32 = 2.5;
const THROWN_BACK_BY_MURK: f32 = 0.3;
const DOWN_AND_UP_AGAIN: f32 = 2.0;
const FAR_IN_THE_MURK: f32 = 0.12;
const LEAST_LEFT: f32 = 0.001;
const BRIGHTEST_GLINT: f32 = 0.5;
const TAKEN_BY_COLOUR: vec3<f32> = vec3<f32>(1.35, 1.0, 1.1);
const RIPPLES: array<vec4<f32>, 7> = array<vec4<f32>, 7>(
    vec4<f32>(0.96, 0.28, 173.0, 0.020),
    vec4<f32>(-0.45, 0.89, 121.0, 0.021),
    vec4<f32>(0.61, -0.79, 79.0, 0.022),
    vec4<f32>(-0.92, -0.39, 53.0, 0.020),
    vec4<f32>(0.18, 0.98, 37.0, 0.018),
    vec4<f32>(0.80, 0.60, 23.0, 0.016),
    vec4<f32>(-0.71, 0.70, 15.0, 0.013),
);

struct Surface {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) murk: vec3<f32>,
}

fn in_a_grid(index: u32, cells: vec2<u32>) -> vec2<f32> {
    let cell = index / 6u;
    let corner = index % 6u;
    let right = u32(corner == 1u || corner == 2u || corner == 4u);
    let down = u32(corner == 2u || corner == 4u || corner == 5u);
    let place = vec2<u32>(cell % cells.x + right, cell / cells.x + down);
    return vec2<f32>(place) / vec2<f32>(cells);
}

@vertex
fn vs_water(@builtin(vertex_index) index: u32) -> Surface {
    let side = in_a_grid(index, CELLS_OF_A_POOL) * 2.0 - 1.0;
    let at = side * pool.half_sin_cos.xy;
    let turn = pool.half_sin_cos.zw;
    let world = pool.middle_deep.xyz
        + vec3<f32>(turn.y * at.x - turn.x * at.y, turn.x * at.x + turn.y * at.y, 0.0);
    let lower = vec3<f32>(0.0, 0.0, min(0.5 * pool.middle_deep.w, 0.075 * pool.murk_clear.w));
    return Surface(frame.view_projection * vec4<f32>(world, 1.0), world, murk_lit_at(world - lower));
}

@vertex
fn vs_under_water(@builtin(vertex_index) index: u32) -> Surface {
    let place = in_a_grid(index, CELLS_OF_THE_VIEW);
    let size = air.fog_base_steps_width_height.zw;
    let at = min(vec2<i32>(place * size), vec2<i32>(size) - 1);
    let seen = seen_through(at);
    let far = min(0.5 * seen.reach, 0.25 * pool.murk_clear.w);
    let middle = air.eye_near.xyz + seen.direction * far;
    let murk = murk_lit_at(middle) * left_after(max(pool.middle_deep.z - middle.z, 0.0));
    let position = vec4<f32>(place.x * 2.0 - 1.0, 1.0 - place.y * 2.0, 0.5, 1.0);
    return Surface(position, air.eye_near.xyz + seen.direction, murk);
}

fn tilted(at: vec2<f32>, pixel: f32) -> vec3<f32> {
    let seconds = pool.waves_seconds_mirrored.y;
    let drift = vec2<f32>(
        sin(at.y * 0.011 + seconds * 0.31) + sin(at.x * 0.019 - seconds * 0.23),
        sin(at.x * 0.013 - seconds * 0.27) + sin(at.y * 0.017 + seconds * 0.19),
    );
    let bent = at + 9.0 * drift;
    var slope = vec2<f32>(0.0);
    for (var index = 0; index < 7; index = index + 1) {
        let ripple = RIPPLES[index];
        let number = 6.2831853 / ripple.z;
        let turn = dot(bent, ripple.xy) * number + seconds * sqrt(245.0 * number);
        let seen = saturate(ripple.z / max(pixel * 4.0, 0.001) - 0.5);
        slope = slope + ripple.xy * (cos(turn) * ripple.w * seen);
    }
    return normalize(vec3<f32>(-slope * pool.waves_seconds_mirrored.x, 1.0));
}

fn left_after(way: f32) -> vec3<f32> {
    return exp(-HARDLY_ANYTHING_LEFT * way / pool.murk_clear.w * TAKEN_BY_COLOUR);
}

fn murk_lit_at(point: vec3<f32>) -> vec3<f32> {
    return pool.murk_clear.rgb * light_in_the_air(point) * THROWN_BACK_BY_MURK;
}

fn no_brighter_than_its_lamp(glint: vec3<f32>) -> vec3<f32> {
    let most = max(glint.r, max(glint.g, glint.b));
    return glint / (1.0 + most / BRIGHTEST_GLINT);
}

fn glints(world: vec3<f32>, shade: Shade, normal: vec3<f32>, to_camera: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var index = 0u; index < frame.counts.x; index = index + 1u) {
        let source = frame.lights[index];
        let to_light = source.position_radius.xyz - world;
        let distance = length(to_light);
        let falloff = distance_falloff(distance, source.position_radius.w, source.falloff.x);
        let glint = source.specular.rgb * source.color_intensity.w * falloff
            * highlight(shade, normal, to_light / max(distance, 0.0001), to_camera);
        sum = sum + no_brighter_than_its_lamp(glint);
    }
    for (var index = 0u; index < frame.counts.y; index = index + 1u) {
        let spot = frame.spots[index];
        let to_light = spot.position_radius.xyz - world;
        let distance = length(to_light);
        if distance >= spot.position_radius.w {
            continue;
        }
        let direction = to_light / max(distance, 0.0001);
        let falloff = distance_falloff(distance, spot.position_radius.w, spot.falloff_cone_layer_near.x);
        let glint = spot.specular.rgb * spot.color_intensity.w * falloff * highlight(shade, normal, direction, to_camera);
        if max(glint.r, max(glint.g, glint.b)) < TOO_FAINT_TO_SEE {
            continue;
        }
        var shape: vec3<f32>;
        if spot.falloff_cone_layer_near.z >= 0.0 {
            shape = spot_gobo(spot, world);
        } else if spot.square_fade.x > 0.5 {
            shape = spot_square(spot, world);
        } else {
            shape = spot_cone(spot, -direction);
        }
        if any(shape > vec3<f32>(0.0)) && spot.shadow_layer_side_texel_far.x >= 0.0 {
            shape = shape * mix(1.0, spot_shadow(spot, world, vec3<f32>(0.0, 0.0, 1.0)), spot.square_fade.y);
        }
        sum = sum + no_brighter_than_its_lamp(glint) * shape;
    }
    return sum;
}

fn aside_on_the_picture(bent: vec3<f32>) -> vec2<f32> {
    return vec2<f32>(
        dot(bent, normalize(air.right_area_count.xyz)) / length(air.right_area_count.xyz),
        -dot(bent, normalize(air.up.xyz)) / length(air.up.xyz),
    );
}

fn mirrored_in_it(input: Surface, normal: vec3<f32>, to_camera: vec3<f32>) -> vec3<f32> {
    if pool.waves_seconds_mirrored.z < 0.5 {
        return starting_light(input.world, mirrored_direction(normal, to_camera, WATER.y));
    }
    let share = input.position.xy / air.fog_base_steps_width_height.zw;
    let aside = aside_on_the_picture(normal - vec3<f32>(0.0, 0.0, 1.0));
    let place = clamp(vec2<f32>(1.0 - share.x, share.y) + 0.7 * aside * vec2<f32>(-1.0, 1.0), pool.part.xy, pool.part.zw);
    let picture = textureSampleLevel(mirrored_room, behind_sampler, place, 0.0).rgb;
    return before_its_own_fog(picture, input.world);
}

@fragment
fn fs_water(input: Surface) -> @location(0) vec4<f32> {
    let from_eye = input.world - air.eye_near.xyz;
    let entry = max(length(from_eye), 0.0001);
    let direction = from_eye / entry;
    let to_camera = -direction;
    let pixel = length(fwidth(input.world.xy));
    let normal = tilted(input.world.xy, pixel);
    let size = vec2<f32>(textureDimensions(lit_buffer));
    let last = vec2<i32>(size) - 1;
    let straight = input.position.xy / size;
    let under = max(seen_through(vec2<i32>(input.position.xy)).reach - entry, 0.0);
    let depth = max(dot(from_eye, air.forward.xyz), air.eye_near.w);
    let bent = normal - vec3<f32>(0.0, 0.0, 1.0);
    let shift = aside_on_the_picture(bent) * min(under, 150.0) * 0.5 / depth;
    var place = clamp(straight + clamp(shift, vec2<f32>(-MOST_ASIDE), vec2<f32>(MOST_ASIDE)), 0.5 / size, 1.0 - 0.5 / size);
    var way = seen_through(min(vec2<i32>(place * size), last)).reach - entry;
    if way <= 0.0 {
        place = straight;
        way = under;
    }
    let behind = textureSampleLevel(lit_buffer, behind_sampler, place, 0.0).rgb;
    let left = left_after(way * DOWN_AND_UP_AGAIN);
    let murk = input.murk;
    let shade = shade_of(WATER, vec4<f32>(1.0), vec3<f32>(0.0), normal, to_camera, normal_spread(normal));
    let own = shade.mirror * mirrored_in_it(input, normal, to_camera) + glints(input.world, shade, normal, to_camera);
    let passes = 1.0 - shade.mirror;
    let given = own + murk * (1.0 - left) * passes;
    let veil = seen_through_fog(vec3<f32>(0.0), direction, entry);
    let clear = seen_through_fog(vec3<f32>(1.0), direction, entry) - veil;
    let colour = behind * left * passes + given * clear + veil * (1.0 - left * passes);
    return vec4<f32>(min(colour, vec3<f32>(MOST_LIGHT)), 1.0);
}

@fragment
fn fs_under_water(input: Surface) -> @location(0) vec4<f32> {
    let position = input.position;
    let size = vec2<f32>(textureDimensions(lit_buffer));
    let seconds = pool.waves_seconds_mirrored.y;
    let straight = position.xy / size;
    let wobble = vec2<f32>(sin(straight.y * 17.0 + seconds * 1.3), sin(straight.x * 13.0 + seconds * 1.1));
    let seen = seen_through(vec2<i32>(position.xy));
    let eye = air.eye_near.xyz;
    let to_top = (pool.middle_deep.z - eye.z) / max(seen.direction.z, 0.00001);
    let goes_out = seen.direction.z > 0.0 && to_top < seen.reach;
    let at_top = eye + seen.direction * min(to_top, FAR_REACH);
    let pixel = length(fwidth(at_top.xy));
    let way = select(seen.reach, to_top, goes_out);
    let murk = input.murk;
    var place = straight + wobble * 0.0015 * min(pool.waves_seconds_mirrored.x, 1.0);
    var shown = 1.0;
    if goes_out {
        let normal = tilted(at_top.xy, pixel);
        let facing = saturate(dot(normal, seen.direction));
        let bent = AIR_TO_WATER * sqrt(max(1.0 - facing * facing, 0.0));
        shown = 1.0 - smoothstep(0.75, 1.0, bent);
        place = place + aside_on_the_picture(normal - vec3<f32>(0.0, 0.0, 1.0)) * 0.6;
    }
    let behind = textureSampleLevel(lit_buffer, behind_sampler, clamp(place, 0.5 / size, 1.0 - 0.5 / size), 0.0).rgb;
    let left = left_after(way);
    let veil = murk * (1.0 - left) * mix(vec3<f32>(FAR_IN_THE_MURK), vec3<f32>(1.0), left);
    let colour = mix(murk, behind, shown) * left + veil;
    return vec4<f32>(min(colour, vec3<f32>(MOST_LIGHT)), 1.0);
}
";

struct Built {
    group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    surface: wgpu::RenderPipeline,
    under: wgpu::RenderPipeline,
}

#[derive(Default)]
pub(super) struct Waters {
    built: OnceLock<Built>,
}

pub(super) struct Shown<'a> {
    water: &'a Water,
    drawn: Water,
    is_under: bool,
}

pub(super) struct WaterPass<'a> {
    pub scratch: &'a Scratch,
    pub size: (u32, u32),
    pub frame_group: &'a wgpu::BindGroup,
    pub air: &'a wgpu::Buffer,
    pub depth: &'a wgpu::TextureView,
    pub output: &'a wgpu::TextureView,
    pub tick: u64,
    pub mirrored: Option<(&'a Seen, wgpu::TextureView)>,
}

pub(super) fn in_sight<'a>(
    scene: &'a Scene3,
    camera: &PerspectiveCamera,
    size: (u32, u32),
) -> Vec<Shown<'a>> {
    let projection = camera.view_projection(size.0, size.1);
    let over = scene.waters.iter().filter_map(|water| {
        let seen = water.seen(camera, &projection)?;
        Some((seen.part.area(), water))
    });
    let mut over: Vec<(f64, &Water)> = over.collect();
    over.sort_by(|one, other| other.0.total_cmp(&one.0));
    over.truncate(MOST_WATERS);
    over.sort_by(|one, other| one.1.middle[2].total_cmp(&other.1.middle[2]));
    let over = over.into_iter().map(|(_, water)| Shown {
        water,
        drawn: water.out_of_the_eye(camera.location),
        is_under: false,
    });
    let mut around = scene.waters.iter();
    let around = around.find(|water| water.holds(camera.location));
    let around = around.map(|water| Shown {
        water,
        drawn: *water,
        is_under: true,
    });
    over.chain(around).collect()
}

fn shader() -> String {
    [
        glass::shader_over(glass::with_quick_shadows(mesh_shader(false))).as_str(),
        LIGHT_IN_THE_AIR,
        BEFORE_ITS_OWN_FOG,
        WATER_SHADER,
    ]
    .concat()
}

fn build(device: &wgpu::Device, mesh: &MeshPipelines) -> Built {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora water"),
        source: wgpu::ShaderSource::Wgsl(shader().into()),
    });
    let group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora water"),
        entries: &[
            glass::sampled(3, wgpu::TextureSampleType::Float { filterable: true }),
            wgpu::BindGroupLayoutEntry {
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ..glass::sampled(4, wgpu::TextureSampleType::Depth)
            },
            wgpu::BindGroupLayoutEntry {
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ..uniform_entry(5, air::UNIFORM_SIZE)
            },
            wgpu::BindGroupLayoutEntry {
                binding: 7,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ..uniform_entry(POOL, BYTES)
            },
            glass::sampled(
                MIRRORED,
                wgpu::TextureSampleType::Float { filterable: true },
            ),
        ],
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("tickora water"),
        bind_group_layouts: &[Some(&mesh.frame_layout), None, Some(&group_layout)],
        ..Default::default()
    });
    let pipeline = |vertex: &str, fragment: &str, is_under: bool| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("tickora water"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(vertex),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(if is_under {
                    wgpu::CompareFunction::Always
                } else {
                    wgpu::CompareFunction::Greater
                }),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(fragment),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: LIGHT_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    };
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("tickora water"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    Built {
        surface: pipeline("vs_water", "fs_water", false),
        under: pipeline("vs_under_water", "fs_under_water", true),
        group_layout,
        sampler,
    }
}

fn part_of(seen: &Seen) -> [f64; 4] {
    let part = seen.part.mirrored();
    [part.least[0], part.least[1], part.most[0], part.most[1]]
}

impl Waters {
    pub(super) fn get_ready(
        &self,
        device: &wgpu::Device,
        mesh: &MeshPipelines,
        cost: &mut FrameCost,
    ) {
        self.built.get_or_init(|| {
            let _building = device::lock_building();
            let start = Instant::now();
            let built = build(device, mesh);
            cost.pipelines_created += 2;
            cost.pipelines_ms += cost::milliseconds(start);
            built
        });
    }

    pub(super) fn record(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        shown: &[Shown<'_>],
        asked: &WaterPass<'_>,
    ) {
        let Some(built) = self.built.get() else {
            return;
        };
        let behind = asked.scratch.view(device, Slot::Behind, asked.size);
        let nothing = asked.scratch.view(device, Slot::Nothing, (1, 1));
        let seconds = (asked.tick as f64 / TICKS_PER_SECOND) % TIME_BEGINS_AGAIN_AFTER;
        for Shown {
            water,
            drawn,
            is_under,
        } in shown
        {
            let mirrored = asked.mirrored.as_ref();
            let mirrored = mirrored.filter(|(seen, _)| {
                water.reflects && !is_under && seen.plane.is_level_at(water.middle[2])
            });
            let bytes = drawn.bytes(seconds, mirrored.map(|(seen, _)| part_of(seen)));
            let pool = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("tickora water"),
                size: BYTES,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.write_buffer(&pool, 0, &bytes);
            let picture = mirrored.map_or(&nothing, |(_, picture)| picture);
            let view = |binding, view| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            };
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tickora water"),
                layout: &built.group_layout,
                entries: &[
                    view(3, &behind),
                    view(4, asked.depth),
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: asked.air.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 7,
                        resource: wgpu::BindingResource::Sampler(&built.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: POOL,
                        resource: pool.as_entire_binding(),
                    },
                    view(MIRRORED, picture),
                ],
            });
            let whole = Region {
                from: (0, 0),
                size: asked.size,
            };
            glass::copy(encoder, asked.output, &behind, &whole);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tickora water"),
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
            pass.set_bind_group(0, asked.frame_group, &[]);
            pass.set_bind_group(2, &group, &[]);
            if *is_under {
                pass.set_pipeline(&built.under);
                pass.draw(0..CORNERS_OF_THE_VIEW, 0..1);
            } else {
                pass.set_pipeline(&built.surface);
                pass.draw(0..CORNERS_OF_A_POOL, 0..1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grids_of_the_shader_have_the_corners_that_are_drawn() {
        let cells = |name: &str, [across, down]: [u32; 2]| {
            let wanted = format!("const {name}: vec2<u32> = vec2<u32>({across}u, {down}u);");
            assert!(WATER_SHADER.contains(&wanted));
            6 * across * down
        };
        assert_eq!(cells("CELLS_OF_A_POOL", [32, 32]), CORNERS_OF_A_POOL);
        assert_eq!(cells("CELLS_OF_THE_VIEW", [32, 18]), CORNERS_OF_THE_VIEW);
    }
}
