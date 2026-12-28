use dotorama_engine::render::{Gpu, wgpu};
use dotorama_engine::{Hud, Shot, Stage, Target, View};

/// 앱 화면 가운데의 씬 그림. 텍스처에 그린 뒤 egui 이미지로 보여 줍니다.
#[derive(Default)]
pub struct Viewport {
    open: Option<Open>,
}

struct Open {
    view: View,
    target: wgpu::TextureView,
    size: [u32; 2],
    id: egui::TextureId,
}

impl Viewport {
    pub fn texture(&self) -> Option<egui::TextureId> {
        self.open.as_ref().map(|o| o.id)
    }

    /// 다른 프로젝트나 씬을 열었을 때
    pub fn forget(&mut self) {
        if let Some(open) = &mut self.open {
            open.view.forget();
        }
    }

    pub fn draw(
        &mut self,
        gpu: &Gpu,
        painter: &mut egui_wgpu::Renderer,
        stage: &Stage,
        alpha: f32,
        shot: &Shot,
        size: [u32; 2],
    ) {
        const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
        let size = size.map(|v| v.clamp(16, gpu.device.limits().max_texture_dimension_2d));
        let make_target = || {
            gpu.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("viewport"),
                    size: wgpu::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let filter = wgpu::FilterMode::Linear;
        let open = self.open.get_or_insert_with(|| {
            let target = make_target();
            let id = painter.register_native_texture(&gpu.device, &target, filter);
            Open { view: View::new(gpu, FORMAT), target, size, id }
        });
        if open.size != size {
            open.target = make_target();
            open.size = size;
            painter.update_egui_texture_from_wgpu_texture(
                &gpu.device,
                &open.target,
                filter,
                open.id,
            );
        }
        let target = Target { view: &open.target, screen: size, internal: size };
        open.view.render(stage, alpha, shot, &Hud::default(), &target);
    }
}
