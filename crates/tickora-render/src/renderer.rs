use std::collections::HashMap;
use std::str::FromStr;
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::Instant;

use wgpu::util::DeviceExt;

use crate::ambient::AMBIENT_BYTES_SIZE;
use crate::atmosphere::Post;
use crate::camera::{OrthoCamera, PerspectiveCamera};
use crate::image::Image;
use crate::lamp_box::LAMP_BOX_BYTES_SIZE;
use crate::light::RasterBias;
use crate::scene::{Layout, PixelRect, Scene, ViewMode};
use crate::scene3::{self, Scene3};
use crate::texture::{self, Content, Sampling};
use crate::tone::{self, Display};
use crate::{MIN_SIZE, MOST_PIXELS};

mod ahead;
mod air;
mod blocks;
mod cost;
mod device;
mod geometry;
mod ground;
mod inspect;
mod layers;
#[cfg(test)]
mod light_work;
mod mirror;
mod packed;
mod pages;
mod post;
mod relief;
mod scratch;
mod shade;
mod shelf;
mod sight;
mod skipped;
mod smooth;
mod ssao;
mod stains;
mod stream;
mod stretch;
mod timer;
mod uniforms;

use uniforms::{Uniform, Uniforms};
mod window;

pub use ahead::Needs;
pub use cost::FrameCost;
pub use device::GraphicsDevice;
pub use ground::Ground;
pub use inspect::{Inspector, Lines, layer_color};
pub use skipped::{CULLS, skipped};
pub use timer::{Effect, EffectCost};
pub use window::{OffscreenSurface, Presented, WindowSurface, surface_size};

pub const ADAPTER_ENV: &str = "TICKORA_ADAPTER";

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const LIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const OPEN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;
const OPEN_HALF_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Uint;
const HALF_DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const TONE_UNIFORM_SIZE: u64 = 16;
const VERTEX_SIZE: u64 = 12;
const FRAME_UNIFORM_SIZE: u64 = 64 + (scene3::LIGHT_BYTES_SIZE + LAMP_BOX_BYTES_SIZE) as u64;

const SHADER: &str = "
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) color: vec4<f32>,
}

@vertex
fn vs(@location(0) position: vec2<f32>, @location(1) color: vec4<f32>) -> Out {
    return Out(vec4<f32>(position, 0.0, 1.0), color);
}

@fragment
fn fs(input: Out) -> @location(0) vec4<f32> {
    return input.color;
}
";

const PLACE_SHADER: &str = "
struct Place {
    row_x: vec4<f32>,
    row_y: vec4<f32>,
    row_z: vec4<f32>,
}

fn along(row: vec4<f32>, direction: vec3<f32>) -> f32 {
    return row.x * direction.x + row.y * direction.y + row.z * direction.z;
}

fn turned(place: Place, direction: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        along(place.row_x, direction),
        along(place.row_y, direction),
        along(place.row_z, direction),
    );
}

fn placed(place: Place, position: vec3<f32>) -> vec3<f32> {
    return turned(place, position) + vec3<f32>(place.row_x.w, place.row_y.w, place.row_z.w);
}

fn straightened(place: Place, normal: vec3<f32>) -> vec3<f32> {
    let direction = turned(place, normal);
    let size = length(direction);
    if size > 0.0 {
        return direction / size;
    }
    return normal;
}
";

const MESH_SHADER: &str = "
const CONTENT_GAMMA: f32 = 2.2;

struct Light {
    position_radius: vec4<f32>,
    color_intensity: vec4<f32>,
    falloff: vec4<f32>,
    specular: vec4<f32>,
}

struct Spot {
    view_projection: mat4x4<f32>,
    position_radius: vec4<f32>,
    color_intensity: vec4<f32>,
    forward_cos_half: vec4<f32>,
    falloff_cone_layer_near: vec4<f32>,
    specular: vec4<f32>,
    shadow_layer_side_texel_far: vec4<f32>,
    square_fade: vec4<f32>,
    near_soft: vec4<f32>,
}

BOX_STRUCT
struct Frame {
    view_projection: mat4x4<f32>,
    camera_offset_texels: vec4<f32>,
    ambient: vec4<f32>,
    counts: vec4<u32>,
    lights: array<Light, 16>,
    spots: array<Spot, 16>,
    BOX_FIELDS
}

struct AmbientProbe {
    light: array<vec4<f32>, 9>,
}

struct Indirect {
    sky: vec4<f32>,
    ground: vec4<f32>,
    slab_origin: vec4<f32>,
    slabs_per_cm: vec4<f32>,
    slabs: array<vec4<u32>, 144>,
    probes: array<AmbientProbe, 96>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var gobos: texture_2d_array<f32>;
@group(0) @binding(2) var shadow_maps: texture_depth_2d_array;
@group(0) @binding(3) var<uniform> indirect: Indirect;
@group(0) @binding(4) var shadow_sampler: sampler_comparison;
@group(1) @binding(0) var albedo: texture_2d<f32>;
@group(1) @binding(1) var albedo_sampler: sampler;
@group(1) @binding(2) var normal_map: texture_2d<f32>;
@group(1) @binding(3) var surface_map: texture_2d<f32>;
@group(1) @binding(4) var glow_map: texture_2d<f32>;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) @interpolate(flat) specular_power: vec4<f32>,
    @location(7) @interpolate(flat) surface: vec4<f32>,
    @location(8) @interpolate(flat) glow_cut: vec4<f32>,
}

@vertex
fn vs(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) specular_power: vec4<f32>,
    @location(6) row_x: vec4<f32>,
    @location(7) row_y: vec4<f32>,
    @location(8) row_z: vec4<f32>,
    @location(10) surface: vec4<f32>,
    @location(11) glow_cut: vec4<f32>,
    @location(12) tint: vec4<f32>,
    @location(13) paint: vec4<f32>,
) -> Out {
    let place = Place(row_x, row_y, row_z);
    let world = placed(place, position);
    var out: Out;
    out.position = frame.view_projection * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = straightened(place, normal);
    out.uv = uv;
    out.color = painted(color, tint, paint, glow_cut.w);
    out.specular_power = specular_power;
    out.surface = surface;
    out.glow_cut = glow_cut;
    return out;
}

fn decoded(uv: vec2<f32>) -> vec3<f32> {
    let texel = textureSample(albedo, albedo_sampler, uv);
    return pow(texel.rgb, vec3<f32>(CONTENT_GAMMA));
}

@fragment
fn fs_unlit(input: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(input.color.rgb * decoded(input.uv), 1.0);
}

fn raised(base: f32, power: f32) -> f32 {
    if base <= 0.0 {
        return 0.0;
    }
    return pow(base, power);
}

fn distance_falloff(distance: f32, radius: f32, power: f32) -> f32 {
    return raised(1.0 - distance / radius, power);
}

fn near_share(distance: f32, near_soft: f32) -> f32 {
    if near_soft <= 0.0 {
        return 1.0;
    }
    let away = distance * distance;
    return away / (away + near_soft * near_soft);
}

BOX_FUNCTIONS
fn spot_form(spot: Spot, off_centre: f32) -> vec3<f32> {
    let shade = spot.square_fade.z;
    if shade > 0.0 {
        if off_centre >= 1.0 {
            return vec3<f32>(0.0);
        }
        let within = mix(raised(1.0 - off_centre, spot.falloff_cone_layer_near.y), 1.0, spot.square_fade.w);
        return vec3<f32>((1.0 - smoothstep(1.0 - shade, 1.0, off_centre)) * within);
    }
    return vec3<f32>(raised(1.0 - off_centre, spot.falloff_cone_layer_near.y));
}

fn spot_cone(spot: Spot, from_light: vec3<f32>) -> vec3<f32> {
    let cos_theta = dot(from_light, spot.forward_cos_half.xyz);
    let t = saturate((1.0 - cos_theta) / (1.0 - spot.forward_cos_half.w));
    return spot_form(spot, sqrt(t));
}

fn spot_square(spot: Spot, world: vec3<f32>) -> vec3<f32> {
    let clip = spot.view_projection * vec4<f32>(world, 1.0);
    if clip.w <= 0.0 {
        return vec3<f32>(0.0);
    }
    return spot_form(spot, length(clip.xy / clip.w));
}

fn filter_below(texels: vec3<f32>, reach: f32) -> vec3<f32> {
    let part = clamp(texels / reach, vec3<f32>(-1.0), vec3<f32>(1.0));
    if reach < 1.0 {
        return 0.5 + 0.5 * part;
    }
    return 0.5 + part - 0.5 * part * abs(part);
}

fn pair_weights(from_receiver: f32, reach: f32) -> vec2<f32> {
    let below = filter_below(from_receiver + vec3<f32>(0.0, 1.0, 2.0), reach);
    return below.yz - below.xy;
}

fn shadow_filter(shadow: vec4<f32>, uv: vec2<f32>, depth: f32, kernel: i32) -> f32 {
    let layer = i32(shadow.x);
    let texel = uv * shadow.y;
    let reach = 0.5 * f32(kernel - 1);
    let first = floor(texel - reach);
    let last_pair = shadow.y - 2.0;
    let texel_uv = 1.0 / f32(textureDimensions(shadow_maps).x);
    var lit = 0.0;
    for (var row = first.y; row < first.y + f32(kernel); row = row + 2.0) {
        let down = pair_weights(row - texel.y, reach);
        for (var column = first.x; column < first.x + f32(kernel); column = column + 2.0) {
            let across = pair_weights(column - texel.x, reach);
            let between = clamp(vec2<f32>(column, row), vec2<f32>(0.0), vec2<f32>(last_pair)) + 1.0;
            let taps = textureGatherCompare(shadow_maps, shadow_sampler, between * texel_uv, layer, depth);
            lit = lit + down.x * dot(across, taps.wz) + down.y * dot(across, taps.xy);
        }
    }
    return lit;
}

