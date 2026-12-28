use super::*;
use crate::ambient::Indirect;
use crate::camera::Rotator;
use crate::lamp_box::LampBox;
use crate::light::ShadowQuality;
use crate::scene3::{MAX_LIGHTS, MAX_SPOTS, PointLight, SpotLight};

const PIXELS: u32 = 256;
const CM_A_PIXEL: f64 = 10.0;
const LAMP_HEIGHT_CM: f64 = 100.0;
const REACH_CM: f64 = 180.5;
const COUNT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Uint;

const COUNTED: [(&str, &str); 3] = [
    ("fn distance_falloff(", "falloffs"),
    ("fn lamp_image(", "highlights"),
    ("fn shadow_filter(", "shadow_lookups"),
];

const COUNTING_SHADER: &str = "
var<private> falloffs: u32;
var<private> highlights: u32;
var<private> shadow_lookups: u32;

@vertex
fn vs_count(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32((index & 1u) * 4u) - 1.0, f32((index >> 1u) * 4u) - 1.0, 0.0, 1.0);
}

@fragment
fn fs_count(@builtin(position) position: vec4<f32>) -> @location(0) vec4<u32> {
    let up = vec3<f32>(0.0, 0.0, 1.0);
    let floor = Out(
        position,
        vec3<f32>((position.x - 0.5) * CM_A_PIXEL, 0.0, 0.0),
        up,
        vec2<f32>(0.0),
        vec4<f32>(1.0),
        vec4<f32>(0.0),
        vec4<f32>(0.0, 0.5, 0.04, 0.0),
        vec4<f32>(0.0),
    );
    let skin = Skin(vec3<f32>(0.5), 1.0, vec4<f32>(1.0), vec3<f32>(0.0));
    let colour = lit_skin(floor, skin, up, up, vec3<f32>(0.0), vec3<f32>(0.0));
    return vec4<u32>(falloffs, highlights, shadow_lookups, u32(colour.g >= 0.0));
}
";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Work {
    falloffs: u8,
    highlights: u8,
    shadow_lookups: u8,
}

fn counting_shader(variant: Variant) -> String {
    let source = COUNTED
        .into_iter()
        .fold(mesh_shader(variant), |source, (function, count)| {
            let at = source.find(function).expect("a counted function is gone");
            let body = at + source[at..].find("{\n").unwrap() + 2;
            let (head, rest) = source.split_at(body);
            format!("{head}    {count} = {count} + 1u;\n{rest}")
        });
    let pixel = format!("const CM_A_PIXEL: f32 = {CM_A_PIXEL:?};\n");
    [source, pixel, COUNTING_SHADER.to_string()].concat()
}

fn work_of_each_pixel(scene: &Scene3) -> Vec<Work> {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let device = &renderer.device;
    let variant = Variant {
        occluded: false,
        boxed: scene.has_lamp_boxes(),
    };
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora light work"),
        source: wgpu::ShaderSource::Wgsl(counting_shader(variant).into()),
    });
    let frame_layout = &renderer.mesh.frame_layout;
    let pipeline = fullscreen_pipeline(
        device,
        &module,
        &[Some(frame_layout)],
        ("vs_count", "fs_count"),
        COUNT_FORMAT,
    );
    let mut frame = vec![0; 64];
    frame.extend(
        scene
            .light_bytes(&scene.camera, ShadowQuality::default())
            .unwrap(),
    );
    frame.extend(scene.lamp_box_bytes());
    frame.resize(FRAME_UNIFORM_SIZE as usize, 0);
    let uniform = |contents: &[u8]| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("tickora light work"),
            contents,
            usage: wgpu::BufferUsages::UNIFORM,
        })
    };
    let (frame, indirect) = (uniform(&frame), uniform(&Indirect::default().bytes()));
    let gobos = renderer
        .gobo_view(&mut None, scene, &mut FrameCost::default())
        .unwrap();
    let shadows = scene.shadow_layers().unwrap();
    let maps =
        renderer
            .scratch
            .shadow_maps(device, shadows.side.max(1), shadows.count.max(1) as u32);
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("tickora light work"),
        layout: frame_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&gobos),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&maps.all),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: indirect.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(&renderer.mesh.shadow_sampler),
            },
        ],
    });
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("tickora light work"),
        size: wgpu::Extent3d {
            width: PIXELS,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: COUNT_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    fullscreen_pass(
        &mut encoder,
        "tickora light work",
        &texture.create_view(&Default::default()),
        &pipeline,
        &[&group],
    );
    let bytes = renderer
        .read_bytes(encoder, &texture, (PIXELS, 1), 4)
        .unwrap();
    bytes
        .chunks(4)
        .map(|count| Work {
            falloffs: count[0],
            highlights: count[1],
            shadow_lookups: count[2],
        })
        .collect()
}

fn room() -> Scene3 {
    Scene3::new(PerspectiveCamera::new([0.0, 0.0, 170.0], Rotator::default(), 90.0).unwrap())
}

fn point_light(location: [f64; 3]) -> PointLight {
    PointLight {
        location,
        color: [1.0; 3],
        intensity: 1.0,
        attenuation_radius: REACH_CM,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: false,
        kept_in: None,
    }
}

