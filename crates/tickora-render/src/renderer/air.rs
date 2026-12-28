use super::scratch::{Scratch, Slot};
use super::{
    LIGHT_FORMAT, Variant, filled, fullscreen_pass, fullscreen_pipeline, mesh_shader, uniform_entry,
};
use crate::atmosphere::{HAZE_STEPS, MAX_FOG_AREAS, farthest_first};
use crate::camera::{NEAR_PLANE, PerspectiveCamera};
use crate::light::CM_PER_M;
use crate::scene3::{MAX_SPOTS, Scene3};

const FOG_AREA_FLOATS: usize = 16;
const UNIFORM_SIZE: u64 =
    8 * 16 + MAX_SPOTS as u64 * 4 + (MAX_FOG_AREAS * FOG_AREA_FLOATS * 4) as u64;

const AIR_SHADER: &str = "
struct FogArea {
    min_start: vec4<f32>,
    max_end: vec4<f32>,
    colour_density: vec4<f32>,
    exp_backside: vec4<f32>,
}

struct Air {
    eye_near: vec4<f32>,
    forward: vec4<f32>,
    right_area_count: vec4<f32>,
    up: vec4<f32>,
    fog_colour_density: vec4<f32>,
    fog_start_end_exp_height_falloff: vec4<f32>,
    fog_base_steps_width_height: vec4<f32>,
    haze_tint_near: vec4<f32>,
    haze: array<vec4<f32>, 4>,
    areas: array<FogArea, 8>,
}

const FOG_HEIGHT_SAMPLES: i32 = 4;
const FAR_REACH: f32 = 60000.0;
const LEAST_SLOPE: f32 = 0.000001;
const HAZE_SOFT_FROM: f32 = 0.3;

@group(1) @binding(3) var lit_buffer: texture_2d<f32>;
@group(1) @binding(4) var scene_depth: texture_depth_2d;
@group(1) @binding(5) var<uniform> air: Air;
@group(1) @binding(6) var haze_buffer: texture_2d<f32>;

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
    let shadow = spot.shadow_layer_side_texel_far;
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
    return shadow_filter(shadow, uv, depth, 2);
}

fn cone_span(spot: Spot, origin: vec3<f32>, direction: vec3<f32>, span: vec2<f32>) -> vec2<f32> {
    let axis = spot.forward_cos_half.xyz;
    var cosine = spot.forward_cos_half.w;
    if spot.falloff_cone_layer_near.z >= 0.0 || spot.square_fade.x > 0.5 {
        let slope = 1.0 / max(cosine * cosine, 0.0001) - 1.0;
        cosine = 1.0 / sqrt(1.0 + 2.0 * slope);
    }
    let squared = cosine * cosine;
    let offset = origin - spot.position_radius.xyz;
    let along_ray = dot(direction, axis);
    let along_offset = dot(offset, axis);
    let a = along_ray * along_ray - squared;
    let b = along_ray * along_offset - squared * dot(direction, offset);
    let c = along_offset * along_offset - squared * dot(offset, offset);
    var cuts = array<f32, 4>(span.x, span.y, span.y, span.y);
    let discriminant = b * b - a * c;
    if abs(a) > 0.000001 && discriminant > 0.0 {
        let one = (-b - sqrt(discriminant)) / a;
        let other = (-b + sqrt(discriminant)) / a;
        cuts[1] = clamp(min(one, other), span.x, span.y);
        cuts[2] = clamp(max(one, other), span.x, span.y);
    } else if abs(a) <= 0.000001 && abs(b) > 0.000001 {
        cuts[1] = clamp(-c / (2.0 * b), span.x, span.y);
        cuts[2] = cuts[1];
    }
    var inside = vec2<f32>(span.y, span.x);
    for (var index = 0; index < 3; index = index + 1) {
        let begin = cuts[index];
        let end = cuts[index + 1];
        if end <= begin {
            continue;
        }
        let relative = offset + direction * (0.5 * (begin + end));
        let along = dot(relative, axis);
        if along > 0.0 && along * along >= squared * dot(relative, relative) {
            inside = vec2<f32>(min(inside.x, begin), max(inside.y, end));
        }
    }
    return inside;
}

fn haze_under_a_shade(spot: Spot, world: vec3<f32>) -> vec3<f32> {
    let clip = spot.view_projection * vec4<f32>(world, 1.0);
    if clip.w <= 0.0 {
        return vec3<f32>(0.0);
    }
    return vec3<f32>(1.0 - smoothstep(HAZE_SOFT_FROM, 1.0, length(clip.xy / clip.w)));
}

fn gathered(distance: f32) -> f32 {
    let near = air.haze_tint_near.w;
    if near <= 0.0 {
        return 1.0;
    }
    let share = near / max(distance, near);
    return share * share;
}