fn spot_shadow(spot: Spot, world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let shadow = spot.shadow_layer_side_texel_far;
    let forward = spot.forward_cos_half.xyz;
    let texel_cm = shadow.z * max(dot(world - spot.position_radius.xyz, forward), 0.0);
    let facing = dot(normal, forward);
    let sideways = sqrt(max(1.0 - facing * facing, 0.0));
    let receiver = world + normal * (frame.camera_offset_texels.w * texel_cm * sideways);
    let clip = spot.view_projection * vec4<f32>(receiver, 1.0);
    if clip.w <= 0.0 {
        return 1.0;
    }
    let ndc = clip.xy / clip.w;
    if abs(ndc.x) > 1.0 || abs(ndc.y) > 1.0 {
        return 1.0;
    }
    let uv = vec2<f32>(0.5 + 0.5 * ndc.x, 0.5 - 0.5 * ndc.y);
    let near = spot.falloff_cone_layer_near.w;
    let far = shadow.w;
    let distance = dot(receiver - spot.position_radius.xyz, forward);
    let depth = far / (far - near) * (1.0 - near / distance);
    return shadow_filter(shadow, uv, depth, i32(frame.counts.z));
}

fn blinn_phong(normal: vec3<f32>, direction: vec3<f32>, to_camera: vec3<f32>, power: f32) -> f32 {
    let half = normalize(direction + to_camera);
    return raised(saturate(dot(normal, half)), power);
}

fn spot_gobo(spot: Spot, world: vec3<f32>) -> vec3<f32> {
    let clip = spot.view_projection * vec4<f32>(world, 1.0);
    if clip.w <= 0.0 {
        return vec3<f32>(0.0);
    }
    let ndc = clip.xy / clip.w;
    if abs(ndc.x) > 1.0 || abs(ndc.y) > 1.0 {
        return vec3<f32>(0.0);
    }
    let size = textureDimensions(gobos);
    let uv = vec2<f32>(0.5 + 0.5 * ndc.x, 0.5 - 0.5 * ndc.y);
    let texel = min(vec2<u32>(uv * vec2<f32>(size)), size - vec2<u32>(1u));
    let layer = i32(spot.falloff_cone_layer_near.z);
    return pow(textureLoad(gobos, texel, layer, 0).rgb, vec3<f32>(CONTENT_GAMMA));
}

fn mirrored_start(input: Out, normal: vec3<f32>) -> vec3<f32> {
    if input.surface.y <= 0.0 {
        return vec3<f32>(0.0);
    }
    let to_camera = normalize(frame.camera_offset_texels.xyz - input.world);
    return starting_light(input.world, mirrored_direction(normal, to_camera, input.surface.y));
}

struct Skin {
    base: vec3<f32>,
    cover: f32,
    data: vec4<f32>,
    glowing: vec3<f32>,
}

fn lit(input: Out, normal: vec3<f32>, geometric: vec3<f32>, start: vec3<f32>, mirror_start: vec3<f32>) -> vec4<f32> {
    let texel = textureSample(albedo, albedo_sampler, input.uv);
    let data = textureSample(surface_map, albedo_sampler, input.uv);
    let glowing = textureSample(glow_map, albedo_sampler, input.uv).rgb;
    let skin = Skin(pow(texel.rgb, vec3<f32>(CONTENT_GAMMA)), texel.a, data, glowing);
    return lit_skin(input, skin, normal, geometric, start, mirror_start);
}

fn lit_skin(input: Out, skin: Skin, normal: vec3<f32>, geometric: vec3<f32>, start: vec3<f32>, mirror_start: vec3<f32>) -> vec4<f32> {
    let spread = normal_spread(normal);
    if skin.cover * input.color.a < input.glow_cut.w {
        discard;
    }
    let base = skin.base;
    let left = shine_left(input.color.a, input.glow_cut.w);
    let shine = input.specular_power.rgb * left;
    let shiny = any(shine > vec3<f32>(0.0));
    let is_surface = input.surface.y > 0.0;
    let power = exp2(input.specular_power.w * 10.0) + 1.0;
    let to_camera = normalize(frame.camera_offset_texels.xyz - input.world);
    var shade: Shade;
    var corners = 1.0;
    if is_surface {
        let numbers = vec4<f32>(input.surface.xy, input.surface.z * left, input.surface.w);
        shade = shade_of(numbers, skin.data, input.color.rgb * base, normal, to_camera, spread);
        corners = shade.corners;
    }
    OPENNESS
    var light = start * corners OPEN_START;
    let mirror_light = mirror_start * corners OPEN_START;
    var specular = vec3<f32>(0.0);
    var still = 0.0;
    if is_surface && !shiny {
        still = saturate(input.specular_power.w);
    }
    for (var index = 0u; index < frame.counts.x; index = index + 1u) {
        BOX_SKIPS_POINT
        let source = frame.lights[index];
        let to_light = source.position_radius.xyz - input.world;
        let distance = length(to_light);
        if distance < source.position_radius.w {
            let direction = to_light / max(distance, 0.0001);
            let falloff = distance_falloff(distance, source.position_radius.w, source.falloff.x) OPEN_POINT BOX_DIMS;
            let lambert = max(dot(normal, direction), 0.0);
            light = light + source.color_intensity.rgb * source.color_intensity.w * lambert * falloff;
            if shiny {
                let highlight = blinn_phong(normal, direction, to_camera, power) * falloff;
                specular = specular + source.specular.rgb * source.color_intensity.w * shine * highlight;
            }
            if is_surface {
                specular = specular + source.specular.rgb * source.color_intensity.w * falloff
                    * mix(highlight(shade, normal, direction, to_camera), lamp_image(shade, normal, direction, to_camera), still);
            }
        }
    }
    for (var index = 0u; index < frame.counts.y; index = index + 1u) {
        BOX_SKIPS_SPOT
        let spot = frame.spots[index];
        let to_light = spot.position_radius.xyz - input.world;
        let distance = length(to_light);
        let direction = to_light / max(distance, 0.0001);
        if distance >= spot.position_radius.w {
            continue;
        }
        let falloff = distance_falloff(distance, spot.position_radius.w, spot.falloff_cone_layer_near.x)
            * near_share(distance, spot.near_soft.x) BOX_DIMS;
        let lambert = max(dot(normal, direction), 0.0);
        var shape: vec3<f32>;
        if spot.falloff_cone_layer_near.z >= 0.0 {
            shape = spot_gobo(spot, input.world);
        } else if spot.square_fade.x > 0.5 {
            shape = spot_square(spot, input.world);
        } else {
            shape = spot_cone(spot, -direction);
        }
        if all(shape <= vec3<f32>(0.0)) {
            continue;
        }
        if spot.shadow_layer_side_texel_far.x >= 0.0 && (shiny || lambert > 0.0) {
            let shadow = spot_shadow(spot, input.world, geometric);
            if spot.square_fade.y < 1.0 {
                shape = shape * mix(1.0, shadow, spot.square_fade.y);
            } else {
                shape = shape * shadow;
            }
        }
        OPEN_SPOT
        light = light + spot.color_intensity.rgb * spot.color_intensity.w * lambert * falloff * shape;
        if shiny {
            let highlight = blinn_phong(normal, direction, to_camera, power) * falloff;
            specular = specular + spot.specular.rgb * spot.color_intensity.w * shine * highlight * shape;
        }
        if is_surface {
            specular = specular + spot.specular.rgb * spot.color_intensity.w * falloff * shape
                * mix(highlight(shade, normal, direction, to_camera), lamp_image(shade, normal, direction, to_camera), still);
        }
    }
    var colour = input.color.rgb * base * light;
    if shiny {
        colour = colour + specular;
    }
    if is_surface {
        colour = shade.matte * light + shade.mirror * mirror_light + specular;
    }
    colour = colour + input.glow_cut.rgb * pow(skin.glowing, vec3<f32>(CONTENT_GAMMA));
    var kept = 1.0;
    if is_surface && !shiny {
        kept = 1.0 - input.specular_power.w * max(shade.mirror.r, max(shade.mirror.g, shade.mirror.b));
    }
    return vec4<f32>(min(colour, vec3<f32>(MOST_LIGHT)), kept);
}

@fragment
fn fs_lit(input: Out) -> @location(0) vec4<f32> {
    let normal = normalize(input.normal);
    return lit(input, normal, normal, frame.ambient.rgb, frame.ambient.rgb);
}

fn probe_corner(index: u32, first: u32) -> vec3<f32> {
    return vec3<f32>(
        indirect.probes[index].light[first].w,
        indirect.probes[index].light[first + 1u].w,
        indirect.probes[index].light[first + 2u].w,
    );
}

fn probe_light(index: u32, n: vec3<f32>) -> vec3<f32> {
    return indirect.probes[index].light[0].rgb
        + indirect.probes[index].light[1].rgb * n.y
        + indirect.probes[index].light[2].rgb * n.z
        + indirect.probes[index].light[3].rgb * n.x
        + indirect.probes[index].light[4].rgb * (n.x * n.y)
        + indirect.probes[index].light[5].rgb * (n.y * n.z)
        + indirect.probes[index].light[6].rgb * (3.0 * n.z * n.z - 1.0)
        + indirect.probes[index].light[7].rgb * (n.x * n.z)
        + indirect.probes[index].light[8].rgb * (n.x * n.x - n.y * n.y);
}

