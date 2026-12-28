use std::sync::{Arc, OnceLock};
use std::time::Instant;

use super::layers::{LAYERS_SHADER, LayeredPipelines};
use super::{FrameCost, MeshPipelines, TRIANGLES, Variant, cost, device, shade};
use crate::image::Image;
use crate::look_numbers::{
    DECAL_LIFT_CM, RELIEF_FEWEST_STEPS, RELIEF_GONE_AT_CM, RELIEF_LEAST_FACING, RELIEF_REFINEMENTS,
    RELIEF_STEPS_MORE_WHEN_FLAT, RELIEF_WHOLE_WITHIN_CM,
};
use crate::relief::Relief;
use crate::scene3::{Material, Scene3};
use crate::surface::{Drawn, HEIGHT_MARK, LAYERS, height_picture_name};

pub(super) const HEIGHTS: [u32; LAYERS] = [15, 16, 17];
pub(super) const KINDS: usize = 2 * Variant::COUNT;

const MARCH_FUNCTIONS: &str = "
struct Slopes {
    u: vec3<f32>,
    v: vec3<f32>,
}

struct Grooves {
    depths: vec3<f32>,
    levels: vec3<f32>,
    left: f32,
}

@group(1) @binding(15) var heights_1: texture_2d<f32>;

fn slopes(from_eye: vec3<f32>, normal: vec3<f32>, uv_across: vec2<f32>, uv_down: vec2<f32>) -> Slopes {
    let across = dpdx(from_eye);
    let down = dpdy(from_eye);
    let a = cross(down, normal);
    let b = cross(normal, across);
    let area = dot(across, a);
    let scale = select(1.0 / area, 0.0, abs(area) < 1e-12);
    return Slopes((a * uv_across.x + b * uv_down.x) * scale, (a * uv_across.y + b * uv_down.y) * scale);
}

fn uv_of(slope: Slopes, moved: vec3<f32>) -> vec2<f32> {
    return vec2<f32>(dot(slope.u, moved), dot(slope.v, moved));
}

fn share_left(from_eye: vec3<f32>) -> f32 {
    return 1.0 - smoothstep(WHOLE_WITHIN_CM, GONE_AT_CM, length(from_eye));
}

fn level_of(heights: texture_2d<f32>, across: vec2<f32>, down: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(heights));
    let a = across * size;
    let b = down * size;
    return max(0.5 * log2(max(dot(a, a), dot(b, b))), 0.0);
}

fn marched(uv: vec2<f32>, whole_uv: vec2<f32>, whole: f32, facing: f32, grooves: Grooves) -> f32 {
    if SIMPLE {
        return sunk(uv, grooves) / whole;
    }
    let steps = floor(FEWEST_STEPS + MORE_WHEN_FLAT * (1.0 - facing * facing));
    var step = 1.0 / steps;
    var at = 0.0;
    for (var taken = 1.0; taken < steps; taken = taken + 1.0) {
        if at * whole >= sunk(uv + whole_uv * at, grooves) {
            break;
        }
        at = at + step;
    }
    for (var taken = 0u; taken < REFINEMENTS; taken = taken + 1u) {
        if at * whole < sunk(uv + whole_uv * at, grooves) {
            at = at + step;
        }
        step = step * 0.5;
        at = max(at - step, 0.0);
    }
    return at;
}

fn seen_through(
    from_eye: vec3<f32>,
    normal: vec3<f32>,
    uv: vec2<f32>,
    slope: Slopes,
    grooves: Grooves,
    lift: f32,
) -> vec3<f32> {
    let whole = grooves.depths.x + grooves.depths.y + grooves.depths.z;
    if whole <= 0.0 {
        return vec3<f32>(0.0);
    }
    let view = normalize(from_eye);
    let straight = dot(view, normal);
    let facing = abs(straight);
    let aside = (view - normal * straight) / max(facing, LEAST_FACING);
    let start = aside * (lift * grooves.left);
    let at = marched(uv + uv_of(slope, start), uv_of(slope, aside * whole), whole, facing, grooves);
    return start + aside * (whole * at);
}
";

const ONE_SHADER: &str = "
struct Raised {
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
    @location(9) from_eye: vec3<f32>,
    @location(10) @interpolate(flat) depth: f32,
}

