use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Instant;

use super::cost::{self, FrameCost};
use super::layers::{self, LAYERS_SHADER, Layered};
use super::sight::{Sight, Solid};
use super::stream::Stream;
use super::{
    DEPTH_FORMAT, LIGHT_FORMAT, Renderer, TRIANGLES, TextureOf, Variant, device, relief, shade,
};
use crate::decal::{Corner, Cut, Marks, Paints, bumps_picture_name};
use crate::image::Image;
use crate::math::{Mat4, Vec3};
use crate::mesh::Primitive;
use crate::relief::Relief;
use crate::scene3::{MATERIAL_BYTES_SIZE, Material, MeshInstance, Scene3};
use crate::surface::{Drawn, LAYERS, LEAST_ROUGH, Shading, layer_name, surface_picture_name};

const CORNER_BYTES: u64 = 76;
const INDEX_BYTES: u64 = 4;
const PLACED_BYTES: u64 = 48 + MATERIAL_BYTES_SIZE as u64 + 16;
const LEAST_PLACES: u64 = 16 << 10;

pub(super) const STAIN_SHADER: &str = "
struct Stained {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) wall_uv: vec2<f32>,
    @location(3) stain_uv: vec2<f32>,
    @location(4) color: vec4<f32>,
    @location(5) @interpolate(flat) specular_power: vec4<f32>,
    @location(6) @interpolate(flat) surface: vec4<f32>,
    @location(7) wall_tangent: vec3<f32>,
    @location(8) wall_bitangent: vec3<f32>,
    @location(9) stain_tangent: vec3<f32>,
    @location(10) stain_bitangent: vec3<f32>,
    @location(11) @interpolate(flat) bumps_wall_rough: vec2<f32>,
    @location(12) wall_paint: vec3<f32>,
    WHERE_IT_IS_SEEN
}

@vertex
fn vs_stain(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) wall_uv: vec2<f32>,
    @location(3) stain_uv: vec2<f32>,
    @location(4) wall_tangent: vec4<f32>,
    @location(5) stain_tangent: vec3<f32>,
    @location(6) color: vec4<f32>,
    @location(7) row_x: vec4<f32>,
    @location(8) row_y: vec4<f32>,
    @location(9) row_z: vec4<f32>,
    @location(10) specular_power: vec4<f32>,
    @location(11) surface: vec4<f32>,
    @location(12) tint: vec4<f32>,
    @location(13) bump_hand_bumps_rough: vec4<f32>,
    @location(14) wall_paint: vec4<f32>,
) -> Stained {
    let place = Place(row_x, row_y, row_z);
    let world = placed(place, position);
    let raised_tangent = turned(place, wall_tangent.xyz) * bump_hand_bumps_rough.x;
    let along = straightened(place, stain_tangent) * bump_hand_bumps_rough.y;
    var out: Stained;
    out.position = frame.view_projection * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = straightened(place, normal);
    out.wall_uv = wall_uv;
    out.stain_uv = stain_uv;
    out.color = vec4<f32>(color.rgb * tint.rgb, color.a);
    out.specular_power = specular_power;
    out.surface = surface;
    out.wall_tangent = raised_tangent;
    out.wall_bitangent = cross(out.normal, raised_tangent) * wall_tangent.w * bump_hand_bumps_rough.y;
    out.stain_tangent = along;
    out.stain_bitangent = -cross(out.normal, along);
    out.bumps_wall_rough = bump_hand_bumps_rough.zw;
    out.wall_paint = wall_paint.rgb;
    SEEN_FROM_THE_EYE
    return out;
}

@fragment
fn fs_stain_darkens(input: Stained) -> @location(0) vec4<f32> {
    let texel = textureSample(albedo, albedo_sampler, input.stain_uv);
    let covered = saturate(texel.a * input.color.a);
    let kept = saturate(input.color.rgb * pow(texel.rgb, vec3<f32>(CONTENT_GAMMA)));
    return vec4<f32>(mix(vec3<f32>(1.0), kept, covered), 1.0);
}

struct Wall {
    bent: vec3<f32>,
    rough: f32,
}

