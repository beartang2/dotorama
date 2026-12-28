//! 지형 붓: 바닥 타일과 높이를 칠합니다.

use std::collections::BTreeSet;

use dotorama_engine::scene::{Edit, Scene};
use glam::Vec2;

pub const MAX_SIZE: i32 = 9;
/// 씬 형식이 적을 수 있는 가장 높은 단계 (반 칸 단위)
const TOP: u8 = 35;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint<'a> {
    Tile(&'a str),
    Raise,
    Lower,
    /// 칠하기 시작한 칸의 높이에 맞추기
    Flatten,
}

/// 마우스를 누르고 뗄 때까지의 한 획
#[derive(Default)]
pub struct Stroke {
    /// 파일에 저장할 편집 명령. Claude가 쓰는 `scene_edit`과 같은 것이라 같은 검증을 거칩니다.
    pub edits: Vec<Edit>,
    /// 한 획에서 같은 칸은 한 번만 바꿉니다. 문질러도 계속 높아지지 않습니다.
    touched: BTreeSet<[i32; 2]>,
    last: Option<Vec2>,
    level: Option<u8>,
}

impl Stroke {
    /// 앞 지점부터 `to`까지 칠합니다. 이번에 새로 생긴 편집 명령만 돌려줍니다.
    pub fn drag(&mut self, scene: &Scene, paint: Paint<'_>, size: i32, to: Vec2) -> &[Edit] {
        let from = self.last.replace(to).unwrap_or(to);
        let before = self.edits.len();
        // 빠르게 그어도 빈 칸이 생기지 않게 반 칸씩 옮겨 가며 찍습니다.
        let stamps = (from.distance(to) * 2.0).ceil().max(1.0) as i32;
        for i in 1..=stamps {
            self.stamp(scene, paint, footprint(from.lerp(to, i as f32 / stamps as f32), size));
        }
        &self.edits[before..]
    }

    fn stamp(&mut self, scene: &Scene, paint: Paint<'_>, [x0, z0, x1, z1]: [i32; 4]) {
        for (x, z) in (z0..=z1).flat_map(|z| (x0..=x1).map(move |x| (x, z))) {
            let Some(height) = scene.terrain.height(x, z) else { continue };
            if !self.touched.insert([x, z]) {
                continue;
            }
            let now = (height * 2.0) as u8;
            let level = *self.level.get_or_insert(now);
            let (tile, height) = match paint {
                Paint::Tile(name) => (Some(name), None),
                Paint::Raise => (None, Some((now + 1).min(TOP))),
                Paint::Lower => (None, Some(now.saturating_sub(1))),
                Paint::Flatten => (None, Some(level)),
            };
            let same = tile.is_none_or(|t| scene.terrain.tile(x, z) == Some(t))
                && height.is_none_or(|h| h == now);
            if !same {
                let tile = tile.map(str::to_owned);
                self.edits.push(Edit::Paint { rect: [x, z, x, z], tile, height });
            }
        }
    }
}

/// 붓이 덮는 칸 [x0, z0, x1, z1]. 양 끝을 포함합니다.
pub fn footprint(center: Vec2, size: i32) -> [i32; 4] {
    let corner = (center - Vec2::splat((size - 1) as f32 * 0.5)).floor().as_ivec2();
    [corner.x, corner.y, corner.x + size - 1, corner.y + size - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> Scene {
        let row = |c: &str| vec![c.repeat(8); 6];
        Scene::from_json(
            &serde_json::json!({
                "name": "", "tileset": "t.json", "entities": [],
                "terrain": {"legend": {"g": "grass"}, "tiles": row("g"), "heights": row("2")}
            })
            .to_string(),
        )
        .unwrap()
    }

    #[test]
    fn brush_is_centred_on_the_pointer() {
        assert_eq!(footprint(Vec2::new(3.9, 2.1), 1), [3, 2, 3, 2]);
        assert_eq!(footprint(Vec2::new(3.5, 2.5), 3), [2, 1, 4, 3]);
        assert_eq!(footprint(Vec2::new(3.9, 2.1), 2), [3, 1, 4, 2]);
    }

    #[test]
    fn fast_strokes_leave_no_gaps_and_never_double_up() {
        let mut scene = scene();
        let mut stroke = Stroke::default();
        for x in [0.5, 7.5, 0.5] {
            let edits = stroke.drag(&scene, Paint::Raise, 1, Vec2::new(x, 2.5)).to_vec();
            scene.apply(&edits).unwrap();
        }
        assert_eq!(scene.terrain.heights[2], "33333333");
        assert_eq!(scene.terrain.heights[1], "22222222");
    }

    #[test]
    fn flatten_uses_the_first_cell_and_the_edge_is_safe() {
        let mut scene = scene();
        scene.terrain.heights[0] = "52222222".into();
        let mut stroke = Stroke::default();
        stroke.drag(&scene, Paint::Flatten, 1, Vec2::new(0.5, 0.5));
        stroke.drag(&scene, Paint::Flatten, 3, Vec2::new(0.5, 0.5));
        scene.apply(&stroke.edits).unwrap();
        assert_eq!(scene.terrain.heights[..3], ["55222222", "55222222", "22222222"]);
    }

    #[test]
    fn painting_the_same_tile_changes_nothing() {
        let mut stroke = Stroke::default();
        assert!(stroke.drag(&scene(), Paint::Tile("grass"), 3, Vec2::new(4.0, 3.0)).is_empty());
    }
}