fn probes_near(point: vec3<f32>) -> vec3<u32> {
    let place = (point - indirect.slab_origin.xyz) * indirect.slabs_per_cm.xyz;
    let slab = vec3<u32>(clamp(place, vec3<f32>(0.0), vec3<f32>(47.0)));
    return indirect.slabs[slab.x].xyz
        & indirect.slabs[48u + slab.y].xyz
        & indirect.slabs[96u + slab.z].xyz;
}

fn starting_light(point: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let near_probes = probes_near(point);
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var word = 0u; word < 3u; word = word + 1u) {
        var bits = near_probes[word];
        while bits != 0u {
            let index = word * 32u + firstTrailingBit(bits);
            bits = bits & (bits - 1u);
            let away = abs(point - probe_corner(index, 0u));
            let inside = (probe_corner(index, 3u) - away) * indirect.probes[index].light[6].w;
            if all(inside > vec3<f32>(0.0)) {
                let near = min(inside, vec3<f32>(1.0));
                let weight = near.x * near.y * near.z;
                sum = sum + probe_light(index, normal) * weight;
                total = total + weight;
            }
        }
    }
    let open = mix(indirect.ground.rgb, indirect.sky.rgb, 0.5 + 0.5 * normal.z);
    if total <= 0.0 {
        return frame.ambient.rgb + open;
    }
    let covered = max(sum / total, vec3<f32>(0.0));
    return frame.ambient.rgb + mix(open, covered, min(4.0 * total, 1.0));
}

@fragment
fn fs_lit_probed(input: Out) -> @location(0) vec4<f32> {
    let normal = normalize(input.normal);
    return lit(input, normal, normal, starting_light(input.world, normal), mirrored_start(input, normal));
}

struct Bumped {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) @interpolate(flat) specular_power: vec4<f32>,
    @location(5) tangent: vec3<f32>,
    @location(6) bitangent: vec3<f32>,
    @location(7) @interpolate(flat) surface: vec4<f32>,
    @location(8) @interpolate(flat) glow_cut: vec4<f32>,
}

@vertex
fn vs_bumped(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) specular_power: vec4<f32>,
    @location(5) tangent: vec4<f32>,
    @location(6) row_x: vec4<f32>,
    @location(7) row_y: vec4<f32>,
    @location(8) row_z: vec4<f32>,
    @location(9) bump_hand: vec4<f32>,
    @location(10) surface: vec4<f32>,
    @location(11) glow_cut: vec4<f32>,
    @location(12) tint: vec4<f32>,
    @location(13) paint: vec4<f32>,
) -> Bumped {
    let place = Place(row_x, row_y, row_z);
    let world = placed(place, position);
    let raised_tangent = turned(place, tangent.xyz) * bump_hand.x;
    var out: Bumped;
    out.position = frame.view_projection * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = straightened(place, normal);
    out.uv = uv;
    out.color = painted(color, tint, paint, glow_cut.w);
    out.specular_power = specular_power;
    out.surface = surface;
    out.glow_cut = glow_cut;
    out.tangent = raised_tangent;
    out.bitangent = cross(out.normal, raised_tangent) * tangent.w * bump_hand.y;
    return out;
}

fn bent_normal(input: Bumped, geometric: vec3<f32>) -> vec3<f32> {
    let texel = textureSample(normal_map, albedo_sampler, input.uv).xyz * 2.0 - 1.0;
    let bent = input.tangent * texel.x + input.bitangent * texel.y + geometric * texel.z;
    if dot(bent, bent) > 0.000001 {
        return normalize(bent);
    }
    return geometric;
}

fn surface(input: Bumped) -> Out {
    return Out(
        input.position,
        input.world,
        input.normal,
        input.uv,
        input.color,
        input.specular_power,
        input.surface,
        input.glow_cut,
    );
}

@fragment
fn fs_lit_bumped(input: Bumped) -> @location(0) vec4<f32> {
    let geometric = normalize(input.normal);
    let normal = bent_normal(input, geometric);
    return lit(surface(input), normal, geometric, frame.ambient.rgb, frame.ambient.rgb);
}

@fragment
fn fs_lit_bumped_probed(input: Bumped) -> @location(0) vec4<f32> {
    let geometric = normalize(input.normal);
    let normal = bent_normal(input, geometric);
    let plain = surface(input);
    return lit(plain, normal, geometric, starting_light(input.world, normal), mirrored_start(plain, normal));
}
";

const OPENNESS_BINDING: &str = "
@group(2) @binding(0) var open_buffer: texture_2d<f32>;
";

const WHERE_OCCLUSION_GOES: [(&str, &str); 4] = [
    (
        "OPENNESS",
        "let open = textureLoad(open_buffer, vec2<i32>(input.position.xy), 0).x;",
    ),
    ("OPEN_START", "* open"),
    ("OPEN_POINT", "* mix(1.0, open, source.falloff.y)"),
    (
        "OPEN_SPOT",
        "shape = shape * mix(1.0, open, spot.specular.w);",
    ),
];

const LAMP_BOX_STRUCT: &str = "
const SPOT_SLOTS: u32 = 16u;

struct LampBox {
    row_x: vec4<f32>,
    row_y: vec4<f32>,
    row_z: vec4<f32>,
    half: vec4<f32>,
}
";

const LAMP_BOX_FUNCTIONS: &str = "
fn is_boxed(slot: u32) -> bool {
    return (frame.boxed.x & (1u << slot)) != 0u;
}

fn kept_of(slot: u32, world: vec3<f32>) -> f32 {
    if is_boxed(slot) {
        return kept_in_box(slot, world);
    }
    return 1.0;
}

fn kept_in_box(slot: u32, world: vec3<f32>) -> f32 {
    let lamp_box = frame.boxes[slot];
    let place = vec4<f32>(world, 1.0);
    let away = abs(vec3<f32>(
        dot(lamp_box.row_x, place),
        dot(lamp_box.row_y, place),
        dot(lamp_box.row_z, place),
    ));
    let inside = saturate(lamp_box.half.xyz - away);
    let share = inside * inside * (3.0 - 2.0 * inside);
    return share.x * share.y * share.z;
}
";

const WHERE_BOXES_GO: [(&str, &str); 6] = [
    ("BOX_STRUCT", LAMP_BOX_STRUCT),
    ("BOX_FIELDS", "boxed: vec4<u32>, boxes: array<LampBox, 32>,"),
    ("BOX_FUNCTIONS", LAMP_BOX_FUNCTIONS),
    (
        "BOX_SKIPS_POINT",
        "let kept = kept_of(index, input.world); if kept <= 0.0 { continue; }",
    ),
    (
        "BOX_SKIPS_SPOT",
        "let kept = kept_of(SPOT_SLOTS + index, input.world); if kept <= 0.0 { continue; }",
    ),
    ("BOX_DIMS", "* kept"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Variant {
    occluded: bool,
    boxed: bool,
}

impl Variant {
    const COUNT: usize = 4;
    const PLAIN: Variant = Variant {
        occluded: false,
        boxed: false,
    };

    fn index(self) -> usize {
        usize::from(self.occluded) + 2 * usize::from(self.boxed)
    }
}

fn filled(source: String, marks: &[(&str, &str)], shown: bool) -> String {
    marks.iter().fold(source, |source, (mark, code)| {
        source.replace(mark, if shown { code } else { "" })
    })
}

fn mesh_shader(variant: Variant) -> String {
    let binding = if variant.occluded {
        OPENNESS_BINDING
    } else {
        ""
    };
    let source = [
        PLACE_SHADER,
        MESH_SHADER,
        shade::SURFACE_FUNCTIONS,
        layers::PAINT_FUNCTIONS,
        binding,
    ]
    .concat();
    let source = filled(source, &WHERE_OCCLUSION_GOES, variant.occluded);
    filled(source, &WHERE_BOXES_GO, variant.boxed)
}

const SHADOW_SHADER: &str = "
@vertex
fn vs(
    @location(0) position: vec3<f32>,
    @location(1) row_x: vec4<f32>,
    @location(2) row_y: vec4<f32>,
    @location(3) row_z: vec4<f32>,
    @location(4) light_x: vec4<f32>,
    @location(5) light_y: vec4<f32>,
    @location(6) light_z: vec4<f32>,
    @location(7) light_w: vec4<f32>,
) -> @builtin(position) vec4<f32> {
    let world = vec4<f32>(placed(Place(row_x, row_y, row_z), position), 1.0);
    return vec4<f32>(dot(light_x, world), dot(light_y, world), dot(light_z, world), dot(light_w, world));
}
";

const TRIANGLES: wgpu::PrimitiveTopology = wgpu::PrimitiveTopology::TriangleList;
const LINES: wgpu::PrimitiveTopology = wgpu::PrimitiveTopology::LineList;

const TONE_SHADER: &str = "
const A: f32 = 0.15;
const B: f32 = 0.50;
const C: f32 = 0.10;
const D: f32 = 0.20;
const E: f32 = 0.02;
const F: f32 = 0.30;

struct Tone {
    exposure_white_gamma_curve: vec4<f32>,
}

@group(0) @binding(0) var light_buffer: texture_2d<f32>;
@group(0) @binding(1) var<uniform> tone: Tone;

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index & 1u) * 4u) - 1.0;
    let y = f32((index >> 1u) * 4u) - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn hable(x: vec3<f32>) -> vec3<f32> {
    return (x * (A * x + C * B) + D * E) / (x * (A * x + B) + D * F) - E / F;
}

@fragment
fn fs(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let settings = tone.exposure_white_gamma_curve;
    var colour = textureLoad(light_buffer, vec2<i32>(position.xy), 0).rgb;
    let srgb = settings.w > 1.5;
    if settings.w > 0.5 {
        colour = hable(colour * settings.x) / hable(vec3<f32>(settings.y));
    }
    return vec4<f32>(encoded(colour, settings.z, srgb), 1.0);
}
";

