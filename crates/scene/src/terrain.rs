use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// 지형 한 변의 최대 칸 수
pub const MAX_SIDE: usize = 256;

/// 물 표면은 옆 땅보다 이만큼 낮게 그립니다.
pub const WATER_DROP: f32 = 0.25;

/// 글자 지도로 적는 높이 격자.
///
/// `tiles`와 `heights`는 같은 크기입니다. 첫 줄이 화면 뒤쪽(-Z), 첫 글자가 왼쪽(-X)입니다.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Terrain {
    /// 글자 → 타일 이름
    pub legend: BTreeMap<char, String>,
    /// 한 글자가 한 칸
    pub tiles: Vec<String>,
    /// 반 칸 단위 높이. 0~9 다음은 a(10)~z(35)
    pub heights: Vec<String>,
}

impl Terrain {
    pub fn depth(&self) -> usize {
        self.tiles.len()
    }

    pub fn width(&self) -> usize {
        self.tiles.first().map_or(0, |row| row.chars().count())
    }

    pub fn contains(&self, x: i32, z: i32) -> bool {
        x >= 0 && z >= 0 && (x as usize) < self.width() && (z as usize) < self.depth()
    }

    /// 칸의 타일 이름
    pub fn tile(&self, x: i32, z: i32) -> Option<&str> {
        let glyph = self.glyph(&self.tiles, x, z)?;
        self.legend.get(&glyph).map(String::as_str)
    }

    /// 칸 윗면의 높이(단위). 지도 밖은 `None`
    pub fn height(&self, x: i32, z: i32) -> Option<f32> {
        self.glyph(&self.heights, x, z)?.to_digit(36).map(|h| h as f32 * 0.5)
    }

    fn glyph(&self, rows: &[String], x: i32, z: i32) -> Option<char> {
        let row = rows.get(usize::try_from(z).ok()?)?;
        let x = usize::try_from(x).ok()?;
        // 글자 지도는 대부분 ASCII라 빠른 길을 먼저 봅니다.
        if row.is_ascii() { row.as_bytes().get(x).map(|b| *b as char) } else { row.chars().nth(x) }
    }

    /// 직사각형 영역을 칠합니다. 지도 밖은 무시합니다.
    pub(crate) fn paint(
        &mut self,
        [x0, z0, x1, z1]: [i32; 4],
        glyph: Option<char>,
        height: Option<u8>,
    ) {
        let digit = height.map(|h| char::from_digit(u32::from(h), 36).expect("검증된 높이"));
        let fill = |rows: &mut Vec<String>, value: Option<char>| {
            let Some(value) = value else { return };
            for (z, row) in rows.iter_mut().enumerate() {
                if (z as i32) < z0 || (z as i32) > z1 {
                    continue;
                }
                *row = row
                    .chars()
                    .enumerate()
                    .map(|(x, old)| if (x as i32) >= x0 && (x as i32) <= x1 { value } else { old })
                    .collect();
            }
        };
        fill(&mut self.tiles, glyph);
        fill(&mut self.heights, digit);
    }
}

#[cfg(test)]
mod tests {
    use crate::test_scene;

    #[test]
    fn reads_tiles_and_heights() {
        let t = test_scene::small().terrain;
        assert_eq!((t.width(), t.depth()), (4, 3));
        assert_eq!(t.tile(2, 1), Some("stone"));
        assert_eq!(t.height(2, 1), Some(1.0));
        assert_eq!(t.height(3, 1), Some(2.0));
        assert_eq!(t.height(-1, 0), None);
        assert_eq!(t.tile(4, 0), None);
    }

    #[test]
    fn paint_changes_only_the_rectangle() {
        let mut t = test_scene::small().terrain;
        t.paint([1, 0, 2, 1], Some('w'), Some(11));
        assert_eq!(t.tiles, ["gwwg", "gwws", "gwww"]);
        assert_eq!(t.heights, ["0bb0", "0bb4", "0000"]);
    }
}
