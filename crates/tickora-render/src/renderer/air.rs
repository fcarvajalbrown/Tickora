use wgpu::util::DeviceExt;

use super::{LIGHT_FORMAT, MESH_SHADER, fullscreen_pass, fullscreen_pipeline, uniform_entry};
use crate::atmosphere::HAZE_STEPS;
use crate::camera::{NEAR_PLANE, PerspectiveCamera};
use crate::light::CM_PER_M;
use crate::scene3::{MAX_SPOTS, Scene3};

const UNIFORM_SIZE: u64 = 7 * 16 + MAX_SPOTS as u64 * 4;

const AIR_SHADER: &str = "
struct Air {
    eye_near: vec4<f32>,
    forward: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    fog_colour_density: vec4<f32>,
    fog_start_end_exp_height_falloff: vec4<f32>,
    fog_base_steps_width_height: vec4<f32>,
    haze: array<vec4<f32>, 4>,
}

const FOG_HEIGHT_SAMPLES: i32 = 4;

@group(1) @binding(3) var lit_buffer: texture_2d<f32>;
@group(1) @binding(4) var scene_depth: texture_depth_2d;
@group(1) @binding(5) var<uniform> air: Air;

@vertex
fn vs_air(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index & 1u) * 4u) - 1.0;
    let y = f32((index >> 1u) * 4u) - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn fog_amount(direction: vec3<f32>, distance: f32) -> f32 {
    let range = air.fog_start_end_exp_height_falloff;
    let along = saturate((distance - range.x) / (range.y - range.x));
    var height = 1.0;
    if range.w > 0.0 {
        var sum = 0.0;
        for (var index = 0; index < FOG_HEIGHT_SAMPLES; index = index + 1) {
            let t = distance * (f32(index) + 0.5) / f32(FOG_HEIGHT_SAMPLES);
            let z = air.eye_near.z + direction.z * t;
            sum = sum + exp(-range.w * max(z - air.fog_base_steps_width_height.x, 0.0));
        }
        height = sum / f32(FOG_HEIGHT_SAMPLES);
    }
    return raised(along, range.z) * air.fog_colour_density.w * height;
}

fn haze_shadow(spot: Spot, point: vec3<f32>) -> f32 {
    let shadow = spot.shadow_layer_side_transition_far;
    let clip = spot.view_projection * vec4<f32>(point, 1.0);
    if clip.w <= 0.0 {
        return 1.0;
    }
    let ndc = clip.xy / clip.w;
    if abs(ndc.x) > 1.0 || abs(ndc.y) > 1.0 {
        return 1.0;
    }
    let uv = vec2<f32>(0.5 + 0.5 * ndc.x, 0.5 - 0.5 * ndc.y);
    let near = spot.falloff_cone_layer_near.w;
    let distance = dot(point - spot.position_radius.xyz, spot.forward_cos_half.xyz);
    if distance <= near {
        return 1.0;
    }
    let depth = shadow.w / (shadow.w - near) * (1.0 - near / distance);
    return shadow_occlusion(i32(shadow.x), i32(shadow.y), vec2<i32>(uv * shadow.y), depth, shadow.z);
}

fn scattered(spot: Spot, direction: vec3<f32>, reach: f32) -> vec3<f32> {
    let eye = air.eye_near.xyz;
    let radius = spot.position_radius.w;
    let offset = eye - spot.position_radius.xyz;
    let b = dot(offset, direction);
    let discriminant = b * b - (dot(offset, offset) - radius * radius);
    if discriminant <= 0.0 {
        return vec3<f32>(0.0);
    }
    let first = max(-b - sqrt(discriminant), 0.0);
    let last = -b + sqrt(discriminant);
    if min(last, reach) <= first {
        return vec3<f32>(0.0);
    }
    let steps = i32(air.fog_base_steps_width_height.y);
    let step = (last - first) / f32(steps);
    var sum = vec3<f32>(0.0);
    for (var index = 0; index < steps; index = index + 1) {
        let begin = first + step * f32(index);
        let length_inside = clamp(reach - begin, 0.0, step);
        if length_inside <= 0.0 {
            break;
        }
        let point = eye + direction * (begin + 0.5 * step);
        let to_light = spot.position_radius.xyz - point;
        let distance = length(to_light);
        let toward = to_light / max(distance, 0.0001);
        var shape: vec3<f32>;
        if spot.falloff_cone_layer_near.z < 0.0 {
            shape = spot_cone(spot, -toward);
        } else {
            shape = spot_gobo(spot, point);
        }
        if all(shape <= vec3<f32>(0.0)) {
            continue;
        }
        if spot.shadow_layer_side_transition_far.x >= 0.0 {
            shape = shape * haze_shadow(spot, point);
        }
        let falloff = distance_falloff(distance, radius, spot.falloff_cone_layer_near.x);
        sum = sum + shape * falloff * length_inside;
    }
    return sum * spot.color_intensity.rgb * spot.color_intensity.w;
}