pub(crate) const ENCODE_FUNCTION: &str = "
fn encoded(colour: vec3<f32>, gamma: f32, srgb: bool) -> vec3<f32> {
    let held = saturate(colour);
    if srgb {
        let low = held * 12.92;
        let high = 1.055 * pow(held, vec3<f32>(1.0 / 2.4)) - 0.055;
        let display = select(high, low, held <= vec3<f32>(0.0031308));
        return pow(display, vec3<f32>(2.2 / gamma));
    }
    return pow(held, vec3<f32>(1.0 / gamma));
}
";

struct Surfaced {
    group: wgpu::BindGroup,
    held: shelf::Held,
}

type TextureOf<'a> = dyn FnMut(shade::Pictures<'_>) -> wgpu::BindGroup + 'a;

struct Frame3<'a> {
    scene: &'a Scene3,
    camera: &'a PerspectiveCamera,
    view_mode: ViewMode,
    display: &'a Display,
    width: u32,
    height: u32,
    output: &'a wgpu::TextureView,
    tone: &'a TonePipeline,
    ground: Option<&'a Ground>,
    timer: &'a timer::Timer,
    cost: &'a mut FrameCost,
}

struct TonePipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    grade: post::GradePipeline,
    graded: OnceLock<post::GradePipeline>,
    format: wgpu::TextureFormat,
    smooth: OnceLock<smooth::SmoothPipeline>,
    stretch: OnceLock<stretch::StretchPipeline>,
}

impl TonePipeline {
    fn graded(&self, device: &wgpu::Device, cost: &mut FrameCost) -> &post::GradePipeline {
        self.graded.get_or_init(|| {
            let _building = device::lock_building();
            let start = Instant::now();
            let built = post::grade_pipeline(device, self.format, true);
            cost.pipelines_created += 1;
            cost.pipelines_ms += cost::milliseconds(start);
            built
        })
    }
}

struct LitPipelines {
    plain: wgpu::RenderPipeline,
    bumped: wgpu::RenderPipeline,
}

struct MeshPipelines {
    lit: LitPipelines,
    probed: LitPipelines,
    occluded: OccludedPipelines,
    boxed: OnceLock<BothLit>,
    layered: layers::LayeredPipelines,
    relief: relief::ReliefPipelines,
    bumped_texture_layout: wgpu::BindGroupLayout,
    frame_layout: wgpu::BindGroupLayout,
    shadow_sampler: wgpu::Sampler,
    texture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    white: Image,
    triangles: wgpu::RenderPipeline,
    lines: wgpu::RenderPipeline,
    shadow: ShadowPipelines,
}

struct OccludedPipelines {
    openness_layout: wgpu::BindGroupLayout,
    built: [OnceLock<BothLit>; 2],
    passes: OnceLock<ssao::SsaoPipelines>,
}

struct BothLit {
    lit: LitPipelines,
    probed: LitPipelines,
}

impl BothLit {
    fn of(&self, probed: bool) -> &LitPipelines {
        if probed { &self.probed } else { &self.lit }
    }
}

impl MeshPipelines {
    fn lit_as(
        &self,
        device: &wgpu::Device,
        variant: Variant,
        probed: bool,
        cost: &mut FrameCost,
    ) -> &LitPipelines {
        let built = match variant {
            Variant::PLAIN if probed => return &self.probed,
            Variant::PLAIN => return &self.lit,
            Variant {
                occluded: true,
                boxed,
            } => &self.occluded.built[usize::from(boxed)],
            Variant { .. } => &self.boxed,
        };
        let both = built.get_or_init(|| {
            let _building = device::lock_building();
            let start = Instant::now();
            let module = mesh_module(device, variant);
            let mut plain = vec![&self.frame_layout, &self.texture_layout];
            let mut bumped = vec![&self.frame_layout, &self.bumped_texture_layout];
            if variant.occluded {
                plain.push(&self.occluded.openness_layout);
                bumped.push(&self.occluded.openness_layout);
            }
            let lit = |probed| lit_pipelines(device, &module, &plain, &bumped, probed);
            let both = BothLit {
                lit: lit(false),
                probed: lit(true),
            };
            cost.pipelines_created += 4;
            cost.pipelines_ms += cost::milliseconds(start);
            both
        });
        both.of(probed)
    }

    fn occlusion_passes(
        &self,
        device: &wgpu::Device,
        cost: &mut FrameCost,
    ) -> &ssao::SsaoPipelines {
        self.occluded.passes.get_or_init(|| {
            let _building = device::lock_building();
            let start = Instant::now();
            let passes = ssao::pipelines(device, &self.frame_layout);
            cost.pipelines_created += ssao::PIPELINES;
            cost.pipelines_ms += cost::milliseconds(start);
            passes
        })
    }
}

struct ShadowPipelines {
    module: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    by_bias: Mutex<HashMap<(i32, u32), wgpu::RenderPipeline>>,
}

impl ShadowPipelines {
    fn get(
        &self,
        device: &wgpu::Device,
        bias: RasterBias,
        cost: &mut FrameCost,
    ) -> wgpu::RenderPipeline {
        let mut by_bias = self.by_bias.lock().unwrap_or_else(|e| e.into_inner());
        by_bias
            .entry((bias.constant, bias.slope_scale.to_bits()))
            .or_insert_with(|| {
                let _building = device::lock_building();
                let start = Instant::now();
                let pipeline = shadow_pipeline(device, &self.module, &self.layout, bias);
                cost.pipelines_ms += cost::milliseconds(start);
                cost.pipelines_created += 1;
                pipeline
            })
            .clone()
    }
}

struct Draw {
    batches: Vec<geometry::Batch>,
    textures: wgpu::BindGroup,
    bumped: bool,
    cut_out: bool,
    layered: bool,
    raised: Option<wgpu::RenderPipeline>,
}

struct ShadowDraw {
    view: wgpu::TextureView,
    shadow: geometry::Shadow,
    pipeline: Option<wgpu::RenderPipeline>,
    side: u32,
}

struct MeshBuffers<'a> {
    geometry: &'a geometry::Geometry,
    moving: &'a [wgpu::Buffer],
}

impl MeshBuffers<'_> {
    fn buffer(&self, home: geometry::Home) -> &wgpu::Buffer {
        match home {
            geometry::Home::Page(page) => self.geometry.page(page),
            geometry::Home::Block(block) => &self.moving[block],
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, batch: &geometry::Batch) {
        let buffer = self.buffer(batch.home);
        pass.set_vertex_buffer(0, buffer.slice(batch.parts.positions.clone()));
        pass.set_index_buffer(
            buffer.slice(batch.parts.indices.clone()),
            wgpu::IndexFormat::Uint32,
        );
        pass.draw_indexed(0..batch.indices, 0, 0..batch.copies);
    }
}

type Gobos = (Vec<Arc<Image>>, wgpu::TextureView);

#[derive(Default)]
struct Retained {
    geometry: geometry::Geometry,
    uniforms: Uniforms,
    gobos: Option<Gobos>,
    grade_table: post::KeptTable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdapterChoice {
    Auto,
    Hardware,
    Software,
}

impl FromStr for AdapterChoice {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        match text {
            "auto" => Ok(AdapterChoice::Auto),
            "hardware" => Ok(AdapterChoice::Hardware),
            "software" => Ok(AdapterChoice::Software),
            other => Err(format!(
                "{ADAPTER_ENV}={other:?}; expected \"auto\", \"hardware\" or \"software\""
            )),
        }
    }
}