fn spot_light(location: [f64; 3], pitch: f64) -> SpotLight {
    SpotLight {
        attenuation_radius: REACH_CM,
        fov: 80.0,
        cast_shadows: true,
        ..SpotLight::new(location, Rotator::new(pitch, 0.0, 0.0))
    }
}

fn place(index: usize, of: usize) -> [f64; 3] {
    let length = f64::from(PIXELS) * CM_A_PIXEL;
    let along = (index as f64 + 0.5) * length / of as f64;
    [along, 0.0, LAMP_HEIGHT_CM]
}

fn within(pixel: usize, lamp: [f64; 3], reach: f64) -> bool {
    (pixel as f64 * CM_A_PIXEL - lamp[0]).hypot(lamp[2]) < reach
}

#[test]
fn a_pixel_works_out_only_the_point_lights_that_reach_it() {
    let mut scene = room();
    scene.lights = (0..MAX_LIGHTS)
        .map(|index| point_light(place(index, MAX_LIGHTS)))
        .collect();
    let work = work_of_each_pixel(&scene);
    for (pixel, work) in work.iter().enumerate() {
        let reaching = scene
            .lights
            .iter()
            .filter(|light| within(pixel, light.location, REACH_CM))
            .count() as u8;
        let wanted = Work {
            falloffs: reaching,
            highlights: reaching,
            shadow_lookups: 0,
        };
        assert_eq!(*work, wanted, "pixel {pixel}");
        assert!(reaching <= 2);
    }
    assert!(work.iter().any(|work| work.falloffs > 0));
}

#[test]
fn a_pixel_looks_up_only_the_shadows_of_spots_whose_cone_holds_it() {
    let mut scene = room();
    let lit_to = LAMP_HEIGHT_CM * 40.0_f64.to_radians().tan();
    scene.spots = (0..MAX_SPOTS)
        .map(|index| SpotLight {
            cast_shadows: index < scene3::MAX_SHADOW_SPOTS,
            ..spot_light(place(index, MAX_SPOTS), -90.0)
        })
        .collect();
    let work = work_of_each_pixel(&scene);
    for (pixel, work) in work.iter().enumerate() {
        let holding = |casting: bool| {
            scene
                .spots
                .iter()
                .filter(|spot| spot.cast_shadows || !casting)
                .filter(|spot| (pixel as f64 * CM_A_PIXEL - spot.location[0]).abs() < lit_to)
                .count() as u8
        };
        assert_eq!(work.shadow_lookups, holding(true), "pixel {pixel}");
        assert_eq!(work.highlights, holding(false), "pixel {pixel}");
    }
    assert!(work.iter().any(|work| work.shadow_lookups > 0));
}

#[test]
fn a_surface_turned_away_from_a_lamp_asks_for_no_shadow() {
    let mut scene = room();
    let below = [640.0, 0.0, -LAMP_HEIGHT_CM];
    scene.spots = vec![spot_light(below, 90.0)];
    let work = work_of_each_pixel(&scene);
    assert_eq!(work[64].falloffs, 1);
    assert!(work.iter().all(|work| work.shadow_lookups == 0));
}

#[test]
fn a_lamp_that_is_out_is_worked_out_nowhere() {
    let mut scene = room();
    let above = [640.0, 0.0, LAMP_HEIGHT_CM];
    scene.lights = vec![point_light(above)];
    scene.spots = vec![spot_light(above, -90.0)];
    assert_ne!(work_of_each_pixel(&scene)[64], Work::default());
    scene.lights[0].intensity = 0.0;
    scene.spots[0].intensity = 0.0;
    let work = work_of_each_pixel(&scene);
    assert!(work.iter().all(|work| *work == Work::default()));
}

#[test]
fn a_boxed_lamp_is_worked_out_only_where_both_its_box_and_its_reach_hold_the_pixel() {
    let above = [640.0, 0.0, LAMP_HEIGHT_CM];
    let side = 675.0;
    let kept_in = Some(LampBox {
        fade: 0.0,
        ..LampBox::between([-1_000.0, -300.0, -300.0], [side, 300.0, 300.0])
    });
    let mut scene = room();
    scene.lights = vec![PointLight {
        kept_in,
        ..point_light(above)
    }];
    scene.spots = vec![SpotLight {
        kept_in,
        ..spot_light(above, -90.0)
    }];
    let work = work_of_each_pixel(&scene);
    let cone = LAMP_HEIGHT_CM * 40.0_f64.to_radians().tan();
    for (pixel, work) in work.iter().enumerate() {
        let along = pixel as f64 * CM_A_PIXEL;
        let boxed = along < side;
        let reached = u8::from(boxed && within(pixel, above, REACH_CM));
        let in_cone = u8::from(boxed && (along - above[0]).abs() < cone);
        let wanted = Work {
            falloffs: 2 * reached,
            highlights: reached + in_cone,
            shadow_lookups: in_cone,
        };
        assert_eq!(*work, wanted, "pixel {pixel}");
    }
    assert!(within(68, above, REACH_CM) && work[68] == Work::default());
}
