//! 화면의 한 점과 씬 안의 자리를 서로 바꿉니다. 화면 좌표는 왼쪽 위가 (0, 0), 오른쪽 아래가 (1, 1)입니다.

use glam::{Vec2, Vec3};

use crate::extract::{Shot, camera};
use crate::stage::Stage;

/// 땅을 찾으며 나아가는 간격(칸). 지형의 가장 작은 단위인 반 칸보다 충분히 작아야 합니다.
const MARCH: f32 = 0.04;
/// 지형 높이는 0~17.5칸이고 물은 조금 더 낮습니다.
const HEIGHTS: [f32; 2] = [-0.5, 18.0];

struct Ray {
    eye: Vec3,
    /// 길이 1
    direction: Vec3,
    pitch: f32,
}

impl Stage {
    fn ray(&self, at: [f32; 2], aspect: f32, shot: &Shot) -> Ray {
        let camera = camera(self, 1.0, aspect, shot);
        let ndc = Vec3::new(at[0] * 2.0 - 1.0, 1.0 - at[1] * 2.0, 0.5);
        let eye = camera.eye();
        let through = camera.view_proj(aspect).inverse().project_point3(ndc);
        Ray { eye, direction: (through - eye).normalize(), pitch: camera.pitch }
    }

    /// 그 점에 보이는 엔티티
    pub fn pick(&self, at: [f32; 2], aspect: f32, shot: &Shot) -> Option<&str> {
        let ray = self.ray(at, aspect, shot);
        let mut best: Option<(f32, &str)> = None;
        for (entity, pose) in self.scene.entities.iter().zip(self.world.poses(1.0)) {
            let Some(sprite) = &entity.sprite else { continue };
            let Some((_, sheet)) = self.assets.sheet(&sprite.sheet) else { continue };
            // 스프라이트는 z가 일정한 판이므로, 광선이 그 z에 닿는 곳만 보면 됩니다.
            let t = (pose.position.z - ray.eye.z) / ray.direction.z;
            let hit = ray.eye + ray.direction * t - pose.position;
            let [width, height] = sheet.size_units();
            let inside =
                hit.x.abs() < width * 0.5 && (0.0..height / ray.pitch.cos()).contains(&hit.y);
            if t > 0.0 && inside && best.is_none_or(|(near, _)| t < near) {
                best = Some((t, &entity.id));
            }
        }
        best.map(|(_, id)| id)
    }

    /// 그 점에 보이는 땅. 지도 밖은 가장자리가 계속 이어진다고 봅니다.
    pub fn pick_ground(&self, at: [f32; 2], aspect: f32, shot: &Shot) -> Option<Vec3> {
        let ray = self.ray(at, aspect, shot);
        if ray.direction.y >= -0.01 {
            return None;
        }
        let reach = |y: f32| ((y - ray.eye.y) / ray.direction.y).max(0.0);
        let (mut t, end) = (reach(HEIGHTS[1]), reach(HEIGHTS[0]));
        while t < end {
            let point = ray.eye + ray.direction * t;
            let surface = self.world.ground.surface(Vec2::new(point.x, point.z));
            if point.y <= surface {
                return Some(point.with_y(surface));
            }
            t += MARCH;
        }
        None
    }

    /// 씬 안의 자리가 화면 어디에 보이는지. 카메라 뒤에 있으면 `None`
    pub fn project(&self, point: Vec3, aspect: f32, shot: &Shot) -> Option<[f32; 2]> {
        let clip = camera(self, 1.0, aspect, shot).view_proj(aspect) * point.extend(1.0);
        (clip.w > 0.0).then(|| [0.5 + 0.5 * clip.x / clip.w, 0.5 - 0.5 * clip.y / clip.w])
    }
}
