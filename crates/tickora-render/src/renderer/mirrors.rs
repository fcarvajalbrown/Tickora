use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Instant;

use super::cost::{self, FrameCost};
use super::scratch::{Scratch, Slot};
use super::sight::{Screen, Sight, Solid, is_a_box, near_corner};
use super::{
    DEPTH_FORMAT, Draw, Frame3, LIGHT_FORMAT, MeshBuffers, MeshPipelines, Renderer, TextureOf, air,
    device, glass, mesh_buffers, mesh_shader, uniform_entry,
};
use crate::camera::{NEAR_PLANE, PerspectiveCamera};
use crate::math::{Mat4, Vec3};
use crate::mesh::Mesh;
use crate::mirror::{self, FLAT_CM, Face, Part, Seen};
use crate::scene::ViewMode;
use crate::scene3::{MeshInstance, Scene3};
use crate::surface::Drawn;
use crate::water::Water;

const SMALLER: u32 = 2;
const SPARE_PIXELS: f64 = 2.0;
const NUMBERS: usize = 8;
const BYTES: u64 = NUMBERS as u64 * 4;
const PICTURE: u32 = 3;
const AIR: u32 = 5;
const SAMPLER: u32 = 7;
const PLACE: u32 = 8;

pub(super) const BEFORE_ITS_OWN_FOG: &str = "
fn before_its_own_fog(seen: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    if air.fog_colour_density.w <= 0.0 {
        return seen;
    }
    let from_eye = world - air.eye_near.xyz;
    let distance = max(length(from_eye), 0.0001);
    let veil = fog_amount(from_eye / distance, distance);
    let left = max(seen - air.fog_colour_density.rgb * veil, vec3<f32>(0.0));
    return left / max(1.0 - veil, LEAST_LEFT);
}
";

const MIRROR_SHADER: &str = "
const LEAST_LEFT: f32 = 0.001;
const CLEAR_UP_TO_ROUGH: f32 = 0.1;
const DULL_FROM_ROUGH: f32 = 0.8;
const ROUGH_WHEN_IT_SHOWS_NOTHING: f32 = 0.6;
const TARNISHED: f32 = 0.06;

struct Mirrored {
    plane: vec4<f32>,
    part: vec4<f32>,
}

@group(2) @binding(8) var<uniform> mirrored: Mirrored;

fn is_on_the_mirror(input: Glass, look: Look) -> bool {
    let before = dot(mirrored.plane, vec4<f32>(input.world, 1.0));
    return abs(before) < FLAT_CM && dot(look.geometric, mirrored.plane.xyz) > 0.5;
}

fn place_in_the_picture(input: Glass, look: Look) -> vec2<f32> {
    let share = input.position.xy / air.fog_base_steps_width_height.zw;
    let bent = look.normal - look.geometric;
    let aside = vec2<f32>(
        dot(bent, normalize(air.right_area_count.xyz)) / length(air.right_area_count.xyz),
        dot(bent, normalize(air.up.xyz)) / length(air.up.xyz),
    );
    let place = vec2<f32>(1.0 - share.x, share.y) - 0.5 * aside;
    return clamp(place, mirrored.part.xy, mirrored.part.zw);
}

@fragment
fn fs_mirror(input: Glass) -> @location(0) vec4<f32> {
    let look = looked_at(input);
    let is_shown = is_on_the_mirror(input, look);
    let glowing = textureSample(glow_map, albedo_sampler, input.uv).rgb;
    let dirt = input.color.rgb * look.base * look.hidden;
    let brushed = max(input.surface.y, ROUGH_WHEN_IT_SHOWS_NOTHING);
    let dull_metal = vec4<f32>(1.0 - look.hidden, brushed, input.surface.zw);
    let plain = Out(
        input.position,
        input.world,
        look.normal,
        input.uv,
        vec4<f32>(1.0),
        vec4<f32>(0.0),
        select(dull_metal, vec4<f32>(0.0), is_shown),
        vec4<f32>(input.glow.rgb, 0.0),
    );
    let base = select(look.passes * TARNISHED + dirt, dirt, is_shown);
    let skin = Skin(base, 1.0, vec4<f32>(look.data.rg, 1.0, 1.0), glowing);
    let start = starting_light(input.world, look.normal);
    let own = lit_skin(plain, skin, look.normal, look.geometric, start, mirrored_start(plain, look.normal)).rgb;
    let picture = textureSampleLevel(lit_buffer, behind_sampler, place_in_the_picture(input, look), 0.0).rgb;
    let to_camera = normalize(air.eye_near.xyz - input.world);
    let rough = saturate(input.surface.y * look.data.g);
    let soft = starting_light(input.world, mirrored_direction(look.normal, to_camera, rough));
    let dull = smoothstep(CLEAR_UP_TO_ROUGH, DULL_FROM_ROUGH, rough);
    let seen = mix(before_its_own_fog(picture, input.world), soft, dull) * look.passes;
    let colour = own + select(vec3<f32>(0.0), seen, is_shown);
    return vec4<f32>(min(colour, vec3<f32>(MOST_LIGHT)), 1.0);
}
";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Area {
    from: (u32, u32),
    size: (u32, u32),
}

