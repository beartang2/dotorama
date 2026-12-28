//! Dotorama 렌더러.
//!
//! 입력은 두 가지뿐입니다. 씬이 바뀔 때 올리는 [`WorldUpload`]와 [`SheetUpload`],
//! 그리고 프레임마다 넘기는 [`FrameInput`]. 씬 형식이나 게임 규칙은 모릅니다.

mod frame;
mod gpu;
mod passes;
mod resources;
mod screen;
mod targets;
mod uniforms;

pub use frame::{
    CameraView, FrameInput, MAX_LIGHTS, Particle, ParticleKind, PointLight, PostSettings,
    SpriteInstance,
};
pub use gpu::{Gpu, GpuError};
pub use resources::{SheetUpload, TileLayer, WorldUpload, WorldVertex};
pub use screen::{Screen, ScreenFrame};

pub use wgpu;

pub use passes::overlay::{Overlay, OverlayQuad};
use passes::{overlay::OverlayPass, post::PostPass, scene::ScenePass, shadow::ShadowPass};
use resources::{Dynamic, SheetGpu, WorldGpu};
use targets::Targets;

/// 본 렌더링 색 형식. 1보다 밝은 값을 담습니다.
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;

pub struct Renderer {
    gpu: Gpu,
    shadow: ShadowPass,
    scene: ScenePass,
    post: PostPass,
    overlay: OverlayPass,
    world: Option<WorldGpu>,
    sheets: Vec<SheetGpu>,
    targets: Option<Targets>,
    sprites: Dynamic<frame::SpriteRaw>,
    particles: Dynamic<frame::ParticleRaw>,
    output: wgpu::TextureFormat,
}

impl Renderer {
    /// `output`은 마지막에 그릴 화면이나 텍스처의 형식입니다.
    pub fn new(gpu: &Gpu, output: wgpu::TextureFormat) -> Self {
        let shadow = ShadowPass::new(gpu);
        let scene = ScenePass::new(gpu, &shadow);
        Self {
            post: PostPass::new(gpu, output),
            overlay: OverlayPass::new(gpu, output),
            shadow,
            scene,
            world: None,
            sheets: Vec::new(),
            targets: None,
            sprites: Dynamic::new(gpu, "sprites"),
            particles: Dynamic::new(gpu, "particles"),
            output,
            gpu: gpu.clone(),
        }
    }

    /// 지형이 바뀌었을 때 부릅니다.
    pub fn set_world(&mut self, world: &WorldUpload<'_>) {
        let gpu = WorldGpu::new(&self.gpu, &self.scene, world);
        self.scene.bind_world(&self.gpu, &self.shadow, &gpu);
        self.world = Some(gpu);
    }

    /// 스프라이트 시트 전체를 바꿉니다. [`SpriteInstance::sheet`]는 이 목록의 순서입니다.
    pub fn set_sheets(&mut self, sheets: &[SheetUpload<'_>]) {
        self.sheets = sheets
            .iter()
            .map(|sheet| SheetGpu::new(&self.gpu, &self.scene, &self.shadow, sheet))
            .collect();
    }

    /// 한 프레임을 `output`에 그립니다. `size`는 내부 해상도이고 `output`과 달라도 됩니다.
    pub fn render(
        &mut self,
        frame: &FrameInput,
        overlay: &Overlay<'_>,
        output: &wgpu::TextureView,
        size: [u32; 2],
    ) {
        let size = size.map(|v| v.max(1));
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            self.targets = Some(Targets::new(&self.gpu, &self.post, size));
        }
        let targets = self.targets.as_ref().expect("바로 위에서 만들었습니다");

        let prepared = frame.prepare(size, self.sheets.len(), &self.shadow);
        self.scene.upload(&self.gpu, &prepared);
        self.shadow.upload(&self.gpu, &prepared);
        self.post.upload(&self.gpu, frame, size, self.output);
        self.overlay.upload(&self.gpu, overlay);
        self.sprites.write(&self.gpu, &prepared.sprites);
        self.particles.write(&self.gpu, &prepared.particles);

        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        let world = self.world.as_ref();
        self.shadow.record(&mut encoder, &prepared, world, &self.sheets, &self.sprites);
        self.scene.record(
            &mut encoder,
            targets,
            &prepared,
            world,
            &self.sheets,
            &self.sprites,
            &self.particles,
        );
        self.post.record(&mut encoder, targets, output);
        self.overlay.record(&mut encoder, output);
        self.gpu.queue.submit([encoder.finish()]);
    }

    /// 창 없이 그려서 RGBA 픽셀로 돌려줍니다. 스크린샷과 자동 검사에 씁니다.
    pub fn capture(
        &mut self,
        frame: &FrameInput,
        overlay: &Overlay<'_>,
        size: [u32; 2],
    ) -> Vec<u8> {
        let size = size.map(|v| v.max(1));
        let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capture"),
            size: targets::extent(size),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.output,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        self.render(frame, overlay, &texture.create_view(&Default::default()), size);
        self.gpu.read_rgba(&texture)
    }
}