@fragment
fn fs_air(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    var colour = textureLoad(lit_buffer, at, 0).rgb;
    let depth = textureLoad(scene_depth, at, 0);
    let size = air.fog_base_steps_width_height.zw;
    let ndc = vec2<f32>(position.x / size.x * 2.0 - 1.0, 1.0 - position.y / size.y * 2.0);
    let ray = air.forward.xyz + air.right.xyz * ndc.x + air.up.xyz * ndc.y;
    let stretch = length(ray);
    let direction = ray / stretch;
    var reach = 1.0e9;
    var fogged_to = air.fog_start_end_exp_height_falloff.y;
    if depth > 0.0 {
        reach = air.eye_near.w / depth * stretch;
        fogged_to = reach;
    }
    if air.fog_colour_density.w > 0.0 {
        colour = mix(colour, air.fog_colour_density.rgb, fog_amount(direction, fogged_to));
    }
    for (var index = 0u; index < frame.counts.y; index = index + 1u) {
        let strength = air.haze[index / 4u][index % 4u];
        if strength > 0.0 {
            colour = colour + scattered(frame.spots[index], direction, reach) * strength;
        }
    }
    return vec4<f32>(colour, 1.0);
}
";

pub(super) struct AirPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

pub(super) fn needed(scene: &Scene3) -> bool {
    scene.fog.active() || scene.spots.iter().any(|spot| spot.haze > 0.0)
}

pub(super) fn pipeline(device: &wgpu::Device, frame_layout: &wgpu::BindGroupLayout) -> AirPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora air"),
        source: wgpu::ShaderSource::Wgsl([MESH_SHADER, AIR_SHADER].concat().into()),
    });
    let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora air"),
        entries: &[
            texture(3, wgpu::TextureSampleType::Float { filterable: false }),
            texture(4, wgpu::TextureSampleType::Depth),
            uniform_entry(5, UNIFORM_SIZE),
        ],
    });
    let pipeline = fullscreen_pipeline(
        device,
        &module,
        &[Some(frame_layout), Some(&layout)],
        ("vs_air", "fs_air"),
        LIGHT_FORMAT,
    );
    AirPipeline { pipeline, layout }
}

fn uniforms(scene: &Scene3, camera: &PerspectiveCamera, width: u32, height: u32) -> Vec<u8> {
    let [forward, right, up] = camera.rotation.axes();
    let half = (camera.fov.to_radians() / 2.0).tan();
    let aspect = f64::from(width) / f64::from(height);
    let eye = camera.location;
    let fog = scene.fog;
    let row = |v: [f64; 3], scale: f64, w: f64| {
        [v[0] * scale, v[1] * scale, v[2] * scale, w].map(|value| value as f32)
    };
    let mut values: Vec<f32> = [
        row(eye, 1.0, NEAR_PLANE),
        row(forward, 1.0, 0.0),
        row(right, half, 0.0),
        row(up, half / aspect, 0.0),
    ]
    .concat();
    values.extend(fog.color);
    values.push(fog.density);
    values.extend([
        fog.start as f32,
        fog.end as f32,
        fog.falloff_exp,
        (f64::from(fog.height_falloff) / CM_PER_M) as f32,
        fog.height_base as f32,
        HAZE_STEPS as f32,
        width as f32,
        height as f32,
    ]);
    values.extend((0..MAX_SPOTS).map(|index| {
        let per_metre = scene.spots.get(index).map_or(0.0, |spot| spot.haze);
        (f64::from(per_metre) / CM_PER_M) as f32
    }));
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

pub(super) struct AirPass<'a> {
    pub scene: &'a Scene3,
    pub camera: &'a PerspectiveCamera,
    pub size: (u32, u32),
    pub frame_group: &'a wgpu::BindGroup,
    pub lit: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    pub output: &'a wgpu::TextureView,
}

impl AirPipeline {
    pub(super) fn record(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        pass: AirPass<'_>,
    ) {
        let (width, height) = pass.size;
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("tickora air uniforms"),
            contents: &uniforms(pass.scene, pass.camera, width, height),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tickora air"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(pass.lit),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(pass.depth),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: buffer.as_entire_binding(),
                },
            ],
        });
        fullscreen_pass(
            encoder,
            "tickora air",
            pass.output,
            &self.pipeline,
            &[pass.frame_group, &group],
        );
    }
}