@vertex
fn vs_raised(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) specular_power: vec4<f32>,
    @location(5) tangent: vec4<f32>,
    @location(6) row_x: vec4<f32>,
    @location(7) row_y: vec4<f32>,
    @location(8) row_z: vec4<f32>,
    @location(9) bump_hand_depth: vec4<f32>,
    @location(10) surface: vec4<f32>,
    @location(11) glow_cut: vec4<f32>,
    @location(12) tint: vec4<f32>,
    @location(13) paint: vec4<f32>,
) -> Raised {
    let place = Place(row_x, row_y, row_z);
    let world = placed(place, position);
    let raised_tangent = turned(place, tangent.xyz) * bump_hand_depth.x;
    var out: Raised;
    out.position = frame.view_projection * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = straightened(place, normal);
    out.uv = uv;
    out.color = painted(color, tint, paint, glow_cut.w);
    out.specular_power = specular_power;
    out.surface = surface;
    out.glow_cut = glow_cut;
    out.tangent = raised_tangent;
    out.bitangent = cross(out.normal, raised_tangent) * tangent.w * bump_hand_depth.y;
    out.from_eye = world - frame.camera_offset_texels.xyz;
    out.depth = bump_hand_depth.z;
    return out;
}

struct Relieved {
    plain: Out,
    skin: Skin,
    normal: vec3<f32>,
    geometric: vec3<f32>,
}

fn relieved(input: Raised) -> Relieved {
    let geometric = normalize(input.normal);
    let across = dpdx(input.uv);
    let down = dpdy(input.uv);
    let slope = slopes(input.from_eye, geometric, across, down);
    let grooves = grooves_of(input.from_eye, input.depth, across, down);
    let uv = input.uv + uv_of(slope, seen_through(input.from_eye, geometric, input.uv, slope, grooves, 0.0));
    let texel = textureSampleGrad(albedo, albedo_sampler, uv, across, down);
    let data = textureSampleGrad(surface_map, albedo_sampler, uv, across, down);
    let glowing = textureSampleGrad(glow_map, albedo_sampler, uv, across, down).rgb;
    let bump = textureSampleGrad(normal_map, albedo_sampler, uv, across, down).xyz * 2.0 - 1.0;
    let bent = input.tangent * bump.x + input.bitangent * bump.y + geometric * bump.z;
    var normal = geometric;
    if dot(bent, bent) > 0.000001 {
        normal = normalize(bent);
    }
    let plain = Out(
        input.position,
        input.world,
        input.normal,
        uv,
        input.color,
        input.specular_power,
        input.surface,
        input.glow_cut,
    );
    let skin = Skin(pow(texel.rgb, vec3<f32>(CONTENT_GAMMA)), texel.a, data, glowing);
    return Relieved(plain, skin, normal, geometric);
}

@fragment
fn fs_raised(input: Raised) -> @location(0) vec4<f32> {
    let seen = relieved(input);
    let ambient = frame.ambient.rgb;
    return lit_skin(seen.plain, seen.skin, seen.normal, seen.geometric, ambient, ambient);
}

@fragment
fn fs_raised_probed(input: Raised) -> @location(0) vec4<f32> {
    let seen = relieved(input);
    let start = starting_light(input.world, seen.normal);
    let mirrored = mirrored_start(seen.plain, seen.normal);
    return lit_skin(seen.plain, seen.skin, seen.normal, seen.geometric, start, mirrored);
}
";

const ONE_GROOVES: &str = "
fn sunk(uv: vec2<f32>, grooves: Grooves) -> f32 {
    return grooves.depths.x * (1.0 - textureSampleLevel(heights_1, albedo_sampler, uv, grooves.levels.x).r);
}

fn grooves_of(from_eye: vec3<f32>, depth: f32, across: vec2<f32>, down: vec2<f32>) -> Grooves {
    let left = share_left(from_eye);
    let level = level_of(heights_1, across, down);
    return Grooves(vec3<f32>(depth * left, 0.0, 0.0), vec3<f32>(level, 0.0, 0.0), left);
}
";

const LAYERED_GROOVES: &str = "
@group(1) @binding(16) var heights_2: texture_2d<f32>;
@group(1) @binding(17) var heights_3: texture_2d<f32>;

