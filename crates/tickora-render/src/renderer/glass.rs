use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Instant;

use super::cost::{self, FrameCost};
use super::geometry::Batch;
use super::mirrors::Area;
use super::scratch::{Scratch, Slot};
use super::{
    DEPTH_FORMAT, Draw, LIGHT_FORMAT, MeshBuffers, MeshPipelines, air, device, mesh_buffers,
    mesh_shader, uniform_entry,
};
use crate::camera::{NEAR_PLANE, PerspectiveCamera};
use crate::glass::{Faces, Pane, Shape, farthest_first};
use crate::image::Image;
use crate::mesh::Mesh;
use crate::particles::Sprite;
use crate::scene3::{MeshInstance, Scene3};

const MOST_BEND_CM: f64 = 20.0;
const MOST_SHIFT: f64 = 0.25;
const SPARE_PIXELS: f64 = 2.0;
const FLAT: [u8; 4] = [128, 128, 255, 255];
const ONE_SIDED_LIGHT: &str = "max(dot(normal, direction), 0.0)";
const LIGHT_FROM_BOTH_SIDES: &str = "reaching(dot(normal, direction))";
const FINE_SHADOW: &str = "shadow_filter(shadow, uv, depth, i32(frame.counts.z))";
const QUICK_SHADOW: &str = "shadow_filter(shadow, uv, depth, 2)";

const GLASS_SHADER: &str = "
const SHARE_FROM_BEHIND: f32 = 0.5;

@group(2) @binding(7) var behind_sampler: sampler;

struct Glass {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) tangent: vec3<f32>,
    @location(5) bitangent: vec3<f32>,
    @location(6) @interpolate(flat) surface: vec4<f32>,
    @location(7) @interpolate(flat) glow: vec4<f32>,
    @location(8) @interpolate(flat) clear_bend: vec2<f32>,
}

fn reaching(facing: f32) -> f32 {
    return max(facing, -SHARE_FROM_BEHIND * facing);
}

fn placed_glass(
    place: Place,
    position: vec3<f32>,
    normal: vec3<f32>,
    tangent: vec4<f32>,
    numbers: vec4<f32>,
) -> Glass {
    let world = placed(place, position);
    var out: Glass;
    out.position = frame.view_projection * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = straightened(place, normal);
    out.tangent = turned(place, tangent.xyz) * numbers.x;
    out.bitangent = cross(out.normal, out.tangent) * tangent.w * numbers.y;
    out.clear_bend = numbers.zw;
    return out;
}

@vertex
fn vs_glass(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(6) row_x: vec4<f32>,
    @location(7) row_y: vec4<f32>,
    @location(8) row_z: vec4<f32>,
    @location(9) numbers: vec4<f32>,
    @location(10) surface: vec4<f32>,
    @location(11) glow: vec4<f32>,
    @location(12) tint: vec4<f32>,
    @location(13) paint: vec4<f32>,
) -> Glass {
    var out = placed_glass(Place(row_x, row_y, row_z), position, normal, vec4<f32>(0.0), numbers);
    out.uv = uv;
    out.color = painted(color, tint, paint, 0.0);
    out.surface = surface;
    out.glow = glow;
    return out;
}

@vertex
fn vs_glass_bumped(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(5) tangent: vec4<f32>,
    @location(6) row_x: vec4<f32>,
    @location(7) row_y: vec4<f32>,
    @location(8) row_z: vec4<f32>,
    @location(9) numbers: vec4<f32>,
    @location(10) surface: vec4<f32>,
    @location(11) glow: vec4<f32>,
    @location(12) tint: vec4<f32>,
    @location(13) paint: vec4<f32>,
) -> Glass {
    var out = placed_glass(Place(row_x, row_y, row_z), position, normal, tangent, numbers);
    out.uv = uv;
    out.color = painted(color, tint, paint, 0.0);
    out.surface = surface;
    out.glow = glow;
    return out;
}

struct Look {
    normal: vec3<f32>,
    geometric: vec3<f32>,
    base: vec3<f32>,
    hidden: f32,
    data: vec4<f32>,
    passes: vec3<f32>,
}