impl Area {
    pub(super) fn of(part: &Part, (width, height): (u32, u32)) -> Area {
        let ends = |axis: usize, side: u32| {
            let long = f64::from(side);
            let least = (part.least[axis] * long - SPARE_PIXELS).floor();
            let most = (part.most[axis] * long + SPARE_PIXELS).ceil();
            let from = least.clamp(0.0, long - 1.0) as u32;
            (from, (most.clamp(0.0, long) as u32).max(from + 1) - from)
        };
        let ((left, wide), (top, high)) = (ends(0, width), ends(1, height));
        Area {
            from: (left, top),
            size: (wide, high),
        }
    }

    pub(super) fn halved(&self, (width, height): (u32, u32)) -> Area {
        let half = |from: u32, size: u32, side: u32| {
            let start = from / 2;
            (start, ((from + size) / 2 + 2).min(side) - start)
        };
        let (left, wide) = half(self.from.0, self.size.0, width);
        let (top, high) = half(self.from.1, self.size.1, height);
        Area {
            from: (left, top),
            size: (wide, high),
        }
    }

    pub(super) fn keep_to(area: Option<Area>, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(Area { from, size }) = area {
            pass.set_scissor_rect(from.0, from.1, size.0, size.1);
        }
    }
}

struct Built {
    group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    plain: wgpu::RenderPipeline,
    bumped: wgpu::RenderPipeline,
}

type OfMeshes<T> = Mutex<HashMap<(usize, usize), (Weak<Mesh>, T)>>;

#[derive(Default)]
pub(super) struct Mirrors {
    built: OnceLock<Built>,
    faces: OfMeshes<Arc<[Face]>>,
    boxes: OfMeshes<Option<[Vec3; 2]>>,
    pub scratch: Scratch,
}

fn of_mesh<T: Clone>(
    kept: &OfMeshes<T>,
    mesh: &Arc<Mesh>,
    primitive: usize,
    made: impl FnOnce(&Mesh) -> T,
) -> T {
    let mut kept = kept.lock().unwrap_or_else(|e| e.into_inner());
    let key = (Arc::as_ptr(mesh) as usize, primitive);
    let (_, known) = kept
        .entry(key)
        .or_insert_with(|| (Arc::downgrade(mesh), made(mesh)));
    known.clone()
}

fn forget<T>(kept: &OfMeshes<T>) {
    let mut kept = kept.lock().unwrap_or_else(|e| e.into_inner());
    kept.retain(|_, (mesh, _)| mesh.strong_count() > 0);
}

fn is_mirror(scene: &Scene3, material: &str) -> bool {
    scene.material(material).drawn == Drawn::Mirror
}

fn is_solid(scene: &Scene3, instance: &MeshInstance) -> bool {
    let mut parts = instance.mesh.primitives.iter();
    parts.all(|part| {
        let drawn = scene.material(&part.material).drawn;
        matches!(drawn, Drawn::Solid | Drawn::Layers)
    })
}

impl Mirrors {
    fn walls(&self, scene: &Scene3, eye: Vec3, clear: f64) -> Vec<Screen> {
        let solid = scene.instances.iter().filter(|it| is_solid(scene, it));
        let boxes = solid.filter_map(|instance| {
            let sides = of_mesh(&self.boxes, &instance.mesh, 0, is_a_box)?;
            let wall = MeshInstance {
                hides: Some(sides),
                ..instance.clone()
            };
            Screen::of(&wall, eye, clear)
        });
        boxes.collect()
    }