fn stained_normal(input: Stained, wall: vec3<f32>, geometric: vec3<f32>, covered: f32) -> vec3<f32> {
    let own = textureSample(glow_map, albedo_sampler, input.stain_uv).xyz * 2.0 - 1.0;
    let strength = covered * input.bumps_wall_rough.x;
    let bent = input.wall_tangent * wall.x + input.wall_bitangent * wall.y + geometric * wall.z
        + (input.stain_tangent * own.x + input.stain_bitangent * own.y) * strength;
    if dot(bent, bent) > 0.000001 {
        return normalize(bent);
    }
    return geometric;
}

struct Covering {
    plain: Out,
    skin: Skin,
    normal: vec3<f32>,
    geometric: vec3<f32>,
    covered: f32,
}

fn plain_wall(input: Stained) -> Wall {
    let bent = textureSample(normal_map, albedo_sampler, input.wall_uv).xyz * 2.0 - 1.0;
    return Wall(bent, input.bumps_wall_rough.y);
}

fn covering(input: Stained, wall: Wall) -> Covering {
    let texel = textureSample(albedo, albedo_sampler, input.stain_uv);
    var data = textureSample(surface_map, albedo_sampler, input.stain_uv);
    let covered = saturate(texel.a * input.color.a);
    let geometric = normalize(input.normal);
    var surface = input.surface;
    if wall.rough > 0.0 {
        surface.y = mix(wall.rough, surface.y * data.g, covered);
        data.g = 1.0;
    }
    let skin = Skin(pow(texel.rgb, vec3<f32>(CONTENT_GAMMA)), 1.0, data, vec3<f32>(0.0));
    let plain = Out(
        input.position,
        input.world,
        input.normal,
        input.stain_uv,
        vec4<f32>(input.color.rgb, 1.0),
        input.specular_power,
        surface,
        vec4<f32>(0.0),
    );
    return Covering(plain, skin, stained_normal(input, wall.bent, geometric, covered), geometric, covered);
}

fn covered_light(stain: Covering) -> vec4<f32> {
    let ambient = frame.ambient.rgb;
    let colour = lit_skin(stain.plain, stain.skin, stain.normal, stain.geometric, ambient, ambient).rgb;
    return vec4<f32>(colour * stain.covered, stain.covered);
}

fn covered_light_probed(stain: Covering) -> vec4<f32> {
    let start = starting_light(stain.plain.world, stain.normal);
    let mirrored = mirrored_start(stain.plain, stain.normal);
    let colour = lit_skin(stain.plain, stain.skin, stain.normal, stain.geometric, start, mirrored).rgb;
    return vec4<f32>(colour * stain.covered, stain.covered);
}

@fragment
fn fs_stain_covers(input: Stained) -> @location(0) vec4<f32> {
    let stain = covering(input, plain_wall(input));
    if stain.covered < LEAST_COVERED {
        discard;
    }
    return covered_light(stain);
}

@fragment
fn fs_stain_covers_probed(input: Stained) -> @location(0) vec4<f32> {
    let stain = covering(input, plain_wall(input));
    if stain.covered < LEAST_COVERED {
        discard;
    }
    return covered_light_probed(stain);
}

const LEAST_COVERED: f32 = 0.004;
";

pub(super) const LAYERED_STAIN_SHADER: &str = "
fn with_layer_under(
    before: vec4<f32>,
    weight: f32,
    which: u32,
    step: Step,
    surfaces: texture_2d<f32>,
    bumps: texture_2d<f32>,
) -> vec4<f32> {
    if weight <= 0.0 {
        return before;
    }
    let layer = layers.layers[which];
    let repeat = layers.repeats_hardness[which];
    let uv = step.uv * repeat;
    let across = step.across * repeat;
    let down = step.down * repeat;
    let data = textureSampleGrad(surfaces, albedo_sampler, uv, across, down);
    let bump = textureSampleGrad(bumps, albedo_sampler, uv, across, down).xyz * 2.0 - 1.0;
    let rough = layer.metal_rough_shine_corners.y * data.g;
    return before + weight * vec4<f32>(bump.xy * layer.tint_bumps.w, bump.z, rough);
}

