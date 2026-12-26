use super::{LIGHT_FORMAT, fullscreen_pass, fullscreen_pipeline, uniform_entry};
use crate::atmosphere::Mirrors;
use crate::camera::{NEAR_PLANE, PerspectiveCamera};
use crate::scene3::Scene3;

const UNIFORM_SIZE: u64 = 5 * 16;

const MIRROR_SHADER: &str = "
struct Mirror {
    eye_near: vec4<f32>,
    forward_steps: vec4<f32>,
    right_reach: vec4<f32>,
    up_thick: vec4<f32>,
    size: vec4<f32>,
}

const FAR_ALONG: f32 = 60000.0;
const LEAST_SHARE: f32 = 0.002;
const START_CM: f32 = 2.0;
const LIFT_CM: f32 = 0.5;
const HALVINGS: i32 = 5;
const EDGE_SHARE: f32 = 0.06;
const FADE_FROM: f32 = 0.75;

@group(0) @binding(3) var lit_buffer: texture_2d<f32>;
@group(0) @binding(4) var scene_depth: texture_depth_2d;
@group(0) @binding(5) var<uniform> mirror: Mirror;

@vertex
fn vs_mirror(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index & 1u) * 4u) - 1.0;
    let y = f32((index >> 1u) * 4u) - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn along_at(at: vec2<i32>) -> f32 {
    let last = vec2<i32>(mirror.size.xy) - 1;
    let depth = textureLoad(scene_depth, clamp(at, vec2<i32>(0), last), 0);
    if depth <= 0.0 {
        return FAR_ALONG;
    }
    return min(mirror.eye_near.w / depth, FAR_ALONG);
}

fn point_at(at: vec2<i32>, along: f32) -> vec3<f32> {
    let centre = vec2<f32>(at) + 0.5;
    let ndc = vec2<f32>(centre.x / mirror.size.x * 2.0 - 1.0, 1.0 - centre.y / mirror.size.y * 2.0);
    let ray = mirror.forward_steps.xyz + mirror.right_reach.xyz * ndc.x + mirror.up_thick.xyz * ndc.y;
    return mirror.eye_near.xyz + ray * along;
}

fn nearer_step(at: vec2<i32>, step: vec2<i32>, here: vec3<f32>, along: f32) -> vec3<f32> {
    let after = along_at(at + step);
    let before = along_at(at - step);
    if abs(after - along) <= abs(before - along) {
        return point_at(at + step, after) - here;
    }
    return here - point_at(at - step, before);
}

fn on_screen(point: vec3<f32>) -> vec4<f32> {
    let from_eye = point - mirror.eye_near.xyz;
    let along = dot(from_eye, mirror.forward_steps.xyz);
    if along <= mirror.eye_near.w {
        return vec4<f32>(0.0);
    }
    let right = mirror.right_reach.xyz;
    let up = mirror.up_thick.xyz;
    let ndc = vec2<f32>(
        dot(from_eye, right) / (along * dot(right, right)),
        dot(from_eye, up) / (along * dot(up, up)),
    );
    if abs(ndc.x) >= 1.0 || abs(ndc.y) >= 1.0 {
        return vec4<f32>(0.0);
    }
    let pixel = vec2<f32>(0.5 + 0.5 * ndc.x, 0.5 - 0.5 * ndc.y) * mirror.size.xy;
    return vec4<f32>(pixel, along, 1.0);
}

fn behind(point: vec3<f32>) -> vec2<f32> {
    let seen = on_screen(point);
    if seen.w <= 0.0 {
        return vec2<f32>(0.0, 0.0);
    }
    return vec2<f32>(seen.z - along_at(vec2<i32>(seen.xy)), 1.0);
}