impl AdapterChoice {
    pub fn from_env() -> Result<Self, String> {
        match std::env::var(ADAPTER_ENV) {
            Ok(text) if !text.is_empty() => text.parse(),
            _ => Ok(AdapterChoice::Auto),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdapterInfo {
    pub name: String,
    pub backend: String,
    pub device_type: String,
}

impl AdapterInfo {
    pub fn bucket(&self) -> String {
        format!("{}_{}", std::env::consts::OS, self.backend)
    }
}

pub struct Renderer {
    graphics: GraphicsDevice,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    mesh: MeshPipelines,
    tone: TonePipeline,
    air: air::AirPipeline,
    air_boxed: OnceLock<air::AirPipeline>,
    mirror: OnceLock<mirror::MirrorPipeline>,
    bloom: post::BloomPipelines,
    ground: ground::GroundPipeline,
    stains: stains::Stains,
    scratch: scratch::Scratch,
    retained: Mutex<Retained>,
}

impl Renderer {
    pub fn new(choice: AdapterChoice) -> Result<Self, String> {
        Ok(Renderer::on_device(&GraphicsDevice::new(choice)?))
    }

    pub fn on_device(graphics: &GraphicsDevice) -> Self {
        let _loading = graphics.lock_frame();
        let _building = device::lock_building();
        let device = graphics.device().clone();
        let mesh = mesh_pipelines(&device);
        Renderer {
            graphics: graphics.clone(),
            queue: graphics.queue().clone(),
            pipeline: pipeline(&device, FORMAT, None),
            tone: tone_pipeline(&device, FORMAT),
            air: air::pipeline(&device, &mesh.frame_layout, false),
            air_boxed: OnceLock::new(),
            mirror: OnceLock::new(),
            bloom: post::bloom_pipelines(&device),
            ground: Default::default(),
            stains: stains::Stains::default(),
            mesh,
            scratch: scratch::Scratch::default(),
            retained: Mutex::new(Retained::default()),
            device,
        }
    }

    pub fn graphics(&self) -> &GraphicsDevice {
        &self.graphics
    }

    pub fn info(&self) -> &AdapterInfo {
        self.graphics.info()
    }

    pub fn render(
        &self,
        scene: &Scene,
        camera: &OrthoCamera,
        width: u32,
        height: u32,
    ) -> Result<(Image, Layout), String> {
        self.check_size((width, height))?;
        let _frame = self.graphics.lock_frame();
        let layout = scene.layout(camera, width, height);
        let vertices = vertex_bytes(&layout.rects, width, height);
        let vertex_buffer = (!vertices.is_empty()).then(|| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("tickora rects"),
                    contents: &vertices,
                    usage: wgpu::BufferUsages::VERTEX,
                })
        });
        let image = self.frame(scene.background, width, height, |pass| {
            if let Some(buffer) = &vertex_buffer {
                pass.set_pipeline(&self.pipeline);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..(vertices.len() as u64 / VERTEX_SIZE) as u32, 0..1);
            }
        })?;
        Ok((image, layout))
    }

    pub fn render3(
        &self,
        scene: &Scene3,
        camera: &PerspectiveCamera,
        view_mode: ViewMode,
        display: &Display,
        width: u32,
        height: u32,
    ) -> Result<(Image, usize), String> {
        self.check_size((width, height))?;
        scene.check_settings(display)?;
        let _frame = self.graphics.lock_frame();
        let frame = self.target(
            "tickora frame",
            FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            width,
            height,
        );
        let frame_view = frame.create_view(&wgpu::TextureViewDescriptor::default());
        let mut shelf = shelf::Shelf::default();
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("tickora frame"),
            });
        self.record3(
            &mut encoder,
            Frame3 {
                scene,
                camera,
                view_mode,
                display,
                width,
                height,
                output: &frame_view,
                tone: &self.tone,
                ground: None,
                timer: &timer::Timer::default(),
                cost: &mut FrameCost::default(),
            },
            &mut |pictures| {
                self.texture_group(pictures, scene.sampling, &mut shelf)
                    .group
            },
        )?;
        let image = self.read_back(encoder, &frame, width, height)?;
        Ok((image, scene.off_screen(camera, width, height)))
    }

    fn air_as(&self, boxed: bool, cost: &mut FrameCost) -> &air::AirPipeline {
        if !boxed {
            return &self.air;
        }
        self.air_boxed.get_or_init(|| {
            let _building = device::lock_building();
            let start = Instant::now();
            let built = air::pipeline(&self.device, &self.mesh.frame_layout, true);
            cost.pipelines_created += air::PIPELINES;
            cost.pipelines_ms += cost::milliseconds(start);
            built
        })
    }

    fn check_size(&self, size: (u32, u32)) -> Result<(), String> {
        check_size(size, self.graphics.largest_side())
    }

    fn record3(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: Frame3<'_>,
        texture_of: &mut TextureOf<'_>,
    ) -> Result<(), String> {
        let whole = (frame.width, frame.height);
        let drawn = frame.display.drawn_size(whole);
        if drawn == whole {
            return self.record_picture(encoder, frame, texture_of);
        }
        let Frame3 {
            tone, output, cost, ..
        } = frame;
        let timer = frame.timer;
        let made_before = self.scratch.allocations();
        let slot = scratch::Slot::Lowered(tone.format);
        let lowered = self.scratch.view(&self.device, slot, drawn);
        cost.allocations += self.scratch.allocations() - made_before;
        self.record_picture(
            encoder,
            Frame3 {
                width: drawn.0,
                height: drawn.1,
                output: &lowered,
                cost: &mut *cost,
                ..frame
            },
            texture_of,
        )?;
        let pipeline = tone.stretch.get_or_init(|| {
            let _building = device::lock_building();
            let start = Instant::now();
            let built = stretch::pipeline(&self.device, tone.format);
            cost.pipelines_created += 1;
            cost.pipelines_ms += cost::milliseconds(start);
            built
        });
        let start = Instant::now();
        let timed = timer.begin(encoder, Effect::Stretch);
        pipeline.record(&self.device, encoder, &lowered, output);
        timer.end(encoder, timed);
        cost.record_ms += cost::milliseconds(start);
        Ok(())
    }

    fn record_picture(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: Frame3<'_>,
        texture_of: &mut TextureOf<'_>,
    ) -> Result<(), String> {
        let Frame3 {
            scene,
            camera,
            view_mode,
            display,
            width,
            height,
            output,
            tone,
            ground,
            timer,
            cost,
        } = frame;
        let recording = Instant::now();
        scene.check_how_many_lights()?;
        scene.check_lights()?;
        let view = sight::Sight::of(scene, camera, (width, height), view_mode);
        let with_lamps_seen = scene.with_lamps_seen(|lamp_box| view.sees(lamp_box));
        let scene = with_lamps_seen.as_ref().unwrap_or(scene);
        let mut retained = self.retained.lock().unwrap_or_else(|e| e.into_inner());
        let Retained {
            geometry,
            uniforms: kept_uniforms,
            gobos: kept_gobos,
            grade_table: kept_table,
        } = &mut *retained;
        let allocations_before = self.scratch.allocations();
        let lit = view_mode == ViewMode::Lit;
        let probed = scene.indirect.active();
        let variant = Variant {
            occluded: lit && scene.ssao.active(),
            boxed: lit && scene.has_lamp_boxes(),
        };
        let occlusion = variant
            .occluded
            .then(|| self.mesh.occlusion_passes(&self.device, cost));
        let lighting = self.mesh.lit_as(&self.device, variant, probed, cost);
        let pipeline = match view_mode {
            ViewMode::Lit => &lighting.plain,
            ViewMode::Unlit => &self.mesh.triangles,
            ViewMode::Wireframe => &self.mesh.lines,
        };
        let mut uniforms: Vec<u8> = camera
            .view_projection(width, height)
            .column_major_f32()
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        uniforms.extend(scene.light_bytes(camera, display.shadow_quality)?);
        uniforms.extend(scene.lamp_box_bytes());
        let start = Instant::now();
        let gobo_view = self.gobo_view(kept_gobos, scene, cost)?;
        cost.textures_ms += cost::milliseconds(start);
        let shadow_layers = scene.shadow_layers()?;
        let shadow_side = if lit { shadow_layers.side.max(1) } else { 1 };
        let shadow_count = if lit { shadow_layers.count.max(1) } else { 1 };
        let shadow_maps = self
            .scratch
            .shadow_maps(&self.device, shadow_side, shadow_count as u32);
        let start = Instant::now();
        let elsewhere_before = cost.textures_ms + cost.pipelines_ms;
        let groups = scene.groups();
        let materials: Vec<scene3::Material> = groups
            .iter()
            .map(|group| layers::material(scene, group, view_mode))
            .collect();
        let casting: Vec<&scene3::SpotLight> = scene
            .spots
            .iter()
            .filter(|spot| lit && spot.cast_shadows)
            .collect();
        let lamps: Vec<geometry::Lamp> = casting
            .iter()
            .map(|spot| {
                let bias = spot.shadow_raster_bias();
                let map = geometry::Map {
                    texture: shadow_maps.made,
                    side: spot.shadow_resolution.side(),
                    bias: (bias.constant, bias.slope_scale.to_bits()),
                };
                geometry::Lamp::of(spot, &view, map, scene)
            })
            .collect();
        let geometry::Gathered {
            groups: batches,
            places,
            shadows,
            moving,
        } = geometry.gather(
            &self.device,
            &self.queue,
            &geometry::Asked {
                scene,
                groups: &groups,
                materials: &materials,
                lines: view_mode == ViewMode::Wireframe,
                view: view.clone(),
                lamps: &lamps,
            },
            cost,
        )?;
        let drawn = |batches: &[geometry::Batch], corners: u32| -> u32 {
            batches
                .iter()
                .map(|batch| batch.indices / corners * batch.copies)
                .sum()
        };
        let corners = if view_mode == ViewMode::Wireframe {
            2
        } else {
            3
        };
        cost.draws = batches.iter().map(|batches| batches.len() as u32).sum();
        cost.triangles = batches.iter().map(|batches| drawn(batches, corners)).sum();
        for (of, shadow) in cost.shadow_triangles_of.iter_mut().zip(&shadows) {
            *of = shadow
                .as_ref()
                .map_or(0, |shadow| drawn(&shadow.batches, 3));
        }
        cost.shadow_triangles = cost.shadow_triangles_of.iter().sum();
        let meshes = MeshBuffers {
            geometry,
            moving: &moving,
        };
        let mut draws: Vec<Draw> = Vec::with_capacity(groups.len());
        for ((group, batches), material) in groups.iter().zip(batches).zip(&materials) {
            let pictures = layers::pictures(scene, group, material, view_mode, display.relief);
            let started = Instant::now();
            let textures = texture_of(pictures);
            cost.textures_ms += cost::milliseconds(started);
            let layered = pictures.layered.is_some();
            let raised = pictures.is_raised().then(|| {
                let asked = relief::Asked {
                    level: display.relief,
                    layered,
                    probed,
                    variant,
                };
                self.mesh.raised(&self.device, asked, cost).clone()
            });
            draws.push(Draw {
                batches,
                textures,
                bumped: pictures.normal.is_some(),
                cut_out: pictures.cut_out,
                layered,
                raised,
            });
        }
        let stained = if lit {
            self.stains.gather(
                self,
                stains::Seen {
                    scene,
                    view: &view,
                    variant,
                    level: display.relief,
                },
                texture_of,
                cost,
            )?
        } else {
            None
        };
        let elsewhere = cost.textures_ms + cost.pipelines_ms - elsewhere_before;
        cost.geometry_ms = cost::milliseconds(start) - elsewhere;
        let start = Instant::now();
        let pipelines_before = cost.pipelines_ms;
        let shadow_draws: Vec<ShadowDraw> = casting
            .iter()
            .zip(&shadow_maps.layers)
            .zip(shadows)
            .filter_map(|((spot, view), shadow)| {
                let shadow = shadow?;
                let pipeline = (!shadow.batches.is_empty()).then(|| {
                    self.mesh
                        .shadow
                        .get(&self.device, spot.shadow_raster_bias(), cost)
                });
                Some(ShadowDraw {
                    view: view.clone(),
                    shadow,
                    pipeline,
                    side: spot.shadow_resolution.side(),
                })
            })
            .collect();
        cost.shadows_ms = cost::milliseconds(start) - (cost.pipelines_ms - pipelines_before);
        let layered_pipeline = draws
            .iter()
            .any(|draw| draw.layered && draw.raised.is_none())
            .then(|| self.mesh.layered(&self.device, probed, variant, cost));
        let frame_buffer =
            kept_uniforms.buffer(&self.device, &self.queue, Uniform::Frame, &uniforms, cost);
        let indirect_buffer = kept_uniforms.buffer(
            &self.device,
            &self.queue,
            Uniform::Indirect,
            &scene.indirect.bytes(),
            cost,
        );
        let frame_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tickora frame uniforms"),
            layout: &self.mesh.frame_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&gobo_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&shadow_maps.all),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: indirect_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.mesh.shadow_sampler),
                },
            ],
        });
        let curve = match (view_mode == ViewMode::Lit, scene.post.encode) {
            (false, _) => 0.0,
            (true, tone::Encode::Power) => 1.0,
            (true, tone::Encode::Srgb) => 2.0,
        };
        let tone_bytes: Vec<u8> = [scene.exposure, scene.white_point, display.gamma, curve]
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        let tone_buffer =
            kept_uniforms.buffer(&self.device, &self.queue, Uniform::Tone, &tone_bytes, cost);
        let light_view = self
            .scratch
            .view(&self.device, scratch::Slot::Light, (width, height));
        let aired_view = (lit && air::needed(scene)).then(|| {
            self.scratch
                .view(&self.device, scratch::Slot::Aired, (width, height))
        });
        let mirrored_view = (lit && mirror::needed(scene)).then(|| {
            self.scratch
                .view(&self.device, scratch::Slot::Mirrored, (width, height))
        });
        let lit_view = mirrored_view.as_ref().unwrap_or(&light_view);
        let shown_view = aired_view.as_ref().unwrap_or(lit_view);
        let tone_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tickora tone"),
            layout: &tone.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(shown_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: tone_buffer.as_entire_binding(),
                },
            ],
        });
        let depth_store = if aired_view.is_some() || mirrored_view.is_some() || ground.is_some() {
            wgpu::StoreOp::Store
        } else {
            wgpu::StoreOp::Discard
        };
        let depth_view = self
            .scratch
            .view(&self.device, scratch::Slot::Depth, (width, height));
        let timed = timer.begin(encoder, Effect::Shadows);
        for ShadowDraw {
            view,
            shadow,
            pipeline,
            side,
        } in &shadow_draws
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tickora shadow map"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_viewport(0.0, 0.0, *side as f32, *side as f32, 0.0, 1.0);
            if let Some(pipeline) = pipeline {
                pass.set_pipeline(pipeline);
            }
            if let Some(places) = &shadow.places {
                for batch in &shadow.batches {
                    pass.set_vertex_buffer(1, places.slice(batch.places.clone()));
                    meshes.draw(&mut pass, batch);
                }
            }
        }
        timer.end(encoder, timed);
        let open_group = occlusion.map(|passes| {
            let timed = timer.begin(encoder, Effect::ContactShadows);
            let normals = self
                .scratch
                .view(&self.device, scratch::Slot::Normals, (width, height));
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("tickora ssao surfaces"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &normals,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &depth_view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(0.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&passes.surfaces);
                pass.set_bind_group(0, &frame_group, &[]);
                if let Some(places) = &places {
                    let solid = draws.iter().filter(|draw| !draw.cut_out);
                    for batch in solid.flat_map(|draw| &draw.batches) {
                        let buffer = meshes.buffer(batch.home);
                        pass.set_vertex_buffer(1, buffer.slice(batch.parts.shading.clone()));
                        pass.set_vertex_buffer(2, places.slice(batch.places.clone()));
                        meshes.draw(&mut pass, batch);
                    }
                }
            }
            let view = kept_uniforms.buffer(
                &self.device,
                &self.queue,
                Uniform::Ssao,
                &ssao::uniforms(scene, camera, width, height),
                cost,
            );
            let open = passes.record(ssao::Recording {
                device: &self.device,
                scratch: &self.scratch,
                encoder,
                view: &view,
                size: (width, height),
                depth: &depth_view,
                normals: &normals,
            });
            timer.end(encoder, timed);
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tickora openness"),
                layout: &self.mesh.occluded.openness_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&open),
                }],
            })
        });
        let timed = timer.begin(encoder, Effect::Surfaces);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tickora geometry"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &light_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(linear_clear_color(scene.background)),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: depth_store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &frame_group, &[]);
            if let Some(group) = &open_group {
                pass.set_bind_group(2, group, &[]);
            }
            for draw in &draws {
                let flat = match layered_pipeline.filter(|_| draw.layered) {
                    Some(layered) => layered,
                    None if draw.bumped => &lighting.bumped,
                    None => pipeline,
                };
                pass.set_pipeline(draw.raised.as_ref().unwrap_or(flat));
                pass.set_bind_group(1, &draw.textures, &[]);
                let Some(places) = &places else {
                    continue;
                };
                for batch in &draw.batches {
                    let buffer = meshes.buffer(batch.home);
                    pass.set_vertex_buffer(1, buffer.slice(batch.parts.shading.clone()));
                    pass.set_vertex_buffer(2, places.slice(batch.places.clone()));
                    if draw.bumped || draw.layered {
                        pass.set_vertex_buffer(3, buffer.slice(batch.parts.tangents.clone()));
                    }
                    meshes.draw(&mut pass, batch);
                }
            }
            if let Some(stained) = &stained {
                stained.draw(&mut pass);
            }
        }
        timer.end(encoder, timed);
        if let Some(mirrored) = &mirrored_view {
            let timed = timer.begin(encoder, Effect::Mirrors);
            let pipeline = self.mirror.get_or_init(|| {
                let _building = device::lock_building();
                let start = Instant::now();
                let built = mirror::pipeline(&self.device);
                cost.pipelines_created += 1;
                cost.pipelines_ms += cost::milliseconds(start);
                built
            });
            let buffer = kept_uniforms.buffer(
                &self.device,
                &self.queue,
                Uniform::Mirror,
                &mirror::uniforms(scene.post.mirrors, camera, width, height),
                cost,
            );
            pipeline.record(
                &self.device,
                encoder,
                mirror::MirrorPass {
                    buffer: &buffer,
                    lit: &light_view,
                    depth: &depth_view,
                    output: mirrored,
                },
            );
            timer.end(encoder, timed);
        }
        if let Some(aired) = &aired_view {
            let timed = timer.begin(encoder, Effect::Fog);
            let air_buffer = kept_uniforms.buffer(
                &self.device,
                &self.queue,
                Uniform::Air,
                &air::uniforms(scene, camera, width, height),
                cost,
            );
            let air = self.air_as(variant.boxed, cost);
            air.record(
                &self.device,
                &self.scratch,
                &air_buffer,
                encoder,
                air::AirPass {
                    scene,
                    size: (width, height),
                    frame_group: &frame_group,
                    lit: lit_view,
                    depth: &depth_view,
                    output: aired,
                },
            );
            timer.end(encoder, timed);
        }
        let smoothing = (lit && scene.post.smooth_edges).then(|| {
            let pipeline = tone.smooth.get_or_init(|| {
                let _building = device::lock_building();
                let start = Instant::now();
                let built = smooth::pipeline(&self.device, tone.format);
                cost.pipelines_created += 1;
                cost.pipelines_ms += cost::milliseconds(start);
                built
            });
            let slot = scratch::Slot::Shown(tone.format);
            (
                pipeline,
                self.scratch.view(&self.device, slot, (width, height)),
            )
        });
        let graded = Post {
            grain: if smoothing.is_some() {
                0.0
            } else {
                scene.post.grain
            },
            ..scene.post
        };
        let shown = output;
        let output = smoothing.as_ref().map_or(shown, |(_, toned)| toned);
        if lit && (scene.post.active() || scene.effects.grade.is_some()) {
            let bloom = (scene.post.bloom.strength > 0.0).then(|| {
                let timed = timer.begin(encoder, Effect::Bloom);
                let bloom = self.bloom.record(
                    &mut post::Recording {
                        device: &self.device,
                        queue: &self.queue,
                        uniforms: kept_uniforms,
                        cost,
                    },
                    &self.scratch,
                    encoder,
                    post::BloomFrame {
                        source: shown_view,
                        size: (width, height),
                        post: scene.post,
                        exposure: scene.exposure,
                    },
                );
                timer.end(encoder, timed);
                bloom
            });
            let table = scene.effects.grade.as_ref();
            let table = table.map(|table| kept_table.view(&self.device, &self.queue, table, cost));
            let grade = match table {
                Some(_) => tone.graded(&self.device, cost),
                None => &tone.grade,
            };
            let timed = timer.begin(encoder, Effect::Grade);
            grade.record(
                &mut post::Recording {
                    device: &self.device,
                    queue: &self.queue,
                    uniforms: kept_uniforms,
                    cost,
                },
                encoder,
                post::GradeFrame {
                    table: table.as_ref(),
                    light: shown_view,
                    bloom: bloom.as_ref(),
                    output,
                    post: graded,
                    exposure: scene.exposure,
                    white_point: scene.white_point,
                    gamma: display.gamma,
                    tick: scene.tick,
                },
            );
            timer.end(encoder, timed);
        } else {
            let timed = timer.begin(encoder, Effect::Grade);
            fullscreen_pass(
                encoder,
                "tickora tone",
                output,
                &tone.pipeline,
                &[&tone_group],
            );
            timer.end(encoder, timed);
        }
        if let Some((pipeline, toned)) = &smoothing {
            let timed = timer.begin(encoder, Effect::SmoothEdges);
            pipeline.record(
                &mut post::Recording {
                    device: &self.device,
                    queue: &self.queue,
                    uniforms: kept_uniforms,
                    cost,
                },
                encoder,
                smooth::SmoothFrame {
                    source: toned,
                    output: shown,
                    grain: scene.post.grain,
                    gamma: display.gamma,
                    tick: scene.tick,
                },
            );
            timer.end(encoder, timed);
        }
        let output = shown;
        if let Some(ground) = ground {
            self.ground.record(
                &self.device,
                &self.queue,
                kept_uniforms,
                cost,
                encoder,
                ground::GroundFrame {
                    ground,
                    camera,
                    size: (width, height),
                    output,
                    depth: &depth_view,
                },
            );
        }
        cost.allocations += self.scratch.allocations() - allocations_before;
        cost.record_ms = cost::milliseconds(recording)
            - cost.geometry_ms
            - cost.shadows_ms
            - cost.textures_ms
            - cost.pipelines_ms;
        Ok(())
    }

    fn gobo_view(
        &self,
        kept: &mut Option<Gobos>,
        scene: &Scene3,
        cost: &mut FrameCost,
    ) -> Result<wgpu::TextureView, String> {
        let layers = scene.gobo_layers()?;
        let images = || scene.gobos.values().flatten();
        if let Some((made, view)) = kept
            && made.len() == layers.frames.len()
            && made.iter().zip(images()).all(|(a, b)| Arc::ptr_eq(a, b))
        {
            return Ok(view.clone());
        }
        let frames = if layers.frames.is_empty() {
            vec![&self.mesh.white]
        } else {
            layers.frames.clone()
        };
        let pixels: Vec<u8> = frames
            .iter()
            .flat_map(|image| image.pixels.iter().copied())
            .collect();
        let texture = self.device.create_texture_with_data(
            &self.queue,
            &wgpu::TextureDescriptor {
                label: Some("tickora gobos"),
                size: wgpu::Extent3d {
                    width: frames[0].width,
                    height: frames[0].height,
                    depth_or_array_layers: frames.len() as u32,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &pixels,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        cost.allocations += 1;
        cost.uploaded_kb += cost::kilobytes(pixels.len());
        *kept = Some((images().cloned().collect(), view.clone()));
        Ok(view)
    }

    fn texture_group(
        &self,
        pictures: shade::Pictures<'_>,
        sampling: Sampling,
        shelf: &mut shelf::Shelf,
    ) -> Surfaced {
        if let Some(layered) = pictures.layered {
            return self.layers_group(pictures, &layered.numbers, sampling, shelf);
        }
        let white = self.white_view(shelf);
        let held = self.shelved(shelf, pictures, sampling);
        let view = |at: usize| {
            held.get(at)
                .and_then(Option::as_ref)
                .map(|picture| &picture.view)
        };
        let [colour, normal, surface, glow, height] = [0, 1, 2, 3, 4].map(view);
        let sampler = match pictures.is_empty() {
            true => self.sampler(Sampling::Nearest),
            false => self.sampler(sampling),
        };
        let mut entries = vec![
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(surface.unwrap_or(&white)),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(glow.unwrap_or(&white)),
            },
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(colour.unwrap_or(&white)),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ];
        let mut layout = &self.mesh.texture_layout;
        if let Some(view) = normal {
            layout = &self.mesh.bumped_texture_layout;
            entries.push(wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(view),
            });
        }
        if let Some(view) = height {
            layout = &self.mesh.relief.one;
            entries.push(wgpu::BindGroupEntry {
                binding: relief::HEIGHTS[0],
                resource: wgpu::BindingResource::TextureView(view),
            });
        }
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tickora surface"),
            layout,
            entries: &entries,
        });
        Surfaced { group, held }
    }

    fn texture_view(
        &self,
        image: &Image,
        content: Content,
        sampling: Sampling,
    ) -> (wgpu::TextureView, usize) {
        let (levels, pixels) = match sampling {
            Sampling::Nearest => (1, image.pixels.clone()),
            Sampling::Trilinear { .. } => {
                let chain = texture::mip_chain(image, content);
                let mut pixels =
                    Vec::with_capacity(chain.iter().map(|level| level.pixels.len()).sum());
                for level in &chain {
                    pixels.extend_from_slice(&level.pixels);
                }
                (chain.len() as u32, pixels)
            }
        };
        let (format, pixels) = match content {
            Content::Height => (
                wgpu::TextureFormat::R8Unorm,
                pixels.iter().step_by(4).copied().collect(),
            ),
            _ => (FORMAT, pixels),
        };
        let view = self
            .device
            .create_texture_with_data(
                &self.queue,
                &wgpu::TextureDescriptor {
                    label: Some("tickora surface texture"),
                    size: wgpu::Extent3d {
                        width: image.width,
                        height: image.height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: levels,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &pixels,
            )
            .create_view(&wgpu::TextureViewDescriptor::default());
        (view, pixels.len())
    }

    fn sampler(&self, sampling: Sampling) -> wgpu::Sampler {
        match sampling {
            Sampling::Nearest => self.mesh.sampler.clone(),
            Sampling::Trilinear { anisotropy } => {
                self.device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("tickora trilinear repeat"),
                    address_mode_u: wgpu::AddressMode::Repeat,
                    address_mode_v: wgpu::AddressMode::Repeat,
                    address_mode_w: wgpu::AddressMode::Repeat,
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    mipmap_filter: wgpu::MipmapFilterMode::Linear,
                    anisotropy_clamp: anisotropy,
                    ..Default::default()
                })
            }
        }
    }

    fn target(
        &self,
        label: &str,
        format: wgpu::TextureFormat,
        usage: wgpu::TextureUsages,
        width: u32,
        height: u32,
    ) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    }

    fn frame(
        &self,
        background: [u8; 4],
        width: u32,
        height: u32,
        record: impl FnOnce(&mut wgpu::RenderPass<'_>),
    ) -> Result<Image, String> {
        let texture = self.target(
            "tickora frame",
            FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            width,
            height,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("tickora frame"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tickora frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color(background)),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            record(&mut pass);
        }
        self.read_back(encoder, &texture, width, height)
    }

    fn read_back(
        &self,
        encoder: wgpu::CommandEncoder,
        texture: &wgpu::Texture,
        width: u32,
        height: u32,
    ) -> Result<Image, String> {
        let pixels = self.read_bytes(encoder, texture, (width, height), 4)?;
        Image::new(width, height, pixels)
    }

    fn read_bytes(
        &self,
        mut encoder: wgpu::CommandEncoder,
        texture: &wgpu::Texture,
        (width, height): (u32, u32),
        pixel_bytes: u32,
    ) -> Result<Vec<u8>, String> {
        let row_bytes = width * pixel_bytes;
        let padded_row = row_bytes.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tickora readback"),
            size: u64::from(padded_row) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let (sender, receiver) = mpsc::channel();
        readback.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = sender.send(result);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| format!("waiting for the frame failed: {e}"))?;
        receiver
            .recv()
            .map_err(|e| format!("frame readback was dropped: {e}"))?
            .map_err(|e| format!("frame readback failed: {e}"))?;
        let mut pixels = Vec::with_capacity((row_bytes * height) as usize);
        {
            let mapped = readback
                .get_mapped_range(..)
                .map_err(|e| format!("frame readback could not be read: {e}"))?;
            for row in mapped.chunks(padded_row as usize) {
                pixels.extend_from_slice(&row[..row_bytes as usize]);
            }
        }
        readback.unmap();
        Ok(pixels)
    }
}