fn sunk(uv: vec2<f32>, grooves: Grooves) -> f32 {
    let repeats = layers.repeats_hardness.xyz;
    var sum = 0.0;
    if grooves.depths.x > 0.0 {
        let high = textureSampleLevel(heights_1, albedo_sampler, uv * repeats.x, grooves.levels.x).r;
        sum = sum + grooves.depths.x * (1.0 - high);
    }
    if grooves.depths.y > 0.0 {
        let high = textureSampleLevel(heights_2, albedo_sampler, uv * repeats.y, grooves.levels.y).r;
        sum = sum + grooves.depths.y * (1.0 - high);
    }
    if grooves.depths.z > 0.0 {
        let high = textureSampleLevel(heights_3, albedo_sampler, uv * repeats.z, grooves.levels.z).r;
        sum = sum + grooves.depths.z * (1.0 - high);
    }
    return sum;
}

fn layered_grooves(from_eye: vec3<f32>, paint: vec3<f32>, across: vec2<f32>, down: vec2<f32>) -> Grooves {
    let left = share_left(from_eye);
    let repeats = layers.repeats_hardness.xyz;
    let levels = vec3<f32>(
        level_of(heights_1, across * repeats.x, down * repeats.x),
        level_of(heights_2, across * repeats.y, down * repeats.y),
        level_of(heights_3, across * repeats.z, down * repeats.z),
    );
    return Grooves(shown_weights(paint) * layers.depths.xyz * left, levels, left);
}
";

const LAYERED_SHADER: &str = "
struct RaisedLayers {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec3<f32>,
    @location(4) paint: vec3<f32>,
    @location(5) tangent: vec3<f32>,
    @location(6) bitangent: vec3<f32>,
    @location(7) from_eye: vec3<f32>,
}

@vertex
fn vs_raised_layers(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(5) tangent: vec4<f32>,
    @location(6) row_x: vec4<f32>,
    @location(7) row_y: vec4<f32>,
    @location(8) row_z: vec4<f32>,
    @location(9) bump_hand: vec4<f32>,
    @location(12) tint: vec4<f32>,
    @location(13) paint: vec4<f32>,
) -> RaisedLayers {
    let place = Place(row_x, row_y, row_z);
    let world = placed(place, position);
    let raised_tangent = turned(place, tangent.xyz) * bump_hand.x;
    var out: RaisedLayers;
    out.position = frame.view_projection * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = straightened(place, normal);
    out.uv = uv;
    out.color = color.rgb * tint.rgb * paint.a;
    out.paint = paint.rgb;
    out.tangent = raised_tangent;
    out.bitangent = cross(out.normal, raised_tangent) * tangent.w * bump_hand.y;
    out.from_eye = world - frame.camera_offset_texels.xyz;
    return out;
}

struct RelievedLayers {
    flat_place: Layered,
    mixed: Mixed,
    geometric: vec3<f32>,
}

fn relieved_layers(input: RaisedLayers) -> RelievedLayers {
    let geometric = normalize(input.normal);
    let across = dpdx(input.uv);
    let down = dpdy(input.uv);
    let slope = slopes(input.from_eye, geometric, across, down);
    let grooves = layered_grooves(input.from_eye, input.paint, across, down);
    let uv = input.uv + uv_of(slope, seen_through(input.from_eye, geometric, input.uv, slope, grooves, 0.0));
    let flat_place = Layered(
        input.position,
        input.world,
        input.normal,
        uv,
        input.color,
        input.paint,
        input.tangent,
        input.bitangent,
    );
    return RelievedLayers(flat_place, mixed_at(input.paint, Step(uv, across, down)), geometric);
}

@fragment
fn fs_raised_layers(input: RaisedLayers) -> @location(0) vec4<f32> {
    let seen = relieved_layers(input);
    let normal = layered_normal(seen.flat_place, seen.mixed, seen.geometric);
    let plain = layered_surface(seen.flat_place, seen.mixed);
    let ambient = frame.ambient.rgb;
    return lit_skin(plain, layered_skin(seen.mixed), normal, seen.geometric, ambient, ambient);
}

@fragment
fn fs_raised_layers_probed(input: RaisedLayers) -> @location(0) vec4<f32> {
    let seen = relieved_layers(input);
    let normal = layered_normal(seen.flat_place, seen.mixed, seen.geometric);
    let plain = layered_surface(seen.flat_place, seen.mixed);
    return lit_skin(
        plain,
        layered_skin(seen.mixed),
        normal,
        seen.geometric,
        starting_light(input.world, normal),
        mirrored_start(plain, normal),
    );
}
";

