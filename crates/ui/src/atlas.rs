use std::collections::HashMap;

use crate::font::{Font, Glyph};

/// 글자 그림판 한 변의 픽셀 수
pub const ATLAS_SIDE: u32 = 512;
const CELL: u32 = 16;
const SLOTS: u32 = (ATLAS_SIDE / CELL) * (ATLAS_SIDE / CELL);

/// 쓴 글자만 모아 둔 한 장짜리 그림. 한글 전체를 올리면 커지므로 필요한 것만 그립니다.
pub struct Atlas {
    pub pixels: Vec<u8>,
    /// 내용이 바뀔 때마다 커집니다.
    pub version: u64,
    slots: HashMap<char, u32>,
}

impl Default for Atlas {
    fn default() -> Self {
        let mut atlas = Self {
            pixels: vec![0; (ATLAS_SIDE * ATLAS_SIDE) as usize],
            version: 0,
            slots: HashMap::new(),
        };
        atlas.clear();
        atlas
    }
}

impl Atlas {
    /// 0번 칸은 단색 사각형을 그릴 때 쓰는 흰색입니다.
    fn clear(&mut self) {
        self.pixels.fill(0);
        self.slots.clear();
        for y in 0..CELL {
            for x in 0..CELL {
                self.pixels[(y * ATLAS_SIDE + x) as usize] = 255;
            }
        }
        self.version += 1;
    }

    /// 자리가 얼마 안 남았으면 비웁니다. 프레임을 시작할 때만 불러야 그리던 글자가 바뀌지 않습니다.
    pub fn make_room(&mut self) {
        if self.slots.len() as u32 + 1 > SLOTS * 3 / 4 {
            self.clear();
        }
    }

    pub const fn solid() -> [f32; 4] {
        let middle = CELL as f32 * 0.5;
        [middle, middle, middle, middle]
    }

    /// 글자가 있는 자리 [x0, y0, x1, y1]. 처음 쓰는 글자면 그려 넣습니다.
    pub fn place(&mut self, font: &Font, glyph: &Glyph) -> Option<[f32; 4]> {
        let next = self.slots.len() as u32 + 1;
        let slot = match self.slots.get(&glyph.code) {
            Some(slot) => *slot,
            None if next < SLOTS && glyph.size.iter().all(|s| *s <= CELL) => {
                self.slots.insert(glyph.code, next);
                self.draw(font, glyph, next);
                next
            }
            None => return None,
        };
        let [x, y] = Self::corner(slot).map(|v| v as f32);
        Some([x, y, x + glyph.size[0] as f32, y + glyph.size[1] as f32])
    }

    fn corner(slot: u32) -> [u32; 2] {
        let columns = ATLAS_SIDE / CELL;
        [slot % columns * CELL, slot / columns * CELL]
    }

    fn draw(&mut self, font: &Font, glyph: &Glyph, slot: u32) {
        let [x0, y0] = Self::corner(slot);
        for y in 0..glyph.size[1] {
            for x in 0..glyph.size[0] {
                if font.dot(glyph, x, y) {
                    self.pixels[((y0 + y) * ATLAS_SIDE + x0 + x) as usize] = 255;
                }
            }
        }
        self.version += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_drawn_once_and_room_is_made_when_full() {
        let font = Font::galmuri();
        let mut atlas = Atlas::default();
        let first = atlas.place(font, &font.glyph('가'));
        let version = atlas.version;
        assert_eq!(atlas.place(font, &font.glyph('가')), first);
        assert_eq!(atlas.version, version, "같은 글자는 다시 그리지 않음");
        for letter in ('가'..='힣').take(900) {
            assert!(atlas.place(font, &font.glyph(letter)).is_some());
        }
        atlas.make_room();
        assert!(atlas.slots.is_empty());
    }
}