fn looked_at(input: Glass) -> Look {
    if is_cut(input.world) {
        discard;
    }
    let texel = textureSample(albedo, albedo_sampler, input.uv);
    let bump = textureSample(normal_map, albedo_sampler, input.uv).xyz * 2.0 - 1.0;
    let base = pow(texel.rgb, vec3<f32>(CONTENT_GAMMA));
    let to_camera = normalize(frame.camera_offset_texels.xyz - input.world);
    let straight = normalize(input.normal);
    let bent = normalize(
        input.tangent * bump.x + input.bitangent * bump.y + straight * max(bump.z, 0.01),
    );
    let side = select(1.0, -1.0, dot(straight, to_camera) < 0.0);
    var look: Look;
    look.geometric = straight * side;
    look.normal = bent * side;
    look.base = base;
    look.hidden = texel.a * (1.0 - input.clear_bend.x);
    look.data = textureSample(surface_map, albedo_sampler, input.uv);
    let tint = saturate(input.color.rgb * mix(vec3<f32>(1.0), base, texel.a));
    look.passes = tint * (1.0 - look.hidden);
    return look;
}

fn mirrored_away(input: Glass, look: Look) -> vec3<f32> {
    let to_camera = normalize(frame.camera_offset_texels.xyz - input.world);
    let shade = shade_of(input.surface, look.data, vec3<f32>(0.0), look.normal, to_camera, 0.0);
    return 1.0 - shade.mirror;
}

fn given_light(input: Glass, look: Look, passes: vec3<f32>) -> vec3<f32> {
    let glowing = textureSample(glow_map, albedo_sampler, input.uv).rgb;
    let skin = Skin(look.base * look.hidden, 1.0, look.data, glowing);
    let plain = Out(
        input.position,
        input.world,
        look.normal,
        input.uv,
        input.color,
        vec4<f32>(0.0),
        input.surface,
        vec4<f32>(input.glow.rgb, 0.0),
    );
    let start = starting_light(input.world, look.normal);
    let mirror_start = mirrored_start(plain, look.normal);
    let own = lit_skin(plain, skin, look.normal, look.geometric, start, mirror_start).rgb;
    let from_eye = input.world - air.eye_near.xyz;
    let distance = max(length(from_eye), 0.0001);
    let direction = from_eye / distance;
    let veil = seen_through_fog(vec3<f32>(0.0), direction, distance);
    let left = seen_through_fog(vec3<f32>(1.0), direction, distance) - veil;
    return min(own * left + veil * (1.0 - passes), vec3<f32>(MOST_LIGHT));
}

@fragment
fn fs_glass_passes(input: Glass) -> @location(0) vec4<f32> {
    let look = looked_at(input);
    return vec4<f32>(look.passes * mirrored_away(input, look), 1.0);
}

@fragment
fn fs_glass_gives(input: Glass) -> @location(0) vec4<f32> {
    let look = looked_at(input);
    let passes = look.passes * mirrored_away(input, look);
    return vec4<f32>(given_light(input, look, passes), 1.0);
}

fn shifted(input: Glass, look: Look) -> vec2<f32> {
    let size = vec2<f32>(textureDimensions(lit_buffer));
    let from_eye = input.world - air.eye_near.xyz;
    let depth = max(dot(from_eye, air.forward.xyz), air.eye_near.w);
    let aside = vec2<f32>(
        dot(look.normal, normalize(air.right_area_count.xyz)) / length(air.right_area_count.xyz),
        -dot(look.normal, normalize(air.up.xyz)) / length(air.up.xyz),
    );
    let far = 0.5 * MOST_BEND_CM * input.clear_bend.y / depth;
    let shift = clamp(aside * far, vec2<f32>(-MOST_SHIFT), vec2<f32>(MOST_SHIFT));
    let straight = input.position.xy / size;
    let half_pixel = 0.5 / size;
    let moved = clamp(straight - shift, half_pixel, 1.0 - half_pixel);
    let first = vec2<i32>(floor(moved * size - 0.5));
    let last = vec2<i32>(size) - 1;
    var nearest = 0.0;
    for (var at = 0; at < 4; at = at + 1) {
        let texel = clamp(first + vec2<i32>(at % 2, at / 2), vec2<i32>(0), last);
        nearest = max(nearest, textureLoad(scene_depth, texel, 0));
    }
    return select(moved, straight, nearest > input.position.z);
}

