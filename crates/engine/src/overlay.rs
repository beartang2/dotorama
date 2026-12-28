//! 게임 상태 → 화면 위에 겹칠 글자와 상자

use dotorama_render::{CameraView, Overlay, OverlayQuad};
use dotorama_ui::{ATLAS_SIDE, Canvas, Speech, dialogue, prompt, stats};
use glam::Vec3;

use crate::stage::Stage;

/// 한 프레임의 겹침 화면을 만드는 도구. 글자 그림판을 들고 있어 [`crate::View`]마다 하나씩 둡니다.
#[derive(Default)]
pub struct OverlayBuilder {
    canvas: Canvas,
    quads: Vec<OverlayQuad>,
}

impl OverlayBuilder {
    pub fn build(
        &mut self,
        stage: &Stage,
        camera: Option<&CameraView>,
        lines: &[String],
        screen: [u32; 2],
    ) -> Overlay<'_> {
        self.canvas.begin(screen);
        if let Some(camera) = camera {
            self.game(stage, camera, screen);
        }
        if !lines.is_empty() {
            stats(&mut self.canvas, lines);
        }
        self.quads.clear();
        self.quads.extend(self.canvas.quads.iter().map(|q| OverlayQuad {
            rect: q.rect,
            source: q.source,
            color: q.color.0,
        }));
        Overlay {
            quads: &self.quads,
            scale: self.canvas.scale() as f32,
            screen,
            atlas: &self.canvas.atlas.pixels,
            atlas_side: ATLAS_SIDE,
            atlas_version: self.canvas.atlas.version,
        }
    }

    fn game(&mut self, stage: &Stage, camera: &CameraView, screen: [u32; 2]) {
        let time = stage.world.time();
        if let Some(open) = stage.world.dialogue() {
            let talk = stage.scene.entities.get(open.speaker).and_then(|e| e.talk.as_ref());
            let speech = Speech {
                name: talk.map_or("", |t| &t.name),
                text: open.text(),
                shown: open.shown(),
                finished: open.finished(),
                time,
            };
            dialogue(&mut self.canvas, &speech);
            return;
        }
        let Some(target) = stage.world.talk_target(&stage.scene) else { return };
        let entity = &stage.scene.entities[target];
        let Some(feet) = stage.world.position(&entity.id) else { return };
        let sprite = entity.sprite.as_ref().and_then(|s| stage.assets.sheet(&s.sheet));
        // 스프라이트는 카메라 각도만큼 늘려 그리므로 머리 위치도 똑같이 늘립니다.
        let tall = sprite.map_or(1.0, |(_, sheet)| sheet.size_units()[1]) / camera.pitch.cos();
        let aspect = screen[0] as f32 / screen[1].max(1) as f32;
        let ndc = camera.view_proj(aspect).project_point3(feet + Vec3::Y * tall);
        let [w, h] = self.canvas.size().map(|v| v as f32);
        let at = [(ndc.x * 0.5 + 0.5) * w, (0.5 - ndc.y * 0.5) * h];
        prompt(&mut self.canvas, at.map(|v| v.round() as i32), time);
    }
}
