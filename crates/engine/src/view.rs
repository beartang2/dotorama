use dotorama_assets::Image;
use dotorama_render::{Gpu, Renderer, SheetUpload, WorldUpload, wgpu};

use crate::extract::Shot;
use crate::overlay::{Hud, OverlayBuilder, Spot};
use crate::stage::Stage;
use crate::terrain_mesh;

/// 렌더러에 씬을 올리고 그리는 창구
pub struct View {
    renderer: Renderer,
    overlay: OverlayBuilder,
    uploaded: Option<u64>,
}

/// 어디에 어떤 크기로 그릴지
pub struct Target<'a> {
    pub view: &'a wgpu::TextureView,
    /// 화면의 실제 크기. 글자는 이 크기에 맞춰 선명하게 그립니다.
    pub screen: [u32; 2],
    /// 게임 화면을 그릴 내부 해상도. 느린 기기에서는 `screen`보다 작습니다.
    pub internal: [u32; 2],
}

impl View {
    pub fn new(gpu: &Gpu, output: wgpu::TextureFormat) -> Self {
        Self {
            renderer: Renderer::new(gpu, output),
            overlay: OverlayBuilder::default(),
            uploaded: None,
        }
    }

    /// 다른 [`Stage`]로 바꿀 때 부릅니다. 같은 씬이 바뀐 것은 알아서 알아챕니다.
    pub fn forget(&mut self) {
        self.uploaded = None;
    }

    fn sync(&mut self, stage: &Stage) {
        if self.uploaded == Some(stage.revision) {
            return;
        }
        self.uploaded = Some(stage.revision);
        let mesh = terrain_mesh::build(&stage.scene, &stage.assets.tiles.def);
        let terrain = &stage.scene.terrain;
        self.renderer.set_world(&WorldUpload {
            vertices: &mesh.vertices,
            indices: &mesh.indices,
            tile_size: stage.assets.tiles.def.tile_size,
            tiles: stage.assets.tiles.layers.iter().map(|t| t.pixels.as_slice()).collect(),
            map_size: [terrain.width() as u32, terrain.depth() as u32],
            heights: &mesh.heights,
        });
        let sheets: Vec<_> = stage
            .assets
            .sheets
            .iter()
            .map(|sheet| SheetUpload {
                size: [sheet.color.width, sheet.color.height],
                color: &sheet.color.pixels,
                normal_glow: &sheet.normal_glow.pixels,
            })
            .collect();
        self.renderer.set_sheets(&sheets);
    }

    /// 마지막으로 그린 화면에서, 실제 픽셀 위치 `at`에 있는 누를 수 있는 것
    pub fn spot(&self, at: [f32; 2]) -> Option<Spot> {
        self.overlay.spot(at)
    }

    pub fn render(
        &mut self,
        stage: &Stage,
        alpha: f32,
        shot: &Shot,
        hud: &Hud<'_>,
        target: &Target<'_>,
    ) {
        self.sync(stage);
        let [w, h] = target.screen;
        let frame = stage.frame(alpha, w as f32 / h.max(1) as f32, shot);
        let camera = (!shot.no_ui).then_some(&frame.camera);
        let overlay = self.overlay.build(stage, camera, hud, target.screen);
        self.renderer.render(&frame, &overlay, target.view, target.internal);
    }

    /// 창 없이 한 장 찍습니다.
    pub fn capture(&mut self, stage: &Stage, shot: &Shot, size: [u32; 2]) -> Image {
        self.sync(stage);
        let frame = stage.frame(1.0, size[0] as f32 / size[1].max(1) as f32, shot);
        let camera = (!shot.no_ui).then_some(&frame.camera);
        let overlay = self.overlay.build(stage, camera, &Hud::default(), size);
        let pixels = self.renderer.capture(&frame, &overlay, size);
        Image { width: size[0], height: size[1], pixels }
    }
}