@fragment
fn fs_glass_bends(input: Glass) -> @location(0) vec4<f32> {
    let look = looked_at(input);
    let passes = look.passes * mirrored_away(input, look);
    let behind = textureSampleLevel(lit_buffer, behind_sampler, shifted(input, look), 0.0).rgb;
    let colour = behind * passes + given_light(input, look, passes);
    return vec4<f32>(min(colour, vec3<f32>(MOST_LIGHT)), 1.0);
}

@fragment
fn fs_glass_unlit_passes(input: Glass) -> @location(0) vec4<f32> {
    return vec4<f32>(looked_at(input).passes, 1.0);
}

@fragment
fn fs_glass_unlit_gives(input: Glass) -> @location(0) vec4<f32> {
    let look = looked_at(input);
    return vec4<f32>(input.color.rgb * look.base * look.hidden, 1.0);
}
";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Side {
    Both,
    Clockwise,
    Counterclockwise,
}

impl Side {
    fn other(self) -> Side {
        match self {
            Side::Both => Side::Both,
            Side::Clockwise => Side::Counterclockwise,
            Side::Counterclockwise => Side::Clockwise,
        }
    }

    fn culled(self) -> Option<wgpu::Face> {
        match self {
            Side::Both => None,
            Side::Clockwise => Some(wgpu::Face::Front),
            Side::Counterclockwise => Some(wgpu::Face::Back),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Does {
    Passes,
    Gives,
    Bends,
    PassesUnlit,
    GivesUnlit,
}

impl Does {
    fn fragment(self) -> &'static str {
        match self {
            Does::Passes => "fs_glass_passes",
            Does::Gives => "fs_glass_gives",
            Does::Bends => "fs_glass_bends",
            Does::PassesUnlit => "fs_glass_unlit_passes",
            Does::GivesUnlit => "fs_glass_unlit_gives",
        }
    }

    fn blend(self) -> Option<wgpu::BlendState> {
        let (src_factor, dst_factor) = match self {
            Does::Passes | Does::PassesUnlit => (wgpu::BlendFactor::Zero, wgpu::BlendFactor::Src),
            Does::Gives | Does::GivesUnlit => (wgpu::BlendFactor::One, wgpu::BlendFactor::One),
            Does::Bends => return None,
        };
        let color = wgpu::BlendComponent {
            src_factor,
            dst_factor,
            operation: wgpu::BlendOperation::Add,
        };
        Some(wgpu::BlendState {
            color,
            alpha: wgpu::BlendComponent::REPLACE,
        })
    }
}

type Wanted = (Does, Side, bool);
type Shapes = HashMap<(usize, usize), (Weak<Mesh>, Option<Shape>)>;

struct Built {
    module: wgpu::ShaderModule,
    group_layout: wgpu::BindGroupLayout,
    layout: wgpu::PipelineLayout,
    sampler: wgpu::Sampler,
}

pub(super) struct Glass {
    built: OnceLock<Built>,
    pipelines: Mutex<HashMap<Wanted, wgpu::RenderPipeline>>,
    shapes: Mutex<Shapes>,
    flat: Arc<Image>,
}

impl Default for Glass {
    fn default() -> Self {
        Glass {
            built: OnceLock::new(),
            pipelines: Mutex::default(),
            shapes: Mutex::default(),
            flat: Arc::new(Image {
                width: 1,
                height: 1,
                pixels: FLAT.to_vec(),
            }),
        }
    }
}

pub(super) struct Piece<'a> {
    batch: &'a Batch,
    textures: &'a wgpu::BindGroup,
    bumped: bool,
    bend: f64,
    faces: Faces,
    is_mirrored: bool,
    pane: Pane,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Sprites(Range<u32>),
    Panes(Range<usize>),
}

pub(super) fn steps(sprites: &mut [Sprite], pieces: &[Piece<'_>]) -> Vec<Step> {
    let panes: Vec<Pane> = pieces.iter().map(|piece| piece.pane).collect();
    steps_between(sprites, &panes)
}

fn steps_between(sprites: &mut [Sprite], panes: &[Pane]) -> Vec<Step> {
    let after = |sprite: &Sprite| {
        let before = |pane: &Pane| pane.is_farther_than(sprite.at, sprite.away);
        panes.iter().rposition(before).map_or(0, |last| last + 1)
    };
    if !panes.is_empty() {
        sprites.sort_by_cached_key(after);
    }
    let mut steps = Vec::new();
    let (mut drawn, mut shown) = (0, 0);
    while shown < sprites.len() {
        let place = after(&sprites[shown]);
        if place > drawn {
            steps.push(Step::Panes(drawn..place));
            drawn = place;
        }
        let same = sprites[shown..].iter().take_while(|it| after(it) == place);
        let end = shown + same.count();
        steps.push(Step::Sprites(shown as u32..end as u32));
        shown = end;
    }
    if drawn < panes.len() {
        steps.push(Step::Panes(drawn..panes.len()));
    }
    steps
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Stroke {
    piece: usize,
    side: Side,
    bends: bool,
}

fn strokes(piece: usize, faces: Faces, is_mirrored: bool, bends: bool) -> Vec<Stroke> {
    let stroke = |side, bends| Stroke { piece, side, bends };
    match faces {
        Faces::Once => vec![stroke(Side::Both, bends)],
        Faces::Doubled => vec![stroke(Side::Clockwise, bends)],
        Faces::Around { outward } => {
            let near = if outward == is_mirrored {
                Side::Counterclockwise
            } else {
                Side::Clockwise
            };
            vec![stroke(near.other(), false), stroke(near, bends)]
        }
    }
}

pub(super) struct GlassPass<'a> {
    pub pieces: &'a [Piece<'a>],
    pub meshes: &'a MeshBuffers<'a>,
    pub places: &'a wgpu::Buffer,
    pub mesh: &'a MeshPipelines,
    pub scratch: &'a Scratch,
    pub camera: &'a PerspectiveCamera,
    pub size: (u32, u32),
    pub frame_group: &'a wgpu::BindGroup,
    pub air: &'a wgpu::Buffer,
    pub depth: &'a wgpu::TextureView,
    pub output: &'a wgpu::TextureView,
    pub is_lit: bool,
    pub area: Option<Area>,
}

pub(super) fn sampled(
    binding: u32,
    sample_type: wgpu::TextureSampleType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

pub(super) fn shader_over(surfaces: String) -> String {
    let numbers = format!(
        "\nconst MOST_BEND_CM: f32 = {MOST_BEND_CM:?};\nconst MOST_SHIFT: f32 = {MOST_SHIFT:?};\n"
    );
    [
        surfaces,
        air::AIR_SHADER.replace("@group(1)", "@group(2)"),
        numbers,
        GLASS_SHADER.to_string(),
    ]
    .concat()
}

pub(super) fn with_quick_shadows(shader: String) -> String {
    shader.replace(FINE_SHADOW, QUICK_SHADOW)
}

fn shader() -> String {
    let shared = mesh_shader(false).replace(ONE_SIDED_LIGHT, LIGHT_FROM_BOTH_SIDES);
    shader_over(with_quick_shadows(shared))
}

fn build(device: &wgpu::Device, mesh: &MeshPipelines) -> Built {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora glass"),
        source: wgpu::ShaderSource::Wgsl(shader().into()),
    });
    let group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora glass"),
        entries: &[
            sampled(3, wgpu::TextureSampleType::Float { filterable: true }),
            sampled(4, wgpu::TextureSampleType::Depth),
            uniform_entry(5, air::UNIFORM_SIZE),
            wgpu::BindGroupLayoutEntry {
                binding: 7,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("tickora glass"),
        bind_group_layouts: &[
            Some(&mesh.frame_layout),
            Some(&mesh.bumped_texture_layout),
            Some(&group_layout),
        ],
        ..Default::default()
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("tickora behind glass"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    Built {
        module,
        group_layout,
        layout,
        sampler,
    }
}

fn pipeline(
    device: &wgpu::Device,
    built: &Built,
    (does, side, bumped): Wanted,
) -> wgpu::RenderPipeline {
    let (vertex, used) = if bumped {
        ("vs_glass_bumped", 4)
    } else {
        ("vs_glass", 3)
    };
    let buffers = mesh_buffers();
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("tickora glass"),
        layout: Some(&built.layout),
        vertex: wgpu::VertexState {
            module: &built.module,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers: &buffers[..used],
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: side.culled(),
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
            module: &built.module,
            entry_point: Some(does.fragment()),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: LIGHT_FORMAT,
                blend: does.blend(),
                write_mask: wgpu::ColorWrites::COLOR,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) struct Region {
    pub from: (u32, u32),
    pub size: (u32, u32),
}

fn region(pane: &Pane, bend: f64, camera: &PerspectiveCamera, size: (u32, u32)) -> Region {
    let (width, height) = (f64::from(size.0), f64::from(size.1));
    let projection = camera.view_projection(size.0, size.1);
    let whole = Region { from: (0, 0), size };
    let clips = pane
        .corners
        .map(|[x, y, z]| projection.apply([x, y, z, 1.0]));
    let nearest = clips
        .iter()
        .map(|clip| clip[3])
        .fold(f64::INFINITY, f64::min);
    if nearest <= NEAR_PLANE {
        return whole;
    }
    let across = 1.0 / (camera.fov.to_radians() / 2.0).tan();
    let shift = 0.5 * MOST_BEND_CM * bend / nearest * across;
    let spare = [shift * width, shift * width].map(|part| part + SPARE_PIXELS);
    let most = [MOST_SHIFT * width, MOST_SHIFT * height].map(|part| part + SPARE_PIXELS);
    let spare = [spare[0].min(most[0]), spare[1].min(most[1])];
    let ends = |axis: usize, side: f64, long: f64| {
        let places = clips.map(|clip| (0.5 + side * 0.5 * clip[axis] / clip[3]) * long);
        let least = places.into_iter().fold(f64::INFINITY, f64::min) - spare[axis];
        let most = places.into_iter().fold(f64::NEG_INFINITY, f64::max) + spare[axis];
        let least = least.floor().clamp(0.0, long) as u32;
        let most = most.ceil().clamp(0.0, long) as u32;
        (least, most.saturating_sub(least))
    };
    let (left, wide) = ends(0, 1.0, width);
    let (top, high) = ends(1, -1.0, height);
    Region {
        from: (left, top),
        size: (wide, high),
    }
}

impl Glass {
    pub(super) fn flat(&self) -> &Arc<Image> {
        &self.flat
    }

    fn shape(&self, instance: &MeshInstance, primitive: usize) -> Option<Shape> {
        let mut shapes = self.shapes.lock().unwrap_or_else(|e| e.into_inner());
        let key = (Arc::as_ptr(&instance.mesh) as usize, primitive);
        let (_, shape) = shapes.entry(key).or_insert_with(|| {
            let part = &instance.mesh.primitives[primitive];
            (Arc::downgrade(&instance.mesh), Shape::of(part))
        });
        *shape
    }

    pub(super) fn gather<'a>(
        &self,
        scene: &Scene3,
        camera: &PerspectiveCamera,
        draws: &'a [Draw],
    ) -> Vec<Piece<'a>> {
        self.shapes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|_, (mesh, _)| mesh.strong_count() > 0);
        let mut pieces: Vec<Option<Piece<'a>>> = Vec::new();
        for draw in draws {
            let Some(bend) = draw.glass else {
                continue;
            };
            for batch in &draw.batches {
                let instance = &scene.instances[batch.instance];
                let Some(shape) = self.shape(instance, batch.primitive) else {
                    continue;
                };
                pieces.push(Some(Piece {
                    batch,
                    textures: &draw.textures,
                    bumped: draw.bumped,
                    bend: f64::from(bend),
                    faces: shape.faces,
                    is_mirrored: instance.scale < 0.0,
                    pane: Pane::placed(&shape, &instance.model(), camera.location),
                }));
            }
        }
        let panes: Vec<Pane> = pieces.iter().flatten().map(|piece| piece.pane).collect();
        farthest_first(&panes)
            .into_iter()
            .filter_map(|at| pieces[at].take())
            .collect()
    }

    fn pipeline(
        &self,
        device: &wgpu::Device,
        mesh: &MeshPipelines,
        wanted: Wanted,
        cost: &mut FrameCost,
    ) -> wgpu::RenderPipeline {
        let mut pipelines = self.pipelines.lock().unwrap_or_else(|e| e.into_inner());
        pipelines
            .entry(wanted)
            .or_insert_with(|| {
                let _building = device::lock_building();
                let start = Instant::now();
                let built = self.built.get_or_init(|| build(device, mesh));
                let pipeline = pipeline(device, built, wanted);
                cost.pipelines_created += 1;
                cost.pipelines_ms += cost::milliseconds(start);
                pipeline
            })
            .clone()
    }

    pub(super) fn get_ready(
        &self,
        device: &wgpu::Device,
        mesh: &MeshPipelines,
        draws: &[Draw],
        cost: &mut FrameCost,
    ) {
        for draw in draws {
            let Some(bend) = draw.glass else {
                continue;
            };
            for side in [Side::Both, Side::Clockwise, Side::Counterclockwise] {
                for does in [Does::Passes, Does::Gives] {
                    self.pipeline(device, mesh, (does, side, draw.bumped), cost);
                }
                if bend > 0.0 {
                    self.pipeline(device, mesh, (Does::Bends, side, draw.bumped), cost);
                }
            }
        }
    }

    pub(super) fn record(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        asked: &GlassPass<'_>,
        shown: Range<usize>,
        cost: &mut FrameCost,
    ) {
        let strokes: Vec<Stroke> = shown
            .flat_map(|at| {
                let piece = &asked.pieces[at];
                let bends = asked.is_lit && piece.bend > 0.0;
                strokes(at, piece.faces, piece.is_mirrored, bends)
            })
            .collect();
        let ways: [Does; 2] = if asked.is_lit {
            [Does::Passes, Does::Gives]
        } else {
            [Does::PassesUnlit, Does::GivesUnlit]
        };
        let ready: Vec<Vec<wgpu::RenderPipeline>> = strokes
            .iter()
            .map(|stroke| {
                let ways: &[Does] = if stroke.bends { &[Does::Bends] } else { &ways };
                let bumped = asked.pieces[stroke.piece].bumped;
                ways.iter()
                    .map(|does| {
                        let wanted = (*does, stroke.side, bumped);
                        self.pipeline(device, asked.mesh, wanted, cost)
                    })
                    .collect()
            })
            .collect();
        let Some(built) = self.built.get() else {
            return;
        };
        let bends = strokes.iter().any(|stroke| stroke.bends);
        let copied = if bends { asked.size } else { (1, 1) };
        let slot = if bends { Slot::Behind } else { Slot::Nothing };
        let behind = asked.scratch.view(device, slot, copied);
        let entry = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tickora glass"),
            layout: &built.group_layout,
            entries: &[
                entry(3, &behind),
                entry(4, asked.depth),
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: asked.air.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::Sampler(&built.sampler),
                },
            ],
        });
        let mut start = 0;
        while start < strokes.len() {
            let more = strokes[start + 1..].iter().take_while(|it| !it.bends);
            let end = start + 1 + more.count();
            if strokes[start].bends {
                let piece = &asked.pieces[strokes[start].piece];
                let part = region(&piece.pane, piece.bend, asked.camera, asked.size);
                copy(encoder, asked.output, &behind, &part);
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tickora glass"),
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
            Area::keep_to(asked.area, &mut pass);
            for (stroke, pipelines) in strokes[start..end].iter().zip(&ready[start..end]) {
                let piece = &asked.pieces[stroke.piece];
                let batch = piece.batch;
                let buffer = asked.meshes.buffer(batch.home);
                pass.set_bind_group(1, piece.textures, &[]);
                pass.set_vertex_buffer(1, buffer.slice(batch.parts.shading.clone()));
                pass.set_vertex_buffer(2, asked.places.slice(batch.places.clone()));
                if piece.bumped {
                    pass.set_vertex_buffer(3, buffer.slice(batch.parts.tangents.clone()));
                }
                for pipeline in pipelines {
                    pass.set_pipeline(pipeline);
                    asked.meshes.draw(&mut pass, batch);
                }
            }
            drop(pass);
            start = end;
        }
    }
}