const STAIN_ON_RELIEF: &str = "
var<private> wall_across: vec2<f32>;
var<private> wall_down: vec2<f32>;
var<private> stain_across: vec2<f32>;
var<private> stain_down: vec2<f32>;

fn on_relief(input: Stained) -> Stained {
    wall_across = dpdx(input.wall_uv);
    wall_down = dpdy(input.wall_uv);
    stain_across = dpdx(input.stain_uv);
    stain_down = dpdy(input.stain_uv);
    let from_eye = input.from_eye_depth.xyz;
    let normal = normalize(input.normal);
    let wall = slopes(from_eye, normal, wall_across, wall_down);
    let stain = slopes(from_eye, normal, stain_across, stain_down);
    let grooves = GROOVES_UNDER;
    let moved = seen_through(from_eye, normal, input.wall_uv, wall, grooves, DECAL_LIFT_CM);
    var found = input;
    found.wall_uv = input.wall_uv + uv_of(wall, moved);
    found.stain_uv = input.stain_uv + uv_of(stain, moved);
    return found;
}
";

const GROOVES_UNDER: [&str; 2] = [
    "grooves_of(from_eye, input.from_eye_depth.w, wall_across, wall_down)",
    "layered_grooves(from_eye, input.wall_paint, wall_across, wall_down)",
];

const STAINS_READ_WHERE_THEY_LIE: [(&str, &str); 4] = [
    ("textureSample(", "textureSampleGrad("),
    (
        ", input.stain_uv)",
        ", input.stain_uv, stain_across, stain_down)",
    ),
    (
        ", input.wall_uv)",
        ", input.wall_uv, wall_across, wall_down)",
    ),
    (
        "(input: Stained) -> @location(0) vec4<f32> {",
        "(flat_input: Stained) -> @location(0) vec4<f32> {\n    let input = on_relief(flat_input);",
    ),
];
const STEP_OVER_LAYERS: (&str, &str) = (
    "dpdx(input.wall_uv), dpdy(input.wall_uv)",
    "wall_across, wall_down",
);

fn numbers(level: Relief) -> String {
    format!(
        "const SIMPLE: bool = {};\n\
         const FEWEST_STEPS: f32 = {RELIEF_FEWEST_STEPS:?};\n\
         const MORE_WHEN_FLAT: f32 = {RELIEF_STEPS_MORE_WHEN_FLAT:?};\n\
         const REFINEMENTS: u32 = {RELIEF_REFINEMENTS}u;\n\
         const WHOLE_WITHIN_CM: f32 = {RELIEF_WHOLE_WITHIN_CM:?};\n\
         const GONE_AT_CM: f32 = {RELIEF_GONE_AT_CM:?};\n\
         const LEAST_FACING: f32 = {RELIEF_LEAST_FACING:?};\n\
         const DECAL_LIFT_CM: f32 = {DECAL_LIFT_CM:?};\n",
        level == Relief::Simple
    )
}

fn wall_shader(level: Relief, layered: bool) -> String {
    let (grooves, own) = match layered {
        true => (LAYERED_GROOVES, LAYERED_SHADER),
        false => (ONE_GROOVES, ONE_SHADER),
    };
    [&numbers(level), MARCH_FUNCTIONS, grooves, own].concat()
}

pub(super) fn stain_shader(level: Relief, layered: bool, stains: &str) -> String {
    let read = STAINS_READ_WHERE_THEY_LIE
        .into_iter()
        .chain([STEP_OVER_LAYERS])
        .fold(stains.to_string(), |source, (flat, raised)| {
            source.replace(flat, raised)
        });
    let grooves = if layered {
        LAYERED_GROOVES
    } else {
        ONE_GROOVES
    };
    let moved = STAIN_ON_RELIEF.replace("GROOVES_UNDER", GROOVES_UNDER[usize::from(layered)]);
    [&numbers(level), MARCH_FUNCTIONS, grooves, &moved, &read].concat()
}

pub(super) fn has_heights(scene: &Scene3) -> bool {
    let mut names = scene.textures.keys();
    names.any(|name| name.ends_with(HEIGHT_MARK))
}

