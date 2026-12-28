//! 화면 위에 겹치는 글자와 상자

use bytemuck::{Pod, Zeroable};

use super::{bind, layout, pipeline_layout, shader, uniform_buffer, uniform_entry};
use crate::Gpu;
use crate::resources::Dynamic;

/// 사각형 하나. 좌표는 가상 픽셀, 색은 sRGB와 투명도
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct OverlayQuad {
    pub rect: [f32; 4],
    /// 그림판에서의 자리(픽셀)
    pub source: [f32; 4],
    pub color: [f32; 4],
}

/// 화면 위에 겹칠 것 전체
pub struct Overlay<'a> {
    pub quads: &'a [OverlayQuad],
    /// 가상 픽셀 하나가 실제 몇 픽셀인지
    pub scale: f32,
    /// 출력 화면의 실제 크기
    pub screen: [u32; 2],
    /// 한 변이 `atlas_side`인 밝기 그림. `atlas_version`이 바뀔 때만 다시 올립니다.
    pub atlas: &'a [u8],
    pub atlas_side: u32,
    pub atlas_version: u64,
}

pub struct OverlayPass {
    params: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    quads: Dynamic<OverlayQuad>,
    count: u32,
    atlas: Option<Uploaded>,
    srgb: bool,
}

struct Uploaded {
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
    version: u64,
}

const FIELDS: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];

impl OverlayPass {
    pub fn new(gpu: &Gpu, output: wgpu::TextureFormat) -> Self {
        let layout = layout(
            gpu,
            "overlay",
            &[
                uniform_entry(0, false),
                super::texture_entry(
                    1,
                    wgpu::TextureSampleType::Float { filterable: false },
                    wgpu::TextureViewDimension::D2,
                ),
            ],
        );
        let module = shader(gpu, "overlay", &[include_str!("../shaders/overlay.wgsl")]);
        let pipeline = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overlay"),
            layout: Some(&pipeline_layout(gpu, &[&layout])),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_overlay"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<OverlayQuad>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &FIELDS,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_overlay"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: output,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            params: uniform_buffer(gpu, "overlay", size_of::<[f32; 4]>()),
            layout,
            pipeline,
            quads: Dynamic::new(gpu, "overlay quads"),
            count: 0,
            atlas: None,
            srgb: output.is_srgb(),
        }
    }

    pub fn upload(&mut self, gpu: &Gpu, overlay: &Overlay<'_>) {
        self.count = overlay.quads.len() as u32;
        if self.count == 0 {
            return;
        }
        let [w, h] = overlay.screen.map(|v| 2.0 * overlay.scale / v.max(1) as f32);
        let params = [w, h, overlay.atlas_side as f32, f32::from(u8::from(self.srgb))];
        gpu.queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
        self.quads.write(gpu, overlay.quads);
        if self.atlas.as_ref().is_some_and(|a| a.version == overlay.atlas_version) {
            return;
        }
        let size = crate::targets::extent([overlay.atlas_side; 2]);
        let texture = match self.atlas.take() {
            Some(old) => old.texture,
            None => gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("overlay atlas"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            }),
        };
        gpu.queue.write_texture(
            texture.as_image_copy(),
            overlay.atlas,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(overlay.atlas_side),
                rows_per_image: None,
            },
            size,
        );
        let view = texture.create_view(&Default::default());
        let bind = bind(
            gpu,
            "overlay",
            &self.layout,
            &[self.params.as_entire_binding(), wgpu::BindingResource::TextureView(&view)],
        );
        self.atlas = Some(Uploaded { texture, bind, version: overlay.atlas_version });
    }

    pub fn record(&self, encoder: &mut wgpu::CommandEncoder, output: &wgpu::TextureView) {
        let Some(atlas) = self.atlas.as_ref().filter(|_| self.count > 0) else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("overlay"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &atlas.bind, &[]);
        pass.set_vertex_buffer(0, self.quads.slice());
        pass.draw(0..4, 0..self.count);
    }
}