fn check_size((width, height): (u32, u32), most: u32) -> Result<(), String> {
    for (name, size) in [("width", width), ("height", height)] {
        if !(MIN_SIZE..=most).contains(&size) {
            return Err(format!("{name} must be from {MIN_SIZE} to {most}"));
        }
    }
    if u64::from(width) * u64::from(height) > MOST_PIXELS {
        return Err(format!(
            "{width}x{height} is more than {MOST_PIXELS} pixels"
        ));
    }
    Ok(())
}

fn new_instance() -> wgpu::Instance {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = if cfg!(windows) {
        wgpu::Backends::DX12
    } else {
        wgpu::Backends::VULKAN
    };
    wgpu::Instance::new(descriptor)
}

fn choose_adapter(
    instance: &wgpu::Instance,
    choice: AdapterChoice,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, String> {
    match choice {
        AdapterChoice::Hardware => hardware(instance, surface),
        AdapterChoice::Software => software(instance, surface),
        AdapterChoice::Auto => hardware(instance, surface).or_else(|hardware_error| {
            software(instance, surface)
                .map_err(|software_error| format!("{hardware_error}; {software_error}"))
        }),
    }
}

fn hardware(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, String> {
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: surface,
        ..Default::default()
    }))
    .map_err(|e| format!("no hardware adapter: {e}"))?;
    if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
        return Err(format!(
            "no hardware adapter: only the software adapter {} is available",
            adapter.get_info().name
        ));
    }
    Ok(adapter)
}

