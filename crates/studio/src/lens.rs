use dotorama_engine::{Shot, Stage};
use egui::{Pos2, Rect};
use glam::Vec3;

/// 앱 화면의 점과 씬 안의 자리를 서로 바꿉니다.
#[derive(Clone, Copy)]
pub struct Lens<'a> {
    pub stage: &'a Stage,
    pub shot: &'a Shot,
    pub rect: Rect,
}

impl Lens<'_> {
    fn unit(&self, at: Pos2) -> [f32; 2] {
        ((at - self.rect.min) / self.rect.size()).into()
    }

    pub fn entity(&self, at: Pos2) -> Option<&str> {
        self.stage.pick(self.unit(at), self.rect.aspect_ratio(), self.shot)
    }

    pub fn ground(&self, at: Pos2) -> Option<Vec3> {
        self.stage.pick_ground(self.unit(at), self.rect.aspect_ratio(), self.shot)
    }

    pub fn screen(&self, point: Vec3) -> Option<Pos2> {
        let [x, y] = self.stage.project(point, self.rect.aspect_ratio(), self.shot)?;
        Some(self.rect.min + egui::vec2(x, y) * self.rect.size())
    }

    /// 엔티티의 발이 보이는 곳
    pub fn feet(&self, id: &str) -> Option<Pos2> {
        self.screen(self.stage.world.position(id)?)
    }
}
