use crate::passes::post::{BLOOM_LEVELS, PostPass};
use crate::{DEPTH, Gpu, HDR, SAMPLES};

pub fn extent([width, height]: [u32; 2]) -> wgpu::Extent3d {
    wgpu::Extent3d { width, height, depth_or_array_layers: 1 }
}

/// 화면 크기에 딸린 중간 텍스처들. 창 크기가 바뀌면 통째로 다시 만듭니다.
pub struct Targets {
    pub size: [u32; 2],
    pub color_ms: wgpu::TextureView,
    pub depth_ms: wgpu::TextureView,
    pub color: wgpu::TextureView,
    /// 절반 해상도: [0] 축소 + 흐림 정도, [1] 흐린 결과
    pub half: [wgpu::TextureView; 2],
    pub bloom: [wgpu::TextureView; BLOOM_LEVELS],
    pub binds: TargetBinds,
}

pub struct TargetBinds {
    pub color: wgpu::BindGroup,
    pub depth: wgpu::BindGroup,
    pub half: [wgpu::BindGroup; 2],
    pub bloom: [wgpu::BindGroup; BLOOM_LEVELS],
    pub result: wgpu::BindGroup,
}

impl Targets {
    pub fn new(gpu: &Gpu, post: &PostPass, size: [u32; 2]) -> Self {
        let make = |label, size: [u32; 2], format, samples| {
            gpu.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: extent(size),
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let shrink = |by: u32| size.map(|v| (v >> by).max(1));
        let color = make("scene", size, HDR, 1);
        let depth_ms = make("scene depth", size, DEPTH, SAMPLES);
        let half = [make("half", shrink(1), HDR, 1), make("half blurred", shrink(1), HDR, 1)];
        let bloom = std::array::from_fn(|i| make("bloom", shrink(i as u32 + 2), HDR, 1));
        let binds = TargetBinds {
            color: post.bind_source(gpu, &color),
            depth: post.bind_depth(gpu, &depth_ms),
            half: [post.bind_source(gpu, &half[0]), post.bind_source(gpu, &half[1])],
            bloom: std::array::from_fn(|i| post.bind_source(gpu, &bloom[i])),
            result: post.bind_result(gpu, &half[1], &bloom[0]),
        };
        Self {
            size,
            color_ms: make("scene msaa", size, HDR, SAMPLES),
            depth_ms,
            color,
            half,
            bloom,
            binds,
        }
    }
}