AIR_BOX_FUNCTIONS
fn scattered(spot: Spot, AIR_BOX_SLOT direction: vec3<f32>, reach: f32) -> vec3<f32> {
    let eye = air.eye_near.xyz;
    let radius = spot.position_radius.w;
    let offset = eye - spot.position_radius.xyz;
    let b = dot(offset, direction);
    let discriminant = b * b - (dot(offset, offset) - radius * radius);
    if discriminant <= 0.0 {
        return vec3<f32>(0.0);
    }
    let far = -b + sqrt(discriminant);
    if far <= 0.0 {
        return vec3<f32>(0.0);
    }
    var span = vec2<f32>(max(-b - sqrt(discriminant), 0.0), far);
    span = cone_span(spot, eye, direction, span);
    AIR_BOX_SPAN
    if min(span.y, reach) <= span.x {
        return vec3<f32>(0.0);
    }
    let steps = i32(air.fog_base_steps_width_height.y);
    let step = (span.y - span.x) / f32(steps);
    var clear = 1.0;
    if air.fog_colour_density.w > 0.0 {
        clear = 1.0 - saturate(fog_amount(direction, 0.5 * (span.x + min(span.y, reach))));
    }
    var sum = vec3<f32>(0.0);
    for (var index = 0; index < steps; index = index + 1) {
        let begin = span.x + step * f32(index);
        let length_inside = clamp(reach - begin, 0.0, step);
        if length_inside <= 0.0 {
            break;
        }
        let point = eye + direction * (begin + 0.5 * step);
        let to_light = spot.position_radius.xyz - point;
        let distance = length(to_light);
        let toward = to_light / max(distance, 0.0001);
        var shape: vec3<f32>;
        if spot.falloff_cone_layer_near.z >= 0.0 {
            shape = spot_gobo(spot, point);
        } else if spot.square_fade.z > 0.0 {
            shape = haze_under_a_shade(spot, point);
        } else if spot.square_fade.x > 0.5 {
            shape = spot_square(spot, point);
        } else {
            shape = spot_cone(spot, -toward);
        }
        if all(shape <= vec3<f32>(0.0)) {
            continue;
        }
        if spot.shadow_layer_side_texel_far.x >= 0.0 {
            let shadow = haze_shadow(spot, point);
            if spot.square_fade.y < 1.0 {
                shape = shape * mix(1.0, shadow, spot.square_fade.y);
            } else {
                shape = shape * shadow;
            }
        }
        let falloff = distance_falloff(distance, radius, spot.falloff_cone_layer_near.x) AIR_BOX_DIMS;
        sum = sum + shape * falloff * gathered(distance) * length_inside;
    }
    return sum * clear * spot.color_intensity.rgb * spot.color_intensity.w * air.haze_tint_near.rgb;
}

struct Seen {
    direction: vec3<f32>,
    reach: f32,
    surface: bool,
}

fn seen_through(at: vec2<i32>) -> Seen {
    let size = air.fog_base_steps_width_height.zw;
    let centre = vec2<f32>(at) + 0.5;
    let ndc = vec2<f32>(centre.x / size.x * 2.0 - 1.0, 1.0 - centre.y / size.y * 2.0);
    let ray = air.forward.xyz + air.right_area_count.xyz * ndc.x + air.up.xyz * ndc.y;
    let stretch = length(ray);
    let depth = textureLoad(scene_depth, at, 0);
    var reach = FAR_REACH;
    if depth > 0.0 {
        reach = min(air.eye_near.w / depth * stretch, FAR_REACH);
    }
    return Seen(ray / stretch, reach, depth > 0.0);
}

@fragment
fn fs_haze(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let last = vec2<i32>(air.fog_base_steps_width_height.zw) - 1;
    let seen = seen_through(min(vec2<i32>(position.xy) * 2, last));
    var sum = vec3<f32>(0.0);
    for (var index = 0u; index < frame.counts.y; index = index + 1u) {
        let strength = air.haze[index / 4u][index % 4u];
        if strength > 0.0 {
            sum = sum + scattered(frame.spots[index], AIR_BOX_INDEX seen.direction, seen.reach) * strength;
        }
    }
    return vec4<f32>(sum, seen.reach);
}

fn upsampled_haze(at: vec2<i32>, reach: f32) -> vec3<f32> {
    let last = vec2<i32>(textureDimensions(haze_buffer)) - 1;
    let base = at / 2;
    let part = vec2<f32>(at - base * 2) * 0.5;
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var y = 0; y < 2; y = y + 1) {
        for (var x = 0; x < 2; x = x + 1) {
            let sample = textureLoad(haze_buffer, min(base + vec2<i32>(x, y), last), 0);
            let across = select(1.0 - part.x, part.x, x == 1);
            let down = select(1.0 - part.y, part.y, y == 1);
            let near = exp(-abs(sample.a - reach) / (0.05 * reach + 10.0));
            let weight = across * down * (near + 0.0001);
            sum = sum + sample.rgb * weight;
            total = total + weight;
        }
    }
    return sum / total;
}

