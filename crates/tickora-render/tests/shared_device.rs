use std::collections::BTreeMap;
use std::sync::{Arc, mpsc};
use std::thread;

use tickora_render::{
    AdapterChoice, Bloom, Display, Fog, GraphicsDevice, Image, Mesh, MeshInstance,
    OffscreenSurface, PerspectiveCamera, Primitive, Renderer, Rotator, Scene3, SpotLight, ViewMode,
};

const SIZES: [(u32, u32); 2] = [(64, 64), (120, 72)];
const FRAMES: u32 = 12;

const COPY_SHADER: &str = "
@group(0) @binding(0) var picture: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index & 1u) * 4u) - 1.0;
    let y = f32((index >> 1u) * 4u) - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(picture, vec2<i32>(position.xy), 0);
}
";

fn wall() -> Arc<Mesh> {
    Arc::new(Mesh {
        name: "wall".to_string(),
        primitives: vec![Primitive {
            material: "wall".to_string(),
            base_color: [1.0; 4],
            positions: vec![
                [200.0, -60.0, -60.0],
                [200.0, 60.0, -60.0],
                [200.0, 60.0, 60.0],
                [200.0, -60.0, 60.0],
            ],
            normals: vec![[-1.0, 0.0, 0.0]; 4],
            uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            indices: vec![0, 1, 2, 0, 2, 3],
            colors: Vec::new(),
            normal_map: None,
        }],
    })
}

fn scene(which: usize, frame: u32) -> Scene3 {
    let sideways = f64::from(frame) * 6.0;
    let mut spot = SpotLight::new([0.0, 20.0, 0.0], Rotator::default());
    spot.cast_shadows = true;
    let color = [[200, 120, 40, 255], [40, 90, 220, 255]][which];
    let mut near = MeshInstance::new(wall(), [100.0, sideways, 0.0]);
    near.scale = 0.2;
    let mut scene = Scene3 {
        ssao: Default::default(),
        background: [0, 0, 0, 255],
        ambient: [0.2; 3],
        exposure: 1.0,
        white_point: 11.2,
        instances: vec![MeshInstance::new(wall(), [0.0; 3]), near],
        lights: Vec::new(),
        spots: vec![spot],
        textures: BTreeMap::from([(
            "wall".to_string(),
            Arc::new(Image::new(2, 2, color.repeat(4)).unwrap()),
        )]),
        gobos: BTreeMap::new(),
        materials: BTreeMap::new(),
        sampling: Default::default(),
        fog: Fog::default(),
        fog_areas: Vec::new(),
        indirect: Default::default(),
        post: Default::default(),
        effects: Default::default(),
        tick: u64::from(frame),
        camera: PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap(),
        lamp_boxes_ahead: false,
        levels_ahead: Vec::new(),
    };
    if which == 1 {
        scene.post.bloom = Bloom {
            strength: 0.5,
            ..Default::default()
        };
    }
    scene
}

fn device() -> GraphicsDevice {
    GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap()
}

fn draw(renderer: &Renderer, target: &mut OffscreenSurface, scene: &Scene3) {
    renderer
        .draw3(
            target,
            scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            &[],
        )
        .unwrap();
}

fn submit(renderer: &Renderer, target: &mut OffscreenSurface, scene: &Scene3) {
    renderer
        .submit3(
            target,
            scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            None,
        )
        .unwrap();
}

fn target(renderer: &Renderer, which: usize) -> OffscreenSurface {
    let (width, height) = SIZES[which];
    renderer.offscreen(width, height).unwrap()
}

fn drawn_alone(which: usize) -> Vec<Image> {
    let renderer = Renderer::on_device(&device());
    let mut target = target(&renderer, which);
    (0..FRAMES)
        .map(|frame| {
            draw(&renderer, &mut target, &scene(which, frame));
            renderer.read_offscreen(&target).unwrap()
        })
        .collect()
}

