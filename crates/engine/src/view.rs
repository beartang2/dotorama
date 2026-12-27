use dotorama_assets::Image;
use dotorama_render::{Gpu, Renderer, SheetUpload, WorldUpload, wgpu};

use crate::extract::Shot;
use crate::stage::Stage;
use crate::terrain_mesh;

/// 렌더러에 씬을 올리고 그리는 창구
pub struct View {
    renderer: Renderer,
    uploaded: Option<u64>,
}

impl View {
    pub fn new(gpu: &Gpu, output: wgpu::TextureFormat) -> Self {
        Self { renderer: Renderer::new(gpu, output), uploaded: None }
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

    pub fn render(
        &mut self,
        stage: &Stage,
        alpha: f32,
        shot: &Shot,
        output: &wgpu::TextureView,
        size: [u32; 2],
    ) {
        self.sync(stage);
        let aspect = size[0] as f32 / size[1].max(1) as f32;
        self.renderer.render(&stage.frame(alpha, aspect, shot), output, size);
    }

    /// 창 없이 한 장 찍습니다.
    pub fn capture(&mut self, stage: &Stage, shot: &Shot, size: [u32; 2]) -> Image {
        self.sync(stage);
        let aspect = size[0] as f32 / size[1].max(1) as f32;
        let pixels = self.renderer.capture(&stage.frame(1.0, aspect, shot), size);
        Image { width: size[0], height: size[1], pixels }
    }
}