fn travelled(area: FogArea, slope: vec3<f32>, reach: f32) -> f32 {
    let one = (area.min_start.xyz - air.eye_near.xyz) / slope;
    let other = (area.max_end.xyz - air.eye_near.xyz) / slope;
    let low = min(one, other);
    let high = max(one, other);
    let entry = max(max(low.x, low.y), max(low.z, 0.0));
    let exit = min(high.x, min(high.y, high.z));
    if exit <= entry {
        return 0.0;
    }
    let last = select(reach, min(exit, reach), area.exp_backside.y > 0.0);
    return max(last - entry, 0.0);
}

fn through_areas(lit: vec3<f32>, seen: Seen) -> vec3<f32> {
    let facing = select(vec3<f32>(LEAST_SLOPE), vec3<f32>(-LEAST_SLOPE), seen.direction < vec3<f32>(0.0));
    let slope = select(seen.direction, facing, abs(seen.direction) < vec3<f32>(LEAST_SLOPE));
    var colour = lit;
    for (var index = 0; index < i32(air.right_area_count.w); index = index + 1) {
        let area = air.areas[index];
        let beyond = travelled(area, slope, seen.reach) - area.min_start.w;
        if beyond > 0.0 {
            let along = saturate(beyond / (area.max_end.w - area.min_start.w));
            let amount = raised(along, area.exp_backside.x) * area.colour_density.w;
            colour = mix(colour, area.colour_density.rgb, amount);
        }
    }
    return colour;
}

fn through_air(lit: vec3<f32>, seen: Seen, at: vec2<i32>) -> vec4<f32> {
    var colour = lit;
    if air.fog_colour_density.w > 0.0 {
        var fogged_to = seen.reach;
        if !seen.surface {
            fogged_to = air.fog_start_end_exp_height_falloff.y;
        }
        colour = mix(colour, air.fog_colour_density.rgb, fog_amount(seen.direction, fogged_to));
    }
    if air.forward.w > 0.0 {
        colour = colour + upsampled_haze(at, seen.reach);
    }
    return vec4<f32>(colour, 1.0);
}

@fragment
fn fs_air(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    return through_air(textureLoad(lit_buffer, at, 0).rgb, seen_through(at), at);
}

@fragment
fn fs_air_areas(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    let seen = seen_through(at);
    let lit = textureLoad(lit_buffer, at, 0).rgb;
    return through_air(through_areas(lit, seen), seen, at);
}
";

const BOX_SPAN: &str = "
fn box_span(slot: u32, origin: vec3<f32>, direction: vec3<f32>, span: vec2<f32>) -> vec2<f32> {
    let lamp_box = frame.boxes[slot];
    let place = vec4<f32>(origin, 1.0);
    let start = vec3<f32>(dot(lamp_box.row_x, place), dot(lamp_box.row_y, place), dot(lamp_box.row_z, place));
    let way = vec3<f32>(
        dot(lamp_box.row_x.xyz, direction),
        dot(lamp_box.row_y.xyz, direction),
        dot(lamp_box.row_z.xyz, direction),
    );
    let facing = select(vec3<f32>(LEAST_SLOPE), vec3<f32>(-LEAST_SLOPE), way < vec3<f32>(0.0));
    let slope = select(way, facing, abs(way) < vec3<f32>(LEAST_SLOPE));
    let one = (-lamp_box.half.xyz - start) / slope;
    let other = (lamp_box.half.xyz - start) / slope;
    let low = min(one, other);
    let high = max(one, other);
    return vec2<f32>(
        max(span.x, max(low.x, max(low.y, low.z))),
        min(span.y, min(high.x, min(high.y, high.z))),
    );
}
";

const WHERE_BOXES_GO: [(&str, &str); 5] = [
    ("AIR_BOX_FUNCTIONS", BOX_SPAN),
    ("AIR_BOX_SLOT", "slot: u32,"),
    (
        "AIR_BOX_SPAN",
        "if is_boxed(slot) { span = box_span(slot, eye, direction, span); }",
    ),
    ("AIR_BOX_DIMS", "* kept_of(slot, point)"),
    ("AIR_BOX_INDEX", "SPOT_SLOTS + index,"),
];

pub(super) const PIPELINES: u32 = 3;

pub(super) struct AirPipeline {
    haze: wgpu::RenderPipeline,
    haze_layout: wgpu::BindGroupLayout,
    combine: wgpu::RenderPipeline,
    combine_areas: wgpu::RenderPipeline,
    combine_layout: wgpu::BindGroupLayout,
}

fn hazy(scene: &Scene3) -> bool {
    scene.spots.iter().any(|spot| spot.haze > 0.0)
}