fn mirrored(at: vec2<i32>) -> vec3<f32> {
    let along = along_at(at);
    if along >= FAR_ALONG {
        return vec3<f32>(0.0);
    }
    let here = point_at(at, along);
    let across = nearer_step(at, vec2<i32>(1, 0), here, along);
    let down = nearer_step(at, vec2<i32>(0, 1), here, along);
    let to_eye = mirror.eye_near.xyz - here;
    var normal = normalize(cross(across, down));
    if dot(normal, to_eye) < 0.0 {
        normal = -normal;
    }
    let direction = reflect(-normalize(to_eye), normal);
    let start = here + normal * LIFT_CM;
    let steps = mirror.forward_steps.w;
    let reach = mirror.right_reach.w;
    var near = START_CM;
    for (var index = 1.0; index <= steps; index = index + 1.0) {
        let share = index / steps;
        let far = START_CM + reach * share * share;
        let found = behind(start + direction * far);
        if found.y <= 0.0 {
            return vec3<f32>(0.0);
        }
        if found.x > 0.0 && found.x < mirror.up_thick.w + (far - near) {
            var low = near;
            var high = far;
            for (var halving = 0; halving < HALVINGS; halving = halving + 1) {
                let middle = 0.5 * (low + high);
                let tried = behind(start + direction * middle);
                if tried.y > 0.0 && tried.x > 0.0 {
                    high = middle;
                } else {
                    low = middle;
                }
            }
            let seen = on_screen(start + direction * high);
            if seen.w <= 0.0 {
                return vec3<f32>(0.0);
            }
            let uv = seen.xy / mirror.size.xy;
            let margin = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
            let kept = smoothstep(0.0, EDGE_SHARE, margin) * (1.0 - smoothstep(FADE_FROM, 1.0, high / reach));
            return textureLoad(lit_buffer, vec2<i32>(seen.xy), 0).rgb * kept;
        }
        near = far;
    }
    return vec3<f32>(0.0);
}

@fragment
fn fs_mirror(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    let lit = textureLoad(lit_buffer, at, 0);
    let share = 1.0 - lit.a;
    if share <= LEAST_SHARE {
        return vec4<f32>(lit.rgb, 1.0);
    }
    return vec4<f32>(lit.rgb + mirrored(at) * saturate(share), 1.0);
}
";

pub(super) struct MirrorPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

pub(super) fn needed(scene: &Scene3) -> bool {
    scene.post.mirrors.active()
        && scene
            .materials
            .values()
            .any(|material| material.mirror > 0.0)
}

pub(super) fn pipeline(device: &wgpu::Device) -> MirrorPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora mirror"),
        source: wgpu::ShaderSource::Wgsl(MIRROR_SHADER.into()),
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
        label: Some("tickora mirror"),
        entries: &[
            texture(3, wgpu::TextureSampleType::Float { filterable: false }),
            texture(4, wgpu::TextureSampleType::Depth),
            uniform_entry(5, UNIFORM_SIZE),
        ],
    });
    MirrorPipeline {
        pipeline: fullscreen_pipeline(
            device,
            &module,
            &[Some(&layout)],
            ("vs_mirror", "fs_mirror"),
            LIGHT_FORMAT,
        ),
        layout,
    }
}

pub(super) fn uniforms(
    mirrors: Mirrors,
    camera: &PerspectiveCamera,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let [forward, right, up] = camera.rotation.axes();
    let half = (camera.fov.to_radians() / 2.0).tan();
    let aspect = f64::from(width) / f64::from(height);
    let row = |v: [f64; 3], scale: f64, w: f64| {
        [v[0] * scale, v[1] * scale, v[2] * scale, w].map(|value| value as f32)
    };
    [
        row(camera.location, 1.0, NEAR_PLANE),
        row(forward, 1.0, f64::from(mirrors.steps)),
        row(right, half, f64::from(mirrors.reach_cm)),
        row(up, half / aspect, f64::from(mirrors.thick_cm)),
        [width as f32, height as f32, 0.0, 0.0],
    ]
    .concat()
    .iter()
    .flat_map(|value| value.to_le_bytes())
    .collect()
}

pub(super) struct MirrorPass<'a> {
    pub buffer: &'a wgpu::Buffer,
    pub lit: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    pub output: &'a wgpu::TextureView,
}

impl MirrorPipeline {
    pub(super) fn record(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        pass: MirrorPass<'_>,
    ) {
        let entry = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tickora mirror"),
            layout: &self.layout,
            entries: &[
                entry(3, pass.lit),
                entry(4, pass.depth),
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: pass.buffer.as_entire_binding(),
                },
            ],
        });
        fullscreen_pass(
            encoder,
            "tickora mirror",
            pass.output,
            &self.pipeline,
            &[&group],
        );
    }
}