fn layered_wall(input: Stained) -> Wall {
    let weights = layer_weights(input.wall_paint, layers.repeats_hardness.w);
    let step = Step(input.wall_uv, dpdx(input.wall_uv), dpdy(input.wall_uv));
    var mixed = vec4<f32>(0.0);
    mixed = with_layer_under(mixed, weights.x, 0u, step, surface_1, bumps_1);
    mixed = with_layer_under(mixed, weights.y, 1u, step, surface_2, bumps_2);
    mixed = with_layer_under(mixed, weights.z, 2u, step, surface_3, bumps_3);
    let counts = select(0.0, 1.0, input.bumps_wall_rough.y > 0.0);
    return Wall(mixed.xyz, max(mixed.w, LEAST_ROUGH) * counts);
}

@fragment
fn fs_stain_covers_layers(input: Stained) -> @location(0) vec4<f32> {
    let stain = covering(input, layered_wall(input));
    if stain.covered < LEAST_COVERED {
        discard;
    }
    return covered_light(stain);
}

@fragment
fn fs_stain_covers_layers_probed(input: Stained) -> @location(0) vec4<f32> {
    let stain = covering(input, layered_wall(input));
    if stain.covered < LEAST_COVERED {
        discard;
    }
    return covered_light_probed(stain);
}
";

const FLAT: [(&str, &str); 2] = [("WHERE_IT_IS_SEEN", ""), ("SEEN_FROM_THE_EYE", "")];
const RAISED: [(&str, &str); 2] = [
    (
        "WHERE_IT_IS_SEEN",
        "@location(13) from_eye_depth: vec4<f32>,",
    ),
    (
        "SEEN_FROM_THE_EYE",
        "out.from_eye_depth = vec4<f32>(world - frame.camera_offset_texels.xyz, tint.w);",
    ),
];

const DARKENS: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Dst,
        dst_factor: wgpu::BlendFactor::Zero,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
};

struct Built {
    darkens: wgpu::RenderPipeline,
    covers: wgpu::RenderPipeline,
    covers_probed: wgpu::RenderPipeline,
}

struct OverLayers {
    covers: wgpu::RenderPipeline,
    covers_probed: wgpu::RenderPipeline,
}

#[derive(Clone, Copy)]
pub(super) struct Seen<'a> {
    pub scene: &'a Scene3,
    pub view: &'a Sight,
    pub variant: Variant,
    pub level: Relief,
}

struct Placed {
    solid: Solid,
    corners: Range<u64>,
    indices: Range<u64>,
    count: u32,
}

struct Kept {
    marks: Weak<Marks>,
    buffer: Option<wgpu::Buffer>,
    cuts: Vec<Option<Placed>>,
}

struct Shelf {
    kept: HashMap<(usize, usize), Kept>,
    places: Stream,
}

pub(super) struct Stains {
    built: [OnceLock<Built>; Variant::COUNT],
    over_layers: [OnceLock<OverLayers>; Variant::COUNT],
    over_relief: [OnceLock<Built>; 2 * relief::KINDS],
    shelf: Mutex<Shelf>,
    flat: Arc<Image>,
}

impl Default for Stains {
    fn default() -> Self {
        Stains {
            built: Default::default(),
            over_layers: Default::default(),
            over_relief: Default::default(),
            shelf: Mutex::new(Shelf {
                kept: HashMap::new(),
                places: Stream::vertices("tickora stain places", LEAST_PLACES),
            }),
            flat: Arc::new(Image {
                width: 1,
                height: 1,
                pixels: vec![128, 128, 255, 255],
            }),
        }
    }
}

struct One {
    buffer: wgpu::Buffer,
    corners: Range<u64>,
    indices: Range<u64>,
    count: u32,
    place: Range<u64>,
}

struct Run {
    pipeline: wgpu::RenderPipeline,
    textures: wgpu::BindGroup,
    ones: Vec<One>,
}

pub(super) struct Gathered {
    places: wgpu::Buffer,
    runs: Vec<Run>,
}