fn misty(scene: &Scene3) -> bool {
    scene.fog_areas.iter().any(|area| area.active())
}

pub(super) fn needed(scene: &Scene3) -> bool {
    scene.fog.active() || hazy(scene) || misty(scene)
}

pub(super) fn pipeline(
    device: &wgpu::Device,
    frame_layout: &wgpu::BindGroupLayout,
    boxed: bool,
) -> AirPipeline {
    let variant = Variant {
        boxed,
        ..Variant::PLAIN
    };
    let air = filled(AIR_SHADER.to_string(), &WHERE_BOXES_GO, boxed);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora air"),
        source: wgpu::ShaderSource::Wgsl([mesh_shader(variant), air].concat().into()),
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
    let group_layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tickora air"),
            entries,
        })
    };
    let lit = wgpu::TextureSampleType::Float { filterable: false };
    let haze_layout = group_layout(&[
        texture(4, wgpu::TextureSampleType::Depth),
        uniform_entry(5, UNIFORM_SIZE),
    ]);
    let combine_layout = group_layout(&[
        texture(3, lit),
        texture(4, wgpu::TextureSampleType::Depth),
        uniform_entry(5, UNIFORM_SIZE),
        texture(6, lit),
    ]);
    let build = |layout, fragment| {
        fullscreen_pipeline(
            device,
            &module,
            &[Some(frame_layout), Some(layout)],
            ("vs_air", fragment),
            LIGHT_FORMAT,
        )
    };
    AirPipeline {
        haze: build(&haze_layout, "fs_haze"),
        combine: build(&combine_layout, "fs_air"),
        combine_areas: build(&combine_layout, "fs_air_areas"),
        haze_layout,
        combine_layout,
    }
}

pub(super) fn uniforms(
    scene: &Scene3,
    camera: &PerspectiveCamera,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let [forward, right, up] = camera.rotation.axes();
    let half = (camera.fov.to_radians() / 2.0).tan();
    let aspect = f64::from(width) / f64::from(height);
    let eye = camera.location;
    let fog = scene.fog;
    let areas = farthest_first(&scene.fog_areas, eye);
    let row = |v: [f64; 3], scale: f64, w: f64| {
        [v[0] * scale, v[1] * scale, v[2] * scale, w].map(|value| value as f32)
    };
    let mut values: Vec<f32> = [
        row(eye, 1.0, NEAR_PLANE),
        row(forward, 1.0, f64::from(u8::from(hazy(scene)))),
        row(right, half, areas.len() as f64),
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
    values.extend(scene.post.haze.tint);
    values.push(scene.post.haze.near_cm);
    values.extend((0..MAX_SPOTS).map(|index| {
        let per_metre = scene.spots.get(index).map_or(0.0, |spot| spot.haze);
        (f64::from(per_metre) / CM_PER_M) as f32
    }));
    for area in &areas {
        values.extend(row(area.min, 1.0, area.start));
        values.extend(row(area.max, 1.0, area.end));
        values.extend(area.color);
        values.extend([
            area.density,
            area.falloff_exp,
            f32::from(u8::from(area.shows_backside(eye))),
            0.0,
            0.0,
        ]);
    }
    values.resize(UNIFORM_SIZE as usize / 4, 0.0);
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

pub(super) struct AirPass<'a> {
    pub scene: &'a Scene3,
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
        scratch: &Scratch,
        buffer: &wgpu::Buffer,
        encoder: &mut wgpu::CommandEncoder,
        pass: AirPass<'_>,
    ) {
        let (width, height) = pass.size;
        let entry = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let uniform_entry = || wgpu::BindGroupEntry {
            binding: 5,
            resource: buffer.as_entire_binding(),
        };
        let group = |layout, entries: &[wgpu::BindGroupEntry<'_>]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tickora air"),
                layout,
                entries,
            })
        };
        let haze_view = hazy(pass.scene)
            .then(|| scratch.view(device, Slot::Haze, (width.div_ceil(2), height.div_ceil(2))));
        if let Some(view) = &haze_view {
            let haze_group = group(&self.haze_layout, &[entry(4, pass.depth), uniform_entry()]);
            fullscreen_pass(
                encoder,
                "tickora haze",
                view,
                &self.haze,
                &[pass.frame_group, &haze_group],
            );
        }
        let combine_group = group(
            &self.combine_layout,
            &[
                entry(3, pass.lit),
                entry(4, pass.depth),
                uniform_entry(),
                entry(6, haze_view.as_ref().unwrap_or(pass.lit)),
            ],
        );
        fullscreen_pass(
            encoder,
            "tickora air",
            pass.output,
            if misty(pass.scene) {
                &self.combine_areas
            } else {
                &self.combine
            },
            &[pass.frame_group, &combine_group],
        );
    }
}