    fn largest(
        &self,
        scene: &Scene3,
        camera: &PerspectiveCamera,
        size: (u32, u32),
    ) -> Option<Seen> {
        let mut materials = scene.materials.values();
        let has_mirrors = materials.any(|material| material.drawn == Drawn::Mirror);
        let reflects = |water: &&Water| water.reflects;
        if !has_mirrors && !scene.waters.iter().any(|water| reflects(&water)) {
            return None;
        }
        forget(&self.faces);
        forget(&self.boxes);
        let projection = camera.view_projection(size.0, size.1);
        let mut found: Vec<Seen> = Vec::new();
        for instance in &scene.instances {
            let parts = instance.mesh.primitives.iter().enumerate();
            for (at, _) in parts.filter(|(_, part)| is_mirror(scene, &part.material)) {
                let faces = of_mesh(&self.faces, &instance.mesh, at, |mesh| {
                    mirror::faces(&mesh.primitives[at]).into()
                });
                let model = instance.model();
                let seen = faces.iter().map(|it| it.seen(&model, camera, &projection));
                found.extend(seen.flatten());
            }
        }
        let waters = scene.waters.iter().filter(reflects);
        found.extend(waters.filter_map(|water| water.seen(camera, &projection)));
        if found.is_empty() {
            return None;
        }
        let sight = Sight::of(scene, camera, size, ViewMode::Lit);
        let walls = self.walls(scene, camera.location, near_corner(&projection, NEAR_PLANE));
        let is_in_sight = |seen: &Seen| {
            Solid::around(seen.corners)
                .map(|solid| solid.placed(&Mat4::IDENTITY))
                .is_some_and(|solid| {
                    sight.reaches(&solid) && !walls.iter().any(|wall| wall.hides(&solid))
                })
        };
        let mut planes: Vec<Seen> = Vec::new();
        for seen in found.into_iter().filter(is_in_sight) {
            match planes.iter_mut().find(|it| it.plane.is_same(&seen.plane)) {
                Some(known) => known.part = known.part.with(&seen.part),
                None => planes.push(seen),
            }
        }
        planes
            .into_iter()
            .max_by(|one, other| one.part.area().total_cmp(&other.part.area()))
    }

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

    pub(super) fn group(
        &self,
        device: &wgpu::Device,
        picture: Option<wgpu::TextureView>,
        air: &wgpu::Buffer,
        place: &wgpu::Buffer,
    ) -> Option<wgpu::BindGroup> {
        let built = self.built.get()?;
        let picture = picture.unwrap_or_else(|| self.scratch.view(device, Slot::Nothing, (1, 1)));
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tickora mirror"),
            layout: &built.group_layout,
            entries: &[
                entry(PICTURE, wgpu::BindingResource::TextureView(&picture)),
                entry(AIR, air.as_entire_binding()),
                entry(SAMPLER, wgpu::BindingResource::Sampler(&built.sampler)),
                entry(PLACE, place.as_entire_binding()),
            ],
        }))
    }

    pub(super) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        group: &wgpu::BindGroup,
        draws: &[Draw],
        meshes: &MeshBuffers<'_>,
        places: &wgpu::Buffer,
    ) {
        let Some(built) = self.built.get() else {
            return;
        };
        for draw in draws.iter().filter(|draw| draw.mirror) {
            pass.set_pipeline(if draw.bumped {
                &built.bumped
            } else {
                &built.plain
            });
            pass.set_bind_group(1, &draw.textures, &[]);
            pass.set_bind_group(2, group, &[]);
            for batch in &draw.batches {
                let buffer = meshes.buffer(batch.home);
                pass.set_vertex_buffer(1, buffer.slice(batch.parts.shading.clone()));
                pass.set_vertex_buffer(2, places.slice(batch.places.clone()));
                if draw.bumped {
                    pass.set_vertex_buffer(3, buffer.slice(batch.parts.tangents.clone()));
                }
                meshes.draw(pass, batch);
            }
        }
    }
}

pub(super) fn place_bytes(seen: Option<&Seen>) -> Vec<u8> {
    let numbers: [f64; NUMBERS] = seen.map_or([0.0; NUMBERS], |seen| {
        let [x, y, z, w] = seen.plane.row();
        let Part { least, most } = seen.part.mirrored();
        [x, y, z, w, least[0], least[1], most[0], most[1]]
    });
    numbers
        .into_iter()
        .flat_map(|number| (number as f32).to_le_bytes())
        .collect()
}

fn shader() -> String {
    let flat = format!("\nconst FLAT_CM: f32 = {FLAT_CM:?};\n");
    [
        glass::shader_over(mesh_shader(false)).as_str(),
        flat.as_str(),
        BEFORE_ITS_OWN_FOG,
        MIRROR_SHADER,
    ]
    .concat()
}