impl Gathered {
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        for run in &self.runs {
            pass.set_pipeline(&run.pipeline);
            pass.set_bind_group(1, &run.textures, &[]);
            for one in &run.ones {
                pass.set_vertex_buffer(0, one.buffer.slice(one.corners.clone()));
                pass.set_vertex_buffer(1, self.places.slice(one.place.clone()));
                pass.set_index_buffer(
                    one.buffer.slice(one.indices.clone()),
                    wgpu::IndexFormat::Uint32,
                );
                pass.draw_indexed(0..one.count, 0, 0..1);
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Under<'a> {
    Flat,
    Bumps(&'a Arc<Image>),
    Layers(&'a str),
    Raised(&'a Arc<Image>, &'a Arc<Image>),
    RaisedLayers(&'a str),
}

impl<'a> Under<'a> {
    fn of(scene: &Scene3, primitive: &'a Primitive) -> Under<'a> {
        let name = primitive.material.as_str();
        match &primitive.normal_map {
            Some(_) if layers::has_layers(scene, name) => Under::Layers(name),
            Some(map) => Under::Bumps(&map.image),
            None => Under::Flat,
        }
    }

    fn raised(scene: &'a Scene3, primitive: &'a Primitive, level: Relief) -> Option<Under<'a>> {
        let map = primitive.normal_map.as_ref()?;
        let name = primitive.material.as_str();
        let height = |name: &str| relief::height(scene, name, &scene.material(name), level);
        if layers::has_layers(scene, name) {
            let any = (0..LAYERS).any(|at| height(&layer_name(name, at)).is_some());
            return any.then_some(Under::RaisedLayers(name));
        }
        Some(Under::Raised(&map.image, height(name)?))
    }

    fn is_raised(&self) -> bool {
        matches!(self, Under::Raised(..) | Under::RaisedLayers(_))
    }

    fn is_layered(&self) -> bool {
        matches!(self, Under::Layers(_) | Under::RaisedLayers(_))
    }

    fn is(&self, other: &Under<'_>) -> bool {
        match (self, other) {
            (Under::Flat, Under::Flat) => true,
            (Under::Bumps(one), Under::Bumps(other)) => Arc::ptr_eq(one, other),
            (Under::Layers(one), Under::Layers(other)) => one == other,
            (Under::RaisedLayers(one), Under::RaisedLayers(other)) => one == other,
            (Under::Raised(one, high), Under::Raised(other, higher)) => {
                Arc::ptr_eq(one, other) && Arc::ptr_eq(high, higher)
            }
            _ => false,
        }
    }
}

struct Wanted<'a> {
    instance: &'a MeshInstance,
    model: Mat4,
    cut: &'a Cut,
    kept: (usize, usize),
    number: usize,
    under: usize,
}

fn put(bytes: &mut Vec<u8>, values: impl IntoIterator<Item = f32>) {
    for value in values {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
}

fn corner_bytes(bytes: &mut Vec<u8>, corner: &Corner) {
    put(bytes, corner.position);
    put(bytes, corner.normal);
    put(bytes, corner.wall_uv);
    put(bytes, corner.stain_uv);
    put(bytes, corner.wall_tangent);
    put(bytes, corner.stain_tangent);
    let shares = corner
        .color
        .map(|share| (share.clamp(0.0, 1.0) * 255.0).round() as u8);
    bytes.extend_from_slice(&shares);
    bytes.extend_from_slice(&corner.wall_paint);
}

fn place_bytes(
    bytes: &mut Vec<u8>,
    wanted: &Wanted<'_>,
    material: &Material,
    wall: &Material,
    own_bumps: bool,
    raised: bool,
) {
    let instance = wanted.instance;
    let primitive = &instance.mesh.primitives[wanted.cut.primitive];
    let size = instance.scale.abs();
    let bump = primitive.normal_map.as_ref().map_or(0.0, |map| map.scale);
    let bump = if size > 0.0 {
        (f64::from(bump) / size) as f32
    } else {
        0.0
    };
    let hand = if instance.scale < 0.0 { -1.0 } else { 1.0 };
    let own = if own_bumps { wanted.cut.bumps } else { 0.0 };
    let [x, y, z, _] = wanted.model.rows();
    put(
        bytes,
        [x, y, z].into_iter().flatten().map(|value| value as f32),
    );
    bytes.extend_from_slice(&material.bytes());
    let last = bytes.len() - 4;
    let layered = primitive.normal_map.is_some() && wall.drawn == Drawn::Layers;
    let wall_is_new = wall.shading == Shading::New || layered;
    let both_new = material.shading == Shading::New && wall_is_new;
    let wall_rough = if both_new {
        wall.rough.max(LEAST_ROUGH as f32)
    } else {
        0.0
    };
    put(bytes, [bump, hand, own, wall_rough]);
    if raised {
        bytes[last..last + 4].copy_from_slice(&wall.depth.to_le_bytes());
    }
}

impl Kept {
    fn of(renderer: &Renderer, marks: &Arc<Marks>, cuts: &[Cut], cost: &mut FrameCost) -> Kept {
        let mut bytes = Vec::new();
        let cuts = cuts
            .iter()
            .map(|cut| {
                let points = cut
                    .corners
                    .iter()
                    .map(|corner| corner.position.map(f64::from) as Vec3);
                let solid = Solid::around(points)?;
                let start = bytes.len() as u64;
                for corner in &cut.corners {
                    corner_bytes(&mut bytes, corner);
                }
                let middle = bytes.len() as u64;
                for index in &cut.indices {
                    bytes.extend_from_slice(&index.to_le_bytes());
                }
                Some(Placed {
                    solid,
                    corners: start..middle,
                    indices: middle..middle + cut.indices.len() as u64 * INDEX_BYTES,
                    count: cut.indices.len() as u32,
                })
            })
            .collect();
        let buffer = (!bytes.is_empty()).then(|| {
            cost.allocations += 1;
            cost.uploaded_kb += cost::kilobytes(bytes.len());
            let buffer = renderer.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("tickora stains"),
                size: bytes.len() as u64,
                usage: wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::INDEX
                    | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            renderer.queue.write_buffer(&buffer, 0, &bytes);
            buffer
        });
        Kept {
            marks: Arc::downgrade(marks),
            buffer,
            cuts,
        }
    }
}

pub(super) fn needed(scene: &Scene3) -> (bool, bool) {
    let marked = scene.instances.iter().filter_map(|instance| {
        let (_, cuts) = instance.marks.as_ref()?.of(&instance.mesh)?;
        Some((instance, cuts))
    });
    let mut stains = false;
    for (instance, cuts) in marked {
        for cut in cuts.iter() {
            stains = true;
            let under = &instance.mesh.primitives[cut.primitive];
            let covers = matches!(cut.paints, Paints::Covers);
            if covers && matches!(Under::of(scene, under), Under::Layers(_)) {
                return (true, true);
            }
        }
    }
    (stains, false)
}

pub(super) fn needed_on_relief(scene: &Scene3) -> relief::Raised {
    let mut found = relief::Raised::default();
    if !relief::has_heights(scene) {
        return found;
    }
    for instance in &scene.instances {
        let marks = instance.marks.as_ref();
        let Some((_, cuts)) = marks.and_then(|marks| marks.of(&instance.mesh)) else {
            continue;
        };
        for cut in cuts {
            let wall = &instance.mesh.primitives[cut.primitive];
            if let Some(under) = Under::raised(scene, wall, Relief::Full) {
                found.add(true, under.is_layered());
            }
        }
    }
    found
}

impl Stains {
    pub(super) fn build(
        &self,
        renderer: &Renderer,
        is_over_layers: bool,
        variant: Variant,
        cost: &mut FrameCost,
    ) {
        self.built(renderer, variant, cost);
        if is_over_layers {
            self.over_layers(renderer, false, variant, cost);
        }
    }

    fn built(&self, renderer: &Renderer, variant: Variant, cost: &mut FrameCost) -> &Built {
        self.built[variant.index()].get_or_init(|| {
            let _building = device::lock_building();
            let start = Instant::now();
            let built = build(renderer, variant);
            cost.pipelines_created += 3;
            cost.pipelines_ms += cost::milliseconds(start);
            built
        })
    }

    fn over_layers(
        &self,
        renderer: &Renderer,
        probed: bool,
        variant: Variant,
        cost: &mut FrameCost,
    ) -> &wgpu::RenderPipeline {
        let both = self.over_layers[variant.index()].get_or_init(|| {
            let _building = device::lock_building();
            let start = Instant::now();
            let built = build_over_layers(renderer, variant);
            cost.pipelines_created += 2;
            cost.pipelines_ms += cost::milliseconds(start);
            built
        });
        if probed {
            &both.covers_probed
        } else {
            &both.covers
        }
    }

    pub(super) fn build_raised(
        &self,
        renderer: &Renderer,
        level: Relief,
        variant: Variant,
        layered: bool,
        cost: &mut FrameCost,
    ) {
        self.over_relief(renderer, level, variant, layered, cost);
    }

    fn over_relief(
        &self,
        renderer: &Renderer,
        level: Relief,
        variant: Variant,
        layered: bool,
        cost: &mut FrameCost,
    ) -> &Built {
        let slot = 2 * relief::kind(level, variant) + usize::from(layered);
        self.over_relief[slot].get_or_init(|| {
            let _building = device::lock_building();
            let start = Instant::now();
            let built = build_on_relief(renderer, level, variant, layered);
            cost.pipelines_created += 3;
            cost.pipelines_ms += cost::milliseconds(start);
            built
        })
    }

    pub(super) fn gather(
        &self,
        renderer: &Renderer,
        seen: Seen<'_>,
        texture_of: &mut TextureOf<'_>,
        cost: &mut FrameCost,
    ) -> Result<Option<Gathered>, String> {
        let Seen {
            scene,
            view,
            variant,
            level: relief,
        } = seen;
        let relief = if relief::has_heights(scene) {
            relief
        } else {
            Relief::Off
        };
        let mut shelf = self.shelf.lock().unwrap_or_else(|e| e.into_inner());
        let Shelf { kept, places } = &mut *shelf;
        kept.retain(|_, kept| kept.marks.strong_count() > 0);
        let mut unders: Vec<Under<'_>> = Vec::new();
        let mut raised: HashMap<*const Primitive, Option<Under<'_>>> = HashMap::new();
        let mut wanted: Vec<Wanted<'_>> = Vec::new();
        let mut looks: Vec<(Arc<str>, usize)> = Vec::new();
        for instance in &scene.instances {
            let Some(marks) = &instance.marks else {
                continue;
            };
            let Some((level, cuts)) = marks.of(&instance.mesh) else {
                continue;
            };
            let key = (Arc::as_ptr(marks) as usize, level);
            let model = instance.model();
            let known = kept
                .entry(key)
                .or_insert_with(|| Kept::of(renderer, marks, cuts, cost));
            for (number, cut) in cuts.iter().enumerate() {
                let Some(placed) = &known.cuts[number] else {
                    continue;
                };
                let wall = &instance.mesh.primitives[cut.primitive];
                let raised = match relief {
                    Relief::Off => None,
                    _ => *raised
                        .entry(std::ptr::from_ref(wall))
                        .or_insert_with(|| Under::raised(scene, wall, relief)),
                };
                let beneath = match (raised, cut.paints) {
                    (Some(raised), _) => raised,
                    (None, Paints::Darkens) => Under::Flat,
                    (None, Paints::Covers) => Under::of(scene, wall),
                };
                let known_under = unders.iter().position(|known| known.is(&beneath));
                let under = known_under.unwrap_or_else(|| {
                    unders.push(beneath);
                    unders.len() - 1
                });
                let look = (cut.material.clone(), under);
                if !looks.contains(&look) {
                    looks.push(look);
                }
                if !view.reaches(&placed.solid.placed(&model)) {
                    continue;
                }
                wanted.push(Wanted {
                    instance,
                    model,
                    cut,
                    kept: key,
                    number,
                    under,
                });
            }
        }
        let started = Instant::now();
        let textures: HashMap<(Arc<str>, usize), wgpu::BindGroup> = looks
            .into_iter()
            .map(|(name, under)| {
                let bumps = scene.textures.get(&bumps_picture_name(&name));
                let (normal, height, layered) = match unders[under] {
                    Under::Flat => (Some(&self.flat), None, None),
                    Under::Bumps(map) => (Some(map), None, None),
                    Under::Raised(map, height) => (Some(map), Some(height), None),
                    Under::Layers(wall) | Under::RaisedLayers(wall) => {
                        let mixing = scene.material(wall);
                        let layered = Layered::of(scene, wall, &mixing, relief);
                        (None, None, Some(layered))
                    }
                };
                let group = texture_of(shade::Pictures {
                    albedo: scene.textures.get(name.as_ref()),
                    normal,
                    surface: scene.textures.get(&surface_picture_name(&name)),
                    glow: Some(bumps.unwrap_or(&self.flat)),
                    height,
                    cut_out: false,
                    layered,
                    stain: true,
                });
                ((name, under), group)
            })
            .collect();
        cost.textures_ms += cost::milliseconds(started);
        let probed = scene.indirect.active();
        if textures.is_empty() {
            return Ok(None);
        }
        let built = self.built(renderer, variant, cost);
        for under in unders.iter().filter(|under| under.is_raised()) {
            self.over_relief(renderer, relief, variant, under.is_layered(), cost);
        }
        if unders.iter().any(|under| matches!(under, Under::Layers(_))) {
            self.over_layers(renderer, probed, variant, cost);
        }
        if wanted.is_empty() {
            return Ok(None);
        }
        let layer = |one: &Wanted<'_>| {
            let cut = one.cut;
            (cut.order, cut.material.clone(), cut.paints, one.under)
        };
        wanted.sort_by_cached_key(layer);
        let covers = if probed {
            &built.covers_probed
        } else {
            &built.covers
        };
        places.bytes.clear();
        let mut runs = Vec::new();
        for run in wanted.chunk_by(|one, next| layer(one) == layer(next)) {
            let name = run[0].cut.material.as_ref();
            let material = scene.material(name);
            let bumped = scene.textures.contains_key(&bumps_picture_name(name));
            let textures = &textures[&(run[0].cut.material.clone(), run[0].under)];
            let mut ones = Vec::with_capacity(run.len());
            for one in run {
                let start = places.bytes.len() as u64;
                let primitive = &one.instance.mesh.primitives[one.cut.primitive];
                let bumpy = primitive.normal_map.is_some();
                let wall = layers::lit_material(scene, &primitive.material, bumpy);
                let raised = unders[one.under].is_raised();
                place_bytes(&mut places.bytes, one, &material, &wall, bumped, raised);
                let end = places.bytes.len() as u64;
                let known = &kept[&one.kept];
                let (Some(buffer), Some(placed)) = (&known.buffer, &known.cuts[one.number]) else {
                    continue;
                };
                cost.draws += 1;
                cost.triangles += placed.count / 3;
                ones.push(One {
                    buffer: buffer.clone(),
                    corners: placed.corners.clone(),
                    indices: placed.indices.clone(),
                    count: placed.count,
                    place: start..end,
                });
            }
            let under = &unders[run[0].under];
            let over = under
                .is_raised()
                .then(|| self.over_relief(renderer, relief, variant, under.is_layered(), cost));
            let pipeline = match (run[0].cut.paints, over) {
                (Paints::Darkens, Some(over)) => &over.darkens,
                (Paints::Covers, Some(over)) if probed => &over.covers_probed,
                (Paints::Covers, Some(over)) => &over.covers,
                (Paints::Darkens, None) => &built.darkens,
                (Paints::Covers, None) => match under {
                    Under::Layers(_) => self.over_layers(renderer, probed, variant, cost),
                    _ => covers,
                },
            };
            runs.push(Run {
                pipeline: pipeline.clone(),
                textures: textures.clone(),
                ones,
            });
        }
        let places = places
            .upload(&renderer.device, &renderer.queue, cost)
            .ok_or("the places of the stains were lost")?;
        Ok(Some(Gathered { places, runs }))
    }
}

fn parts(
    renderer: &Renderer,
    variant: Variant,
    pictures: &wgpu::BindGroupLayout,
    shaders: &[&str],
) -> (wgpu::ShaderModule, wgpu::PipelineLayout) {
    let device = &renderer.device;
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora stains"),
        source: wgpu::ShaderSource::Wgsl(
            [super::mesh_shader(variant), shaders.concat()]
                .concat()
                .into(),
        ),
    });
    let mesh = &renderer.mesh;
    let mut groups = vec![Some(&mesh.frame_layout), Some(pictures)];
    if variant.occluded {
        groups.push(Some(&mesh.occluded.openness_layout));
    }
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("tickora stains"),
        bind_group_layouts: &groups,
        ..Default::default()
    });
    (module, layout)
}