fn software(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, String> {
    pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        force_fallback_adapter: true,
        compatible_surface: surface,
        ..Default::default()
    }))
    .map_err(|e| format!("no software adapter: {e}"))
}

fn device_type(kind: wgpu::DeviceType) -> &'static str {
    match kind {
        wgpu::DeviceType::Cpu => "cpu",
        wgpu::DeviceType::DiscreteGpu => "discrete_gpu",
        wgpu::DeviceType::IntegratedGpu => "integrated_gpu",
        wgpu::DeviceType::VirtualGpu => "virtual_gpu",
        wgpu::DeviceType::Other => "other",
    }
}

fn clear_color(color: [u8; 4]) -> wgpu::Color {
    let channel = |value: u8| f64::from(value) / 255.0;
    wgpu::Color {
        r: channel(color[0]),
        g: channel(color[1]),
        b: channel(color[2]),
        a: channel(color[3]),
    }
}

fn linear_clear_color(color: [u8; 4]) -> wgpu::Color {
    wgpu::Color {
        r: tone::decode_byte(color[0]),
        g: tone::decode_byte(color[1]),
        b: tone::decode_byte(color[2]),
        a: 1.0,
    }
}

fn vertex_bytes(rects: &[PixelRect], width: u32, height: u32) -> Vec<u8> {
    let ndc_x = |x: u32| (2.0 * f64::from(x) / f64::from(width) - 1.0) as f32;
    let ndc_y = |y: u32| (1.0 - 2.0 * f64::from(y) / f64::from(height)) as f32;
    let mut bytes = Vec::with_capacity(rects.len() * 6 * VERTEX_SIZE as usize);
    for rect in rects {
        let (left, right) = (ndc_x(rect.x0), ndc_x(rect.x1));
        let (top, bottom) = (ndc_y(rect.y0), ndc_y(rect.y1));
        for (x, y) in [
            (left, top),
            (left, bottom),
            (right, bottom),
            (left, top),
            (right, bottom),
            (right, top),
        ] {
            bytes.extend_from_slice(&x.to_le_bytes());
            bytes.extend_from_slice(&y.to_le_bytes());
            bytes.extend_from_slice(&rect.color);
        }
    }
    bytes
}