fn build(device: &wgpu::Device, mesh: &MeshPipelines) -> Built {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora mirror"),
        source: wgpu::ShaderSource::Wgsl(shader().into()),
    });
    let group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora mirror"),
        entries: &[
            glass::sampled(PICTURE, wgpu::TextureSampleType::Float { filterable: true }),
            uniform_entry(AIR, air::UNIFORM_SIZE),
            wgpu::BindGroupLayoutEntry {
                binding: SAMPLER,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            uniform_entry(PLACE, BYTES),
        ],
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("tickora mirror"),
        bind_group_layouts: &[
            Some(&mesh.frame_layout),
            Some(&mesh.bumped_texture_layout),
            Some(&group_layout),
        ],
        ..Default::default()
    });
    let buffers = mesh_buffers();
    let pipeline = |vertex: &str, used: usize| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("tickora mirror"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(vertex),
                compilation_options: Default::default(),
                buffers: &buffers[..used],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_mirror"),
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
    };
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("tickora mirror"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    Built {
        plain: pipeline("vs_glass", 3),
        bumped: pipeline("vs_glass_bumped", 4),
        group_layout,
        sampler,
    }
}

pub(super) struct Reflection {
    pub seen: Seen,
    picture: Option<wgpu::TextureView>,
    cost: FrameCost,
    milliseconds: f64,
}

impl Reflection {
    pub(super) fn picture(&self) -> Option<wgpu::TextureView> {
        self.picture.clone()
    }

    pub(super) fn add_to(&self, whole: &mut FrameCost) {
        let own = &self.cost;
        whole.mirrors += 1;
        whole.mirror_ms += self.milliseconds;
        whole.mirror_triangles += own.triangles;
        whole.pipelines_created += own.pipelines_created;
        whole.allocations += own.allocations;
        whole.uploaded_kb += own.uploaded_kb;
        whole.chunks_baked += own.chunks_baked;
        whole.shadow_triangles += own.shadow_triangles;
        let shadows = own.shadow_triangles_of.iter();
        for (whole, own) in whole.shadow_triangles_of.iter_mut().zip(shadows) {
            *whole += own;
        }
    }
}

impl Renderer {
    pub(super) fn reflection(
        &self,
        frame: &Frame3<'_>,
        texture_of: &mut TextureOf<'_>,
    ) -> Result<Option<Reflection>, String> {
        let is_wanted = frame.display.mirrors && frame.view_mode == ViewMode::Lit;
        if frame.mirrored.is_some() || !is_wanted {
            return Ok(None);
        }
        let start = Instant::now();
        let size = (frame.width, frame.height);
        let Some(seen) = self.mirrors.largest(frame.scene, frame.camera, size) else {
            return Ok(None);
        };
        let camera = seen.plane.camera(frame.camera);
        let (width, height) = small(size);
        let mut cost = FrameCost::default();
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("tickora mirror"),
            });
        self.record3(
            &mut encoder,
            Frame3 {
                scene: frame.scene,
                camera: &camera,
                view_mode: frame.view_mode,
                display: frame.display,
                width,
                height,
                output: frame.output,
                tone: frame.tone,
                ground: None,
                timer: frame.timer,
                cost: &mut cost,
                mirrored: Some(&seen),
            },
            texture_of,
        )?;
        self.queue.submit([encoder.finish()]);
        let slot = if air::needed(frame.scene) {
            Slot::Aired
        } else {
            Slot::Light
        };
        Ok(Some(Reflection {
            seen,
            picture: self.mirrors.scratch.made(slot, (width, height)),
            cost,
            milliseconds: cost::milliseconds(start),
        }))
    }
}

fn small((width, height): (u32, u32)) -> (u32, u32) {
    ((width / SMALLER).max(1), (height / SMALLER).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PART: Part = Part {
        least: [0.25, 0.0],
        most: [0.5, 1.0],
    };

    #[test]
    fn only_the_part_the_mirror_fills_is_drawn() {
        let area = Area::of(&PART, (400, 100));
        assert_eq!((area.from, area.size), ((98, 0), (104, 100)));
        let half = area.halved((200, 50));
        assert_eq!((half.from, half.size), ((49, 0), (54, 50)));
        let nothing = Part {
            least: [1.0; 2],
            most: [1.0; 2],
        };
        let edge = Area::of(&nothing, (16, 16));
        assert_eq!((edge.from, edge.size), ((14, 14), (2, 2)));
        assert_eq!(small((1, 720)), (1, 360));
    }

    #[test]
    fn a_picture_without_a_mirror_has_no_plane() {
        assert_eq!(place_bytes(None), vec![0; BYTES as usize]);
    }

    #[test]
    fn a_mirror_takes_light_from_its_front_only() {
        assert!(!shader().contains("reaching(dot"));
        assert!(shader().contains("fn looked_at"));
    }
}