fn marked(shader: &str, marks: [(&str, &str); 2]) -> String {
    marks
        .into_iter()
        .fold(shader.to_string(), |source, (mark, code)| {
            source.replace(mark, code)
        })
}

fn build_on_relief(renderer: &Renderer, level: Relief, variant: Variant, layered: bool) -> Built {
    let own = marked(STAIN_SHADER, RAISED);
    let (pictures, stains, under, fragments) = match layered {
        true => (
            &renderer.mesh.relief.stained_layers,
            [&own, LAYERED_STAIN_SHADER].concat(),
            LAYERS_SHADER,
            ["fs_stain_covers_layers", "fs_stain_covers_layers_probed"],
        ),
        false => (
            &renderer.mesh.relief.one,
            own,
            "",
            ["fs_stain_covers", "fs_stain_covers_probed"],
        ),
    };
    let stains = relief::stain_shader(level, layered, &stains);
    let (module, layout) = parts(renderer, variant, pictures, &[under, &stains]);
    let over = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
    let made = |fragment, blend| pipeline(&renderer.device, &module, &layout, fragment, blend);
    let [covers, covers_probed] = fragments;
    Built {
        darkens: made("fs_stain_darkens", DARKENS),
        covers: made(covers, over),
        covers_probed: made(covers_probed, over),
    }
}

