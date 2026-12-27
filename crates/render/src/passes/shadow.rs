//! 해 그림자 맵(지형 + 스프라이트)과 등불 그림자 맵(스프라이트만)

use super::{bind, layout, pipeline_layout, shader, texture_entry, uniform_entry, vertex};
use crate::frame::{LAMP_SHADOWS, Prepared, SpriteRaw};
use crate::resources::{Dynamic, SheetGpu, WorldGpu};
use crate::uniforms::ShadowView;
use crate::{DEPTH, Gpu};

const LAMP_SIZE: u32 = 1024;
const VIEWS: u64 = 1 + LAMP_SHADOWS as u64;

pub struct ShadowPass {
    sun_size: u32,
    pub sun_map: wgpu::TextureView,
    pub lamp_maps: wgpu::TextureView,
    lamp_layers: Vec<wgpu::TextureView>,
    views: wgpu::Buffer,
    stride: u64,
    view_bind: wgpu::BindGroup,
    sheet_layout: wgpu::BindGroupLayout,
    world: wgpu::RenderPipeline,
    sprite: wgpu::RenderPipeline,
}

impl ShadowPass {
    pub fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        let sun_size = 2048.min(device.limits().max_texture_dimension_2d);
        let depth_texture = |label, size: u32, layers| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layers },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let lamps = depth_texture("lamp shadows", LAMP_SIZE, LAMP_SHADOWS as u32);
        let lamp_layers = (0..LAMP_SHADOWS as u32)
            .map(|layer| {
                lamps.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();

        let view_layout = layout(gpu, "shadow view", &[uniform_entry(0, true)]);
        let sheet_layout = layout(
            gpu,
            "shadow sheet",
            &[texture_entry(
                0,
                wgpu::TextureSampleType::Float { filterable: true },
                wgpu::TextureViewDimension::D2,
            )],
        );
        // 그림자 시점들을 버퍼 하나에 나란히 두고 위치만 바꿔 가며 씁니다.
        let align = u64::from(device.limits().min_uniform_buffer_offset_alignment);
        let stride = (size_of::<ShadowView>() as u64).next_multiple_of(align);
        let views = super::uniform_buffer(gpu, "shadow views", (stride * VIEWS) as usize);
        let view_bind = bind(
            gpu,
            "shadow view",
            &view_layout,
            &[wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &views,
                offset: 0,
                size: wgpu::BufferSize::new(size_of::<ShadowView>() as u64),
            })],
        );

        let module = shader(gpu, "shadow", &[include_str!("../shaders/shadow.wgsl")]);
        let pipeline = |label, groups: &[&wgpu::BindGroupLayout], vs, fs: Option<&str>, buffer| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout(gpu, groups)),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &[Some(buffer)],
                },
                primitive: wgpu::PrimitiveState {
                    topology: if fs.is_some() {
                        wgpu::PrimitiveTopology::TriangleStrip
                    } else {
                        wgpu::PrimitiveTopology::TriangleList
                    },
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState { constant: 2, slope_scale: 1.5, clamp: 0.0 },
                }),
                multisample: Default::default(),
                fragment: fs.map(|entry| wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            sun_size,
            sun_map: depth_texture("sun shadow", sun_size, 1).create_view(&Default::default()),
            lamp_maps: lamps.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            }),
            lamp_layers,
            view_bind,
            views,
            stride,
            world: pipeline(
                "world shadow",
                &[&view_layout],
                "vs_world_shadow",
                None,
                vertex::WORLD_POSITION,
            ),
            sprite: pipeline(
                "sprite shadow",
                &[&view_layout, &sheet_layout],
                "vs_sprite_shadow",
                Some("fs_sprite_shadow"),
                vertex::SPRITE,
            ),
            sheet_layout,
        }
    }

    pub fn sun_size(&self) -> u32 {
        self.sun_size
    }

    pub fn bind_sheet(&self, gpu: &Gpu, color: &wgpu::TextureView) -> wgpu::BindGroup {
        bind(gpu, "shadow sheet", &self.sheet_layout, &[wgpu::BindingResource::TextureView(color)])
    }

    pub fn upload(&self, gpu: &Gpu, prepared: &Prepared) {
        for (i, view) in prepared.shadow_views.iter().enumerate() {
            gpu.queue.write_buffer(&self.views, i as u64 * self.stride, bytemuck::bytes_of(view));
        }
    }

    pub fn record(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        prepared: &Prepared,
        world: Option<&WorldGpu>,
        sheets: &[SheetGpu],
        sprites: &Dynamic<SpriteRaw>,
    ) {
        for (i, _) in prepared.shadow_views.iter().enumerate() {
            let target = if i == 0 { &self.sun_map } else { &self.lamp_layers[i - 1] };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: target,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.view_bind, &[(i as u64 * self.stride) as u32]);
            // 등불에 대한 지형 그림자는 셰이더가 격자를 따라가며 직접 구합니다.
            if let (0, Some(world)) = (i, world) {
                pass.set_pipeline(&self.world);
                pass.set_vertex_buffer(0, world.vertices.slice(..));
                pass.set_index_buffer(world.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..world.count, 0, 0..1);
            }
            pass.set_pipeline(&self.sprite);
            pass.set_vertex_buffer(0, sprites.slice());
            for (sheet, range) in &prepared.batches {
                pass.set_bind_group(1, &sheets[*sheet].shadow, &[]);
                pass.draw(0..4, range.clone());
            }
        }
    }
}