pub(super) fn copy(
    encoder: &mut wgpu::CommandEncoder,
    from: &wgpu::TextureView,
    to: &wgpu::TextureView,
    region: &Region,
) {
    let (width, height) = region.size;
    if width == 0 || height == 0 {
        return;
    }
    let part = |view| wgpu::TexelCopyTextureInfo {
        texture: wgpu::TextureView::texture(view),
        mip_level: 0,
        origin: wgpu::Origin3d {
            x: region.from.0,
            y: region.from.1,
            z: 0,
        },
        aspect: wgpu::TextureAspect::All,
    };
    encoder.copy_texture_to_texture(
        part(from),
        part(to),
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::particles::ParticleLook;
    use crate::{Primitive, Rotator};

    fn sprite(ahead: f64) -> Sprite {
        Sprite {
            at: [ahead, 0.0, 0.0],
            width: 1.0,
            streak: [0.0; 3],
            turned: 0.0,
            color: [1.0; 3],
            opacity: 1.0,
            glow: 0.0,
            hides: 1.0,
            soft: 0.0,
            catches_light: false,
            look: ParticleLook::Speck,
            chance: 0.0,
            away: ahead,
        }
    }

    fn pane(ahead: f64) -> Pane {
        let corner = |y: f32, z: f32| [0.0, y, z];
        let sheet = Primitive {
            material: "pane".to_string(),
            base_color: [1.0; 4],
            positions: vec![
                corner(-10.0, -10.0),
                corner(10.0, -10.0),
                corner(10.0, 10.0),
                corner(-10.0, 10.0),
            ],
            normals: vec![[-1.0, 0.0, 0.0]; 4],
            uvs: vec![[0.0; 2]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            colors: Vec::new(),
            normal_map: None,
        };
        let mesh = Mesh {
            name: "pane".to_string(),
            primitives: vec![sheet],
        };
        let instance = MeshInstance::new(Arc::new(mesh), [ahead, 0.0, 0.0]);
        let shape = Shape::of(&instance.mesh.primitives[0]).unwrap();
        Pane::placed(&shape, &instance.model(), [0.0; 3])
    }

    #[test]
    fn the_light_of_the_shared_shader_is_let_in_from_both_sides() {
        assert_eq!(mesh_shader(false).matches(ONE_SIDED_LIGHT).count(), 2);
        assert!(!shader().contains(ONE_SIDED_LIGHT));
    }

    #[test]
    fn glass_looks_up_its_shadows_quickly() {
        assert_eq!(mesh_shader(false).matches(FINE_SHADOW).count(), 1);
        assert!(!shader().contains(FINE_SHADOW));
    }

    #[test]
    fn particles_are_drawn_between_the_panes_they_float_between() {
        let mut sprites = [500.0, 450.0, 250.0, 150.0, 90.0].map(sprite);
        let steps = steps_between(&mut sprites, &[pane(400.0), pane(200.0), pane(100.0)]);
        let wanted = [
            Step::Sprites(0..2),
            Step::Panes(0..1),
            Step::Sprites(2..3),
            Step::Panes(1..2),
            Step::Sprites(3..4),
            Step::Panes(2..3),
            Step::Sprites(4..5),
        ];
        assert_eq!(steps, wanted);
        assert_eq!(steps_between(&mut sprites, &[]), [Step::Sprites(0..5)]);
        let alone = steps_between(&mut [], &[pane(400.0), pane(200.0)]);
        assert_eq!(alone, [Step::Panes(0..2)]);
        assert!(steps_between(&mut [], &[]).is_empty());
    }

    #[test]
    fn the_far_side_of_a_bottle_is_drawn_before_the_near_one() {
        let sides = |faces, is_mirrored| {
            let strokes = strokes(0, faces, is_mirrored, true);
            let told = strokes.iter().map(|stroke| (stroke.side, stroke.bends));
            told.collect::<Vec<_>>()
        };
        let plain = Faces::Around { outward: true };
        let wanted = [(Side::Counterclockwise, false), (Side::Clockwise, true)];
        assert_eq!(sides(plain, false), wanted);
        assert_eq!(sides(Faces::Around { outward: false }, true), wanted);
        assert_eq!(sides(plain, true)[0].0, Side::Clockwise);
        assert_eq!(sides(Faces::Once, false), [(Side::Both, true)]);
        assert_eq!(sides(Faces::Doubled, false).len(), 1);
    }

    #[test]
    fn only_the_part_of_the_picture_behind_the_glass_is_copied() {
        let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
        let part = region(&pane(100.0), 0.0, &camera, (200, 100));
        let near = |found: u32, wanted: u32| found.abs_diff(wanted) <= 2;
        assert!(near(part.from.0, 88) && near(part.from.1, 38));
        assert!(near(part.size.0, 24) && near(part.size.1, 24));
        let bent = region(&pane(100.0), 0.5, &camera, (200, 100));
        assert!(
            bent.size.0 > part.size.0 && bent.size.0 < 50,
            "{:?}",
            bent.size
        );
        let close = region(&pane(1.0), 0.5, &camera, (200, 100));
        assert_eq!((close.from, close.size), ((0, 0), (200, 100)));
    }
}