pub(super) fn height<'a>(
    scene: &'a Scene3,
    name: &str,
    material: &Material,
    level: Relief,
) -> Option<&'a Arc<Image>> {
    let raised = level != Relief::Off && material.drawn == Drawn::Solid && material.depth > 0.0;
    raised
        .then(|| scene.textures.get(&height_picture_name(name)))
        .flatten()
}

struct Built {
    lit: wgpu::RenderPipeline,
    probed: wgpu::RenderPipeline,
}

pub(super) struct ReliefPipelines {
    pub one: wgpu::BindGroupLayout,
    pub layered: wgpu::BindGroupLayout,
    pub stained_layers: wgpu::BindGroupLayout,
    built: [OnceLock<Built>; 2 * KINDS],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Raised {
    one: bool,
    layered: bool,
}

impl Raised {
    pub(super) fn add(&mut self, raised: bool, layered: bool) {
        self.one |= raised && !layered;
        self.layered |= raised && layered;
    }

    pub(super) fn kinds(self) -> impl Iterator<Item = bool> {
        [(self.one, false), (self.layered, true)]
            .into_iter()
            .filter_map(|(raised, layered)| raised.then_some(layered))
    }
}

pub(super) fn kind(level: Relief, variant: Variant) -> usize {
    Variant::COUNT * usize::from(level == Relief::Simple) + variant.index()
}

impl ReliefPipelines {
    pub(super) fn new(device: &wgpu::Device) -> ReliefPipelines {
        ReliefPipelines {
            one: shade::bumped_layout(device, &HEIGHTS[..1]),
            layered: LayeredPipelines::layout(device, false, &HEIGHTS),
            stained_layers: LayeredPipelines::layout(device, true, &HEIGHTS),
            built: Default::default(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Asked {
    pub level: Relief,
    pub layered: bool,
    pub probed: bool,
    pub variant: Variant,
}

impl MeshPipelines {
    pub(super) fn raised(
        &self,
        device: &wgpu::Device,
        asked: Asked,
        cost: &mut FrameCost,
    ) -> &wgpu::RenderPipeline {
        let Asked {
            level,
            layered,
            probed,
            variant,
        } = asked;
        let slot = kind(level, variant) + KINDS * usize::from(layered);
        let built = self.relief.built[slot].get_or_init(|| {
            let _building = device::lock_building();
            let start = Instant::now();
            let under = if layered { LAYERS_SHADER } else { "" };
            let source = [
                &super::mesh_shader(variant),
                under,
                &wall_shader(level, layered),
            ]
            .concat();
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("tickora relief"),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });
            let (pictures, vertex, fragments) = match layered {
                true => (
                    &self.relief.layered,
                    "vs_raised_layers",
                    ["fs_raised_layers", "fs_raised_layers_probed"],
                ),
                false => (
                    &self.relief.one,
                    "vs_raised",
                    ["fs_raised", "fs_raised_probed"],
                ),
            };
            let mut groups = vec![&self.frame_layout, pictures];
            if variant.occluded {
                groups.push(&self.occluded.openness_layout);
            }
            let [lit, probed] = fragments.map(|fragment| {
                super::mesh_pipeline(device, &module, &groups, TRIANGLES, vertex, fragment)
            });
            cost.pipelines_created += 2;
            cost.pipelines_ms += cost::milliseconds(start);
            Built { lit, probed }
        });
        if probed { &built.probed } else { &built.lit }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::stains::{LAYERED_STAIN_SHADER, STAIN_SHADER};

    #[test]
    fn a_stain_reads_nothing_where_the_flat_wall_is() {
        let over_one = stain_shader(Relief::Full, false, STAIN_SHADER);
        let whole = [STAIN_SHADER, LAYERED_STAIN_SHADER].concat();
        let over_layers = stain_shader(Relief::Full, true, &whole);
        for (flat, _) in STAINS_READ_WHERE_THEY_LIE {
            assert!(STAIN_SHADER.contains(flat), "{flat}");
        }
        assert!(LAYERED_STAIN_SHADER.contains(STEP_OVER_LAYERS.0));
        for source in [over_one, over_layers] {
            let entries = source.matches("@fragment").count();
            assert_eq!(source.matches("on_relief(flat_input)").count(), entries);
            assert!(!source.contains("textureSample("));
        }
    }
}