fn pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora rects"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Unorm8x4];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("tickora rects"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: VERTEX_SIZE,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attributes,
            })],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn mesh_module(device: &wgpu::Device, variant: Variant) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora meshes"),
        source: wgpu::ShaderSource::Wgsl(mesh_shader(variant).into()),
    })
}

fn lit_pipelines(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    plain: &[&wgpu::BindGroupLayout],
    bumped: &[&wgpu::BindGroupLayout],
    probed: bool,
) -> LitPipelines {
    let (plain_shader, bumped_shader) = if probed {
        ("fs_lit_probed", "fs_lit_bumped_probed")
    } else {
        ("fs_lit", "fs_lit_bumped")
    };
    LitPipelines {
        plain: mesh_pipeline(device, module, plain, TRIANGLES, "vs", plain_shader),
        bumped: mesh_pipeline(
            device,
            module,
            bumped,
            TRIANGLES,
            "vs_bumped",
            bumped_shader,
        ),
    }
}

fn mesh_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    groups: &[&wgpu::BindGroupLayout],
    topology: wgpu::PrimitiveTopology,
    vertex: &str,
    fragment: &str,
) -> wgpu::RenderPipeline {
    let groups: Vec<_> = groups.iter().map(|group| Some(*group)).collect();
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("tickora meshes"),
        bind_group_layouts: &groups,
        ..Default::default()
    });
    let positions = wgpu::vertex_attr_array![0 => Float32x3];
    let shading = wgpu::vertex_attr_array![1 => Float32x3, 2 => Float32x2, 13 => Unorm8x4];
    let places = wgpu::vertex_attr_array![
        6 => Float32x4,
        7 => Float32x4,
        8 => Float32x4,
        3 => Float32x4,
        4 => Float32x4,
        10 => Float32x4,
        11 => Float32x4,
        12 => Float32x4,
        9 => Float32x4
    ];
    let tangents = wgpu::vertex_attr_array![5 => Float32x4];
    let buffers = [
        Some(wgpu::VertexBufferLayout {
            array_stride: packed::POSITION_BYTES,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &positions,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: packed::SHADING_BYTES,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &shading,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: packed::PLACED_BYTES,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &places,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: scene3::TANGENT_SIZE,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &tangents,
        }),
    ];
    let used = if vertex == "vs" { 3 } else { 4 };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("tickora meshes"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers: &buffers[..used],
        },
        primitive: wgpu::PrimitiveState {
            topology,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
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

fn mesh_pipelines(device: &wgpu::Device) -> MeshPipelines {
    let module = mesh_module(device, Variant::PLAIN);
    let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora frame uniforms"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(FRAME_UNIFORM_SIZE),
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            uniform_entry(3, AMBIENT_BYTES_SIZE as u64),
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                count: None,
            },
        ],
    });
    let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("tickora shadow compare"),
        compare: Some(wgpu::CompareFunction::LessEqual),
        ..Default::default()
    });
    let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora albedo"),
        entries: &[
            texture_entry(0),
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            texture_entry(3),
            texture_entry(4),
        ],
    });
    let bumped_texture_layout = shade::bumped_layout(device, &[]);
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("tickora nearest repeat"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        address_mode_w: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        ..Default::default()
    });
    let openness_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora openness"),
        entries: &[ssao::texture_entry(
            0,
            wgpu::TextureSampleType::Float { filterable: false },
        )],
    });
    let plain = [&frame_layout, &texture_layout];
    let bumped = [&frame_layout, &bumped_texture_layout];
    let lit = |probed| lit_pipelines(device, &module, &plain, &bumped, probed);
    let unlit = |topology| mesh_pipeline(device, &module, &plain, topology, "vs", "fs_unlit");
    let shadow_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora shadow maps"),
        source: wgpu::ShaderSource::Wgsl([PLACE_SHADER, SHADOW_SHADER].concat().into()),
    });
    let shadow_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("tickora shadow maps"),
        bind_group_layouts: &[],
        ..Default::default()
    });
    let shadow = ShadowPipelines {
        module: shadow_module,
        layout: shadow_pipeline_layout,
        by_bias: Mutex::new(HashMap::new()),
    };
    MeshPipelines {
        shadow,
        lit: lit(false),
        probed: lit(true),
        occluded: OccludedPipelines {
            openness_layout,
            built: Default::default(),
            passes: OnceLock::new(),
        },
        boxed: OnceLock::new(),
        layered: layers::LayeredPipelines::new(device),
        relief: relief::ReliefPipelines::new(device),
        triangles: unlit(TRIANGLES),
        lines: unlit(LINES),
        bumped_texture_layout,
        frame_layout,
        shadow_sampler,
        texture_layout,
        sampler,
        white: Image {
            width: 1,
            height: 1,
            pixels: vec![255; 4],
        },
    }
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn shadow_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    bias: RasterBias,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("tickora shadow maps"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: packed::POSITION_BYTES,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3],
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: packed::CASTER_BYTES,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        1 => Float32x4,
                        2 => Float32x4,
                        3 => Float32x4,
                        4 => Float32x4,
                        5 => Float32x4,
                        6 => Float32x4,
                        7 => Float32x4
                    ],
                }),
            ],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState {
                constant: bias.constant,
                slope_scale: bias.slope_scale,
                clamp: 0.0,
            },
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: None,
        multiview_mask: None,
        cache: None,
    })
}

fn tone_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> TonePipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora tone"),
        source: wgpu::ShaderSource::Wgsl([TONE_SHADER, ENCODE_FUNCTION].concat().into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora tone"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(TONE_UNIFORM_SIZE),
                },
                count: None,
            },
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("tickora tone"),
        bind_group_layouts: &[Some(&layout)],
        ..Default::default()
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("tickora tone"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    TonePipeline {
        pipeline,
        layout,
        grade: post::grade_pipeline(device, format, false),
        graded: OnceLock::new(),
        format,
        smooth: OnceLock::new(),
        stretch: OnceLock::new(),
    }
}

fn uniform_entry(binding: u32, size: u64) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: wgpu::BufferSize::new(size),
        },
        count: None,
    }
}

fn fullscreen_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    groups: &[Option<&wgpu::BindGroupLayout>],
    (vertex, fragment): (&str, &str),
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("tickora fullscreen"),
        bind_group_layouts: groups,
        ..Default::default()
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("tickora fullscreen"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn fullscreen_pass(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    output: &wgpu::TextureView,
    pipeline: &wgpu::RenderPipeline,
    groups: &[&wgpu::BindGroup],
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: output,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    for (index, group) in (0..).zip(groups) {
        pass.set_bind_group(index, *group, &[]);
    }
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adapter_choice_parses() {
        assert_eq!("auto".parse(), Ok(AdapterChoice::Auto));
        assert_eq!("hardware".parse(), Ok(AdapterChoice::Hardware));
        assert_eq!("software".parse(), Ok(AdapterChoice::Software));
        assert!("gpu".parse::<AdapterChoice>().is_err());
    }

    #[test]
    fn bucket_is_os_and_backend() {
        let info = AdapterInfo {
            name: "x".to_string(),
            backend: "dx12".to_string(),
            device_type: "cpu".to_string(),
        };
        assert_eq!(info.bucket(), format!("{}_dx12", std::env::consts::OS));
    }

    #[test]
    fn six_vertices_per_rect() {
        let rect = PixelRect {
            x0: 0,
            y0: 0,
            x1: 16,
            y1: 16,
            color: [1, 2, 3, 4],
        };
        let bytes = vertex_bytes(&[rect, rect], 16, 16);
        assert_eq!(bytes.len() as u64, 2 * 6 * VERTEX_SIZE);
        assert_eq!(&bytes[..8], &[0, 0, 128, 191, 0, 0, 128, 63]);
        assert_eq!(&bytes[8..12], &[1, 2, 3, 4]);
    }
}
