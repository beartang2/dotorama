//! 본 렌더링: 지형 → 스프라이트 → 그늘과 입자

use super::shadow::ShadowPass;
use super::{
    bind, layout, pipeline_layout, sampler_entry, shader, texture_entry, uniform_buffer,
    uniform_entry, vertex,
};
use crate::frame::{MAX_LIGHTS, ParticleRaw, Prepared, SpriteRaw};
use crate::resources::{Dynamic, SheetGpu, WorldGpu};
use crate::targets::Targets;
use crate::uniforms::{Globals, LightRaw};
use crate::{DEPTH, Gpu, HDR, SAMPLES};

pub struct ScenePass {
    globals: wgpu::Buffer,
    lights: wgpu::Buffer,
    shadow_sampler: wgpu::Sampler,
    texel_sampler: wgpu::Sampler,
    frame_layout: wgpu::BindGroupLayout,
    tiles_layout: wgpu::BindGroupLayout,
    sheet_layout: wgpu::BindGroupLayout,
    frame_bind: wgpu::BindGroup,
    map_size: [f32; 2],
    world: wgpu::RenderPipeline,
    sprite: wgpu::RenderPipeline,
    blend: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
}

impl ScenePass {
    pub fn new(gpu: &Gpu, shadow: &ShadowPass) -> Self {
        use wgpu::TextureViewDimension::{D2, D2Array};
        let filterable = wgpu::TextureSampleType::Float { filterable: true };
        let frame_layout = layout(
            gpu,
            "frame",
            &[
                uniform_entry(0, false),
                uniform_entry(1, false),
                texture_entry(2, wgpu::TextureSampleType::Float { filterable: false }, D2),
                texture_entry(3, wgpu::TextureSampleType::Depth, D2),
                texture_entry(4, wgpu::TextureSampleType::Depth, D2Array),
                sampler_entry(5, wgpu::SamplerBindingType::Comparison),
                sampler_entry(6, wgpu::SamplerBindingType::Filtering),
            ],
        );
        let tiles_layout = layout(gpu, "tiles", &[texture_entry(0, filterable, D2Array)]);
        let sheet_layout = layout(
            gpu,
            "sheet",
            &[texture_entry(0, filterable, D2), texture_entry(1, filterable, D2)],
        );
        let sampler = |label, compare| {
            gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(label),
                // 타일 무늬가 칸을 넘어 이어지도록 반복합니다. 그림자 맵은 범위 밖을 셰이더가 거릅니다.
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                compare,
                ..Default::default()
            })
        };
        let globals = uniform_buffer(gpu, "globals", size_of::<Globals>());
        let lights = uniform_buffer(gpu, "lights", size_of::<LightRaw>() * MAX_LIGHTS);
        let shadow_sampler = sampler("shadow", Some(wgpu::CompareFunction::LessEqual));
        let texel_sampler = sampler("texel", None);
        let no_heights = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("no heights"),
            size: crate::targets::extent([1, 1]),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let module = shader(
            gpu,
            "scene",
            &[
                include_str!("../shaders/common.wgsl"),
                include_str!("../shaders/texel.wgsl"),
                include_str!("../shaders/indirect.wgsl"),
                include_str!("../shaders/lighting.wgsl"),
                include_str!("../shaders/world.wgsl"),
            ],
        );
        let sprite_module = shader(
            gpu,
            "sprite",
            &[
                include_str!("../shaders/common.wgsl"),
                include_str!("../shaders/texel.wgsl"),
                include_str!("../shaders/indirect.wgsl"),
                include_str!("../shaders/lighting.wgsl"),
                include_str!("../shaders/sprite.wgsl"),
            ],
        );
        let particle_module = shader(
            gpu,
            "particle",
            &[include_str!("../shaders/common.wgsl"), include_str!("../shaders/particle.wgsl")],
        );

        let build = |spec: Spec<'_>| {
            gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(spec.label),
                layout: Some(&pipeline_layout(gpu, spec.groups)),
                vertex: wgpu::VertexState {
                    module: spec.module,
                    entry_point: Some(spec.vertex),
                    compilation_options: Default::default(),
                    buffers: &[Some(spec.buffer)],
                },
                primitive: wgpu::PrimitiveState { topology: spec.topology, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(spec.blend.is_none()),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: SAMPLES,
                    mask: !0,
                    alpha_to_coverage_enabled: spec.cutout,
                },
                fragment: Some(wgpu::FragmentState {
                    module: spec.module,
                    entry_point: Some(spec.fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: HDR,
                        blend: spec.blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let strip = wgpu::PrimitiveTopology::TriangleStrip;
        let particle = |label, blend| {
            build(Spec {
                label,
                module: &particle_module,
                groups: &[&frame_layout],
                vertex: "vs_particle",
                fragment: "fs_particle",
                buffer: vertex::PARTICLE,
                topology: strip,
                blend: Some(blend),
                cutout: false,
            })
        };
        let additive = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let world = build(Spec {
            label: "world",
            module: &module,
            groups: &[&frame_layout, &tiles_layout],
            vertex: "vs_world",
            fragment: "fs_world",
            buffer: vertex::WORLD,
            topology: wgpu::PrimitiveTopology::TriangleList,
            blend: None,
            cutout: false,
        });
        let sprite = build(Spec {
            label: "sprite",
            module: &sprite_module,
            groups: &[&frame_layout, &sheet_layout],
            vertex: "vs_sprite",
            fragment: "fs_sprite",
            buffer: vertex::SPRITE,
            topology: strip,
            blend: None,
            cutout: true,
        });
        let blend = particle("blend", wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let glow = particle("glow", wgpu::BlendState { color: additive, alpha: additive });
        let frame_bind = bind_frame(
            gpu,
            &frame_layout,
            &globals,
            &lights,
            &no_heights.create_view(&Default::default()),
            shadow,
            [&shadow_sampler, &texel_sampler],
        );
        Self {
            globals,
            lights,
            shadow_sampler,
            texel_sampler,
            frame_layout,
            tiles_layout,
            sheet_layout,
            frame_bind,
            map_size: [0.0, 0.0],
            world,
            sprite,
            blend,
            glow,
        }
    }

    pub fn bind_world(&mut self, gpu: &Gpu, shadow: &ShadowPass, world: &WorldGpu) {
        self.map_size = world.map_size.map(|v| v as f32);
        self.frame_bind = bind_frame(
            gpu,
            &self.frame_layout,
            &self.globals,
            &self.lights,
            &world.heights,
            shadow,
            [&self.shadow_sampler, &self.texel_sampler],
        );
    }

    pub fn bind_tiles(&self, gpu: &Gpu, tiles: &wgpu::TextureView) -> wgpu::BindGroup {
        bind(gpu, "tiles", &self.tiles_layout, &[wgpu::BindingResource::TextureView(tiles)])
    }

    pub fn bind_sheet(
        &self,
        gpu: &Gpu,
        color: &wgpu::TextureView,
        normal: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let views = [color, normal].map(wgpu::BindingResource::TextureView);
        bind(gpu, "sheet", &self.sheet_layout, &views)
    }

    pub fn upload(&self, gpu: &Gpu, prepared: &Prepared) {
        let mut globals = prepared.globals;
        [globals.fog_range.y, globals.fog_range.z] = self.map_size;
        gpu.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        if !prepared.lights.is_empty() {
            gpu.queue.write_buffer(&self.lights, 0, bytemuck::cast_slice(&prepared.lights));
        }
    }

    pub fn record(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        targets: &Targets,
        prepared: &Prepared,
        world: Option<&WorldGpu>,
        sheets: &[SheetGpu],
        sprites: &Dynamic<SpriteRaw>,
        particles: &Dynamic<ParticleRaw>,
    ) {
        let clear = prepared.clear.as_dvec3();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.color_ms,
                depth_slice: None,
                resolve_target: Some(&targets.color),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: clear.x,
                        g: clear.y,
                        b: clear.z,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth_ms,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    // 피사계 심도가 깊이를 읽습니다.
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.frame_bind, &[]);
        if let Some(world) = world {
            pass.set_pipeline(&self.world);
            pass.set_bind_group(1, &world.tiles, &[]);
            pass.set_vertex_buffer(0, world.vertices.slice(..));
            pass.set_index_buffer(world.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..world.count, 0, 0..1);
        }
        pass.set_pipeline(&self.sprite);
        pass.set_vertex_buffer(0, sprites.slice());
        for (sheet, range) in &prepared.batches {
            pass.set_bind_group(1, &sheets[*sheet].main, &[]);
            pass.draw(0..4, range.clone());
        }
        let [_, smoke, glow] = prepared.particle_ends;
        pass.set_vertex_buffer(0, particles.slice());
        pass.set_pipeline(&self.blend);
        pass.draw(0..4, 0..smoke);
        pass.set_pipeline(&self.glow);
        pass.draw(0..4, smoke..glow);
    }
}

struct Spec<'a> {
    label: &'a str,
    module: &'a wgpu::ShaderModule,
    groups: &'a [&'a wgpu::BindGroupLayout],
    vertex: &'a str,
    fragment: &'a str,
    buffer: wgpu::VertexBufferLayout<'a>,
    topology: wgpu::PrimitiveTopology,
    /// 있으면 깊이를 기록하지 않습니다.
    blend: Option<wgpu::BlendState>,
    /// 투명도를 MSAA 표본 수로 바꿔 도트 가장자리를 매끈하게 합니다.
    cutout: bool,
}

fn bind_frame(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    globals: &wgpu::Buffer,
    lights: &wgpu::Buffer,
    heights: &wgpu::TextureView,
    shadow: &ShadowPass,
    [shadow_sampler, texel_sampler]: [&wgpu::Sampler; 2],
) -> wgpu::BindGroup {
    use wgpu::BindingResource::{Sampler, TextureView};
    bind(
        gpu,
        "frame",
        layout,
        &[
            globals.as_entire_binding(),
            lights.as_entire_binding(),
            TextureView(heights),
            TextureView(&shadow.sun_map),
            TextureView(&shadow.lamp_maps),
            Sampler(shadow_sampler),
            Sampler(texel_sampler),
        ],
    )
}