fn read_by_another_shader(graphics: &GraphicsDevice, picture: &OffscreenSurface) -> Image {
    let device = graphics.device();
    let (width, height) = picture.size();
    let pipeline = graphics.build(|device| {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("copy"),
            source: wgpu::ShaderSource::Wgsl(COPY_SHADER.into()),
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("copy"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
            }),
            multiview_mask: None,
            cache: None,
        })
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("copy"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(picture.view()),
        }],
    });
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let copy = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("copy"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let bytes = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("copy"),
        size: u64::from(row * height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let view = copy.create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("copy"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
    encoder.copy_texture_to_buffer(
        copy.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &bytes,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(height),
            },
        },
        size,
    );
    graphics.queue().submit([encoder.finish()]);
    let (sender, receiver) = mpsc::channel();
    bytes.map_async(wgpu::MapMode::Read, .., move |result| {
        sender.send(result).unwrap();
    });
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    receiver.recv().unwrap().unwrap();
    let mapped = bytes.get_mapped_range(..).unwrap();
    let pixels = mapped
        .chunks(row as usize)
        .flat_map(|line| line[..width as usize * 4].iter().copied())
        .collect();
    Image::new(width, height, pixels).unwrap()
}

#[test]
fn two_renderers_taking_turns_on_one_device_draw_what_each_draws_alone() {
    let alone = [drawn_alone(0), drawn_alone(1)];
    for pictures in &alone {
        assert!(pictures.windows(2).all(|pair| pair[0] != pair[1]));
    }
    let graphics = device();
    let renderers = [0, 1].map(|_| Renderer::on_device(&graphics));
    let mut targets = [0, 1].map(|which| target(&renderers[which], which));
    for frame in 0..FRAMES {
        for which in 0..2 {
            submit(&renderers[which], &mut targets[which], &scene(which, frame));
        }
        for which in 0..2 {
            let picture = renderers[which].read_offscreen(&targets[which]).unwrap();
            assert!(
                picture == alone[which][frame as usize],
                "renderer {which}, frame {frame}"
            );
        }
    }
}

#[test]
fn two_renderers_on_two_threads_of_one_device_draw_what_each_draws_alone() {
    let alone = [drawn_alone(0), drawn_alone(1)];
    let graphics = device();
    thread::scope(|threads| {
        for (which, alone) in alone.iter().enumerate() {
            let graphics = &graphics;
            threads.spawn(move || {
                let renderer = Renderer::on_device(graphics);
                let mut target = target(&renderer, which);
                for (frame, expected) in (0..).zip(alone) {
                    submit(&renderer, &mut target, &scene(which, frame));
                    let picture = renderer.read_offscreen(&target).unwrap();
                    assert!(picture == *expected, "renderer {which}, frame {frame}");
                }
            });
        }
    });
}

#[test]
fn another_shader_reads_the_bytes_of_a_submitted_frame() {
    let graphics = device();
    let renderer = Renderer::on_device(&graphics);
    for which in 0..2 {
        let mut target = target(&renderer, which);
        for frame in 0..3 {
            let scene = scene(which, frame);
            submit(&renderer, &mut target, &scene);
            let seen = read_by_another_shader(&graphics, &target);
            let waited = target.cost().gpu_wait_ms > 0.0;
            assert_eq!(waited, graphics.info().device_type == "cpu");
            assert!(seen == renderer.read_offscreen(&target).unwrap());
            draw(&renderer, &mut target, &scene);
            assert!(seen == renderer.read_offscreen(&target).unwrap());
        }
    }
}

#[test]
fn a_dropped_renderer_leaves_the_device_to_the_others() {
    let graphics = device();
    let staying = Renderer::on_device(&graphics);
    let mut target = target(&staying, 0);
    let scene = scene(0, 0);
    draw(&staying, &mut target, &scene);
    let before = staying.read_offscreen(&target).unwrap();
    let leaving = Renderer::on_device(&graphics);
    let mut other = leaving.offscreen(64, 64).unwrap();
    submit(&leaving, &mut other, &scene);
    drop(other);
    drop(leaving);
    draw(&staying, &mut target, &scene);
    assert!(staying.read_offscreen(&target).unwrap() == before);
}

#[test]
fn the_device_allows_textures_as_large_as_the_card_does() {
    let graphics = device();
    let side = graphics.device().limits().max_texture_dimension_2d;
    assert_eq!(side, graphics.adapter().limits().max_texture_dimension_2d);
    assert!(side >= 3840, "{side}");
    let errors = graphics
        .device()
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let wide = graphics.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("wide"),
        size: wgpu::Extent3d {
            width: 3840,
            height: 16,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    assert!(pollster::block_on(errors.pop()).is_none());
    assert_eq!(wide.width(), 3840);
}
