use egui::{Context, Pos2, RawInput, Rect, Vec2};
use egui_wgpu::{Renderer, RendererOptions, ScreenDescriptor, wgpu};
use tickora_render::{GraphicsDevice, Image};

use crate::app::EditorApp;
use crate::layout::LayoutFile;

const FRAMES: u32 = 8;
const FRAME_SECONDS: f64 = 0.1;
const BYTES_A_PIXEL: u32 = 4;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub fn picture(
    graphics: &GraphicsDevice,
    layout: LayoutFile,
    width: u32,
    height: u32,
) -> Result<Image, String> {
    let device = graphics.device();
    let queue = graphics.queue();
    let largest = device.limits().max_texture_dimension_2d;
    if width == 0 || height == 0 || width.max(height) > largest {
        return Err(format!(
            "a picture of {width}x{height} is not possible; each side can be 1 to {largest}"
        ));
    }
    let context = Context::default();
    let mut app = EditorApp::new(&context, layout);
    let mut renderer = Renderer::new(device, FORMAT, RendererOptions::PREDICTABLE);
    let mut shapes = Vec::new();
    for frame in 0..FRAMES {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(width as f32, height as f32),
            )),
            max_texture_side: Some(largest as usize),
            time: Some(f64::from(frame) * FRAME_SECONDS),
            ..RawInput::default()
        };
        let mut output = context.run_ui(input, |ui| app.show(ui));
        for (id, changes) in output.textures_delta.set.drain() {
            for change in changes {
                renderer.update_texture(device, queue, id, &change);
            }
        }
        for id in output.textures_delta.free.drain() {
            renderer.free_texture(&id);
        }
        shapes = output.shapes;
    }

    let triangles = context.tessellate(shapes, context.pixels_per_point());
    let screen = ScreenDescriptor {
        size_in_pixels: [width, height],
        pixels_per_point: context.pixels_per_point(),
    };
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("editor picture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let mut commands = renderer.update_buffers(device, queue, &mut encoder, &triangles, &screen);
    {
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("editor picture"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..wgpu::RenderPassDescriptor::default()
            })
            .forget_lifetime();
        renderer.render(&mut pass, &triangles, &screen);
    }
    commands.push(encoder.finish());
    queue.submit(commands);
    read_back(graphics, &target)
}

fn read_back(graphics: &GraphicsDevice, texture: &wgpu::Texture) -> Result<Image, String> {
    let device = graphics.device();
    let size = texture.size();
    let row = size.width * BYTES_A_PIXEL;
    let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("editor picture"),
        size: u64::from(padded) * u64::from(size.height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: None,
            },
        },
        size,
    );
    graphics.queue().submit([encoder.finish()]);
    let (tell, told) = std::sync::mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, .., move |result| {
        let _ = tell.send(result);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("the picture was not finished: {error}"))?;
    told.recv()
        .map_err(|error| error.to_string())?
        .map_err(|error| format!("the picture cannot be read: {error}"))?;
    let bytes = buffer
        .get_mapped_range(..)
        .map_err(|error| format!("the picture cannot be read: {error}"))?;
    let pixels = bytes
        .chunks(padded as usize)
        .flat_map(|line| &line[..row as usize])
        .copied()
        .collect();
    Image::new(size.width, size.height, pixels)
}