fn build_over_layers(renderer: &Renderer, variant: Variant) -> OverLayers {
    let pictures = &renderer.mesh.layered.stain_layout;
    let stains = marked(STAIN_SHADER, FLAT);
    let shaders = [LAYERS_SHADER, &stains, LAYERED_STAIN_SHADER];
    let (module, layout) = parts(renderer, variant, pictures, &shaders);
    let over = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
    let made = |fragment| pipeline(&renderer.device, &module, &layout, fragment, over);
    OverLayers {
        covers: made("fs_stain_covers_layers"),
        covers_probed: made("fs_stain_covers_layers_probed"),
    }
}

fn build(renderer: &Renderer, variant: Variant) -> Built {
    let pictures = &renderer.mesh.bumped_texture_layout;
    let (module, layout) = parts(renderer, variant, pictures, &[&marked(STAIN_SHADER, FLAT)]);
    let over = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
    let made = |fragment, blend| pipeline(&renderer.device, &module, &layout, fragment, blend);
    Built {
        darkens: made("fs_stain_darkens", DARKENS),
        covers: made("fs_stain_covers", over),
        covers_probed: made("fs_stain_covers_probed", over),
    }
}

fn pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    fragment: &str,
    blend: wgpu::BlendState,
) -> wgpu::RenderPipeline {
    let corners = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x2,
        3 => Float32x2,
        4 => Float32x4,
        5 => Float32x3,
        6 => Unorm8x4,
        14 => Unorm8x4
    ];
    let row = |place: u64, shader_location: u32| wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x4,
        offset: place * 16,
        shader_location,
    };
    let places = [
        row(0, 7),
        row(1, 8),
        row(2, 9),
        row(3, 10),
        row(4, 11),
        row(6, 12),
        row(7, 13),
    ];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("tickora stains"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_stain"),
            compilation_options: Default::default(),
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: CORNER_BYTES,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &corners,
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: PLACED_BYTES,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &places,
                }),
            ],
        },
        primitive: wgpu::PrimitiveState {
            topology: TRIANGLES,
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
            module,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: LIGHT_FORMAT,
                blend: Some(blend),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
