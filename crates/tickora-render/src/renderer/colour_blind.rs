use super::post::Recording;
use super::uniforms::Uniform;
use super::{fullscreen_pass, fullscreen_pipeline, uniform_entry};
use crate::colours::ColourBlind;

const ROWS_SIZE: u64 = 48;

const SHADER: &str = "
const SCREEN_GAMMA: f32 = 2.2;

struct Rows {
    red: vec4<f32>,
    green: vec4<f32>,
    blue: vec4<f32>,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var<uniform> rows: Rows;

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index & 1u) * 4u) - 1.0;
    let y = f32((index >> 1u) * 4u) - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let shown = textureLoad(picture, vec2<i32>(position.xy), 0);
    let light = pow(shown.rgb, vec3<f32>(SCREEN_GAMMA));
    let helped = vec3<f32>(
        dot(rows.red.rgb, light),
        dot(rows.green.rgb, light),
        dot(rows.blue.rgb, light),
    );
    return vec4<f32>(pow(saturate(helped), vec3<f32>(1.0 / SCREEN_GAMMA)), shown.a);
}
";

pub(super) struct ColourBlindPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

pub(super) fn pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> ColourBlindPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tickora colour blind"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tickora colour blind"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            uniform_entry(1, ROWS_SIZE),
        ],
    });
    ColourBlindPipeline {
        pipeline: fullscreen_pipeline(device, &module, &[Some(&layout)], ("vs", "fs"), format),
        layout,
    }
}

impl ColourBlindPipeline {
    pub(super) fn record(
        &self,
        recording: &mut Recording<'_>,
        encoder: &mut wgpu::CommandEncoder,
        kind: ColourBlind,
        (source, output): (&wgpu::TextureView, &wgpu::TextureView),
    ) {
        let rows = kind.rows().into_iter();
        let rows: Vec<f32> = rows
            .flat_map(|[red, green, blue]| [red as f32, green as f32, blue as f32, 0.0])
            .collect();
        let rows = recording.uniform(Uniform::ColourBlind, &rows);
        let group = recording
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tickora colour blind"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(source),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: rows.as_entire_binding(),
                    },
                ],
            });
        fullscreen_pass(
            encoder,
            "tickora colour blind",
            output,
            &self.pipeline,
            &[&group],
        );
    }
}
