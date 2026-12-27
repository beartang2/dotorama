//! 화면 효과: 피사계 심도 → 블룸 → 톤 매핑

use glam::Vec4;

use super::{
    bind, layout, pipeline_layout, sampler_entry, shader, texture_entry, uniform_buffer,
    uniform_entry,
};
use crate::frame::FrameInput;
use crate::targets::Targets;
use crate::uniforms::PostParams;
use crate::{Gpu, HDR};

/// shaders/post.wgsl의 BLOOM_LEVELS와 같아야 합니다.
pub const BLOOM_LEVELS: usize = 5;

pub struct PostPass {
    params: wgpu::Buffer,
    params_bind: wgpu::BindGroup,
    source_layout: wgpu::BindGroupLayout,
    depth_layout: wgpu::BindGroupLayout,
    result_layout: wgpu::BindGroupLayout,
    prefilter: wgpu::RenderPipeline,
    gather: wgpu::RenderPipeline,
    bloom_down: wgpu::RenderPipeline,
    bloom_up: wgpu::RenderPipeline,
    last: wgpu::RenderPipeline,
}

impl PostPass {
    pub fn new(gpu: &Gpu, output: wgpu::TextureFormat) -> Self {
        let filterable = wgpu::TextureSampleType::Float { filterable: true };
        let flat = wgpu::TextureViewDimension::D2;
        let params_layout = layout(
            gpu,
            "post params",
            &[uniform_entry(0, false), sampler_entry(1, wgpu::SamplerBindingType::Filtering)],
        );
        let source_layout = layout(gpu, "post source", &[texture_entry(0, filterable, flat)]);
        let depth_layout = layout(
            gpu,
            "post depth",
            &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: flat,
                    multisampled: true,
                },
                count: None,
            }],
        );
        let result_layout = layout(
            gpu,
            "post result",
            &[texture_entry(0, filterable, flat), texture_entry(1, filterable, flat)],
        );

        let params = uniform_buffer(gpu, "post params", size_of::<PostParams>());
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let params_bind = bind(
            gpu,
            "post params",
            &params_layout,
            &[params.as_entire_binding(), wgpu::BindingResource::Sampler(&sampler)],
        );

        let module = shader(gpu, "post", &[include_str!("../shaders/post.wgsl")]);
        let build = |entry: &str, groups: &[&wgpu::BindGroupLayout], format, blend| {
            gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout(gpu, groups)),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_screen"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let simple = [&params_layout, &source_layout];
        let with_depth = [&params_layout, &source_layout, &depth_layout];
        let all = [&params_layout, &source_layout, &depth_layout, &result_layout];
        Self {
            prefilter: build("fs_prefilter", &with_depth, HDR, None),
            gather: build("fs_gather", &simple, HDR, None),
            bloom_down: build("fs_bloom_down", &simple, HDR, None),
            bloom_up: build(
                "fs_bloom_up",
                &simple,
                HDR,
                Some(wgpu::BlendState { color: add, alpha: add }),
            ),
            last: build("fs_final", &all, output, None),
            params,
            params_bind,
            source_layout,
            depth_layout,
            result_layout,
        }
    }

    pub fn bind_source(&self, gpu: &Gpu, view: &wgpu::TextureView) -> wgpu::BindGroup {
        bind(gpu, "source", &self.source_layout, &[wgpu::BindingResource::TextureView(view)])
    }

    pub fn bind_depth(&self, gpu: &Gpu, view: &wgpu::TextureView) -> wgpu::BindGroup {
        bind(gpu, "depth", &self.depth_layout, &[wgpu::BindingResource::TextureView(view)])
    }

    pub fn bind_result(
        &self,
        gpu: &Gpu,
        blurred: &wgpu::TextureView,
        bloom: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let views = [blurred, bloom].map(wgpu::BindingResource::TextureView);
        bind(gpu, "result", &self.result_layout, &views)
    }

    pub fn upload(
        &self,
        gpu: &Gpu,
        frame: &FrameInput,
        size: [u32; 2],
        output: wgpu::TextureFormat,
    ) {
        let (near, far) = frame.camera.planes();
        let post = &frame.post;
        let params = PostParams {
            lens: Vec4::new(near, far, frame.camera.distance, post.focus_range),
            amount: Vec4::new(
                // 화면 높이에 비례해야 해상도가 달라도 같은 정도로 흐려집니다.
                size[1] as f32 * 0.5 * 0.018 * post.blur,
                frame.camera.distance * 0.7,
                post.bloom.clamp(0.0, 1.0),
                post.exposure,
            ),
            grade: Vec4::new(
                post.saturation,
                post.vignette,
                f32::from(u8::from(!output.is_srgb())),
                frame.time,
            ),
        };
        gpu.queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
    }

    pub fn record(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        targets: &Targets,
        output: &wgpu::TextureView,
    ) {
        let binds = &targets.binds;
        let mut draw = |pipeline, target, groups: &[&wgpu::BindGroup], keep: bool| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("post"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if keep {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.params_bind, &[]);
            for (i, group) in groups.iter().enumerate() {
                pass.set_bind_group(i as u32 + 1, *group, &[]);
            }
            pass.draw(0..3, 0..1);
        };
        draw(&self.prefilter, &targets.half[0], &[&binds.color, &binds.depth], false);
        draw(&self.gather, &targets.half[1], &[&binds.half[0]], false);
        for i in 0..BLOOM_LEVELS {
            let source = if i == 0 { &binds.half[1] } else { &binds.bloom[i - 1] };
            draw(&self.bloom_down, &targets.bloom[i], &[source], false);
        }
        for i in (1..BLOOM_LEVELS).rev() {
            draw(&self.bloom_up, &targets.bloom[i - 1], &[&binds.bloom[i]], true);
        }
        draw(&self.last, output, &[&binds.color, &binds.depth, &binds.result], false);
    }
}
