//! 게임 상태 → 화면 위에 겹칠 글자와 상자

use dotorama_render::{CameraView, Overlay, OverlayQuad};
use dotorama_ui::{
    ATLAS_SIDE, Answers, Canvas, Menu, Speech, curtain, dialogue, menu, menu_button, prompt, stats,
};
use glam::Vec3;

use crate::stage::Stage;

/// 게임 화면 말고 실행기가 띄우는 것
#[derive(Default)]
pub struct Hud<'a> {
    /// 왼쪽 위 성능 표시
    pub stats: &'a [String],
    pub menu: Option<Menu<'a>>,
    /// 터치하는 기기에서 메뉴 단추를 보일지
    pub button: bool,
}

/// 손가락이나 마우스로 누를 수 있는 것
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    MenuButton,
    MenuItem(usize),
    Answer(usize),
}

/// 한 프레임의 겹침 화면을 만드는 도구. 글자 그림판을 들고 있어 [`crate::View`]마다 하나씩 둡니다.
#[derive(Default)]
pub struct OverlayBuilder {
    canvas: Canvas,
    quads: Vec<OverlayQuad>,
    /// 마지막 프레임에서 누를 수 있던 자리 (가상 픽셀)
    spots: Vec<([i32; 4], Spot)>,
}

impl OverlayBuilder {
    pub fn build(
        &mut self,
        stage: &Stage,
        camera: Option<&CameraView>,
        hud: &Hud<'_>,
        screen: [u32; 2],
    ) -> Overlay<'_> {
        self.canvas.begin(screen);
        self.spots.clear();
        if let Some(camera) = camera {
            self.game(stage, camera, screen);
        }
        // 문을 지나는 동안의 어둠은 대화창까지 덮고, 메뉴와 성능 표시는 그 위에 보입니다.
        if stage.fade() > 0.0 {
            curtain(&mut self.canvas, stage.fade());
        }
        if hud.button {
            let area = menu_button(&mut self.canvas);
            self.spots.push((area, Spot::MenuButton));
        }
        if let Some(open) = &hud.menu {
            self.spots.clear();
            let areas = menu(&mut self.canvas, open).into_iter().enumerate();
            self.spots.extend(areas.map(|(i, area)| (area, Spot::MenuItem(i))));
        }
        if !hud.stats.is_empty() {
            stats(&mut self.canvas, hud.stats);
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

    /// 화면의 실제 픽셀 위치에 있는 것
    pub fn spot(&self, at: [f32; 2]) -> Option<Spot> {
        let [x, y] = at.map(|v| (v / self.canvas.scale().max(1) as f32).floor() as i32);
        let inside = |[x0, y0, x1, y1]: [i32; 4]| (x0..x1).contains(&x) && (y0..y1).contains(&y);
        self.spots.iter().find(|(area, _)| inside(*area)).map(|(_, spot)| *spot)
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
            let answers = open.choosing().map(|(choices, cursor)| Answers {
                texts: choices.iter().map(|c| c.text.as_str()).collect(),
                cursor,
            });
            let areas = dialogue(&mut self.canvas, &speech, answers.as_ref()).into_iter();
            self.spots.extend(areas.enumerate().map(|(i, area)| (area, Spot::Answer(i))));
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
