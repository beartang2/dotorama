use crate::Gpu;
use crate::gpu::GpuError;

/// 창에 그리는 화면. 크기 변경과 화면 유실을 처리합니다.
pub struct Screen {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

/// 이번에 채울 화면 한 장
pub struct ScreenFrame {
    texture: wgpu::SurfaceTexture,
    pub view: wgpu::TextureView,
}

impl Screen {
    /// 창과 그래픽 장치를 함께 엽니다. `srgb`가 false면 egui처럼 직접 감마를 다루는 쪽에 맞춥니다.
    pub async fn open(
        window: impl Into<wgpu::SurfaceTarget<'static>>,
        size: [u32; 2],
        srgb: bool,
    ) -> Result<(Gpu, Self), GpuError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let surface = instance.create_surface(window).map_err(|e| GpuError::new(e.to_string()))?;
        let gpu = Gpu::open(&instance, Some(&surface)).await?;
        let formats = surface.get_capabilities(&gpu.adapter).formats;
        let mut config = surface
            .get_default_config(&gpu.adapter, size[0].max(1), size[1].max(1))
            .ok_or_else(|| GpuError::new("이 창에는 그릴 수 없습니다".into()))?;
        let eight_bit = [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm];
        let wanted = eight_bit.map(|f| if srgb { f.add_srgb_suffix() } else { f });
        if let Some(format) = wanted.into_iter().find(|f| formats.contains(f)) {
            config.format = format;
        }
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&gpu.device, &config);
        Ok((gpu, Self { surface, config }))
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    pub fn size(&self) -> [u32; 2] {
        [self.config.width, self.config.height]
    }

    pub fn resize(&mut self, gpu: &Gpu, size: [u32; 2]) {
        // 최소화하면 0이 들어옵니다.
        if size[0] > 0 && size[1] > 0 && size != self.size() {
            [self.config.width, self.config.height] = size;
            self.surface.configure(&gpu.device, &self.config);
        }
    }

    /// 다음 화면. 창이 가려졌거나 바뀌는 중이면 `None`이고, 이번 프레임은 건너뛰면 됩니다.
    pub fn next(&mut self, gpu: &Gpu) -> Option<ScreenFrame> {
        use wgpu::CurrentSurfaceTexture::{Lost, Outdated, Suboptimal, Success};
        let texture = match self.surface.get_current_texture() {
            Success(texture) | Suboptimal(texture) => texture,
            Outdated | Lost => {
                self.surface.configure(&gpu.device, &self.config);
                return None;
            }
            _ => return None,
        };
        let view = texture.texture.create_view(&Default::default());
        Some(ScreenFrame { texture, view })
    }
}

impl ScreenFrame {
    pub fn present(self, gpu: &Gpu) {
        gpu.queue.present(self.texture);
    }
}
