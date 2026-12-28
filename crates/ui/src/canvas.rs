use crate::atlas::Atlas;
use crate::font::Font;

/// sRGB 색과 투명도, 0~1
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba(pub [f32; 4]);

const fn part(byte: u32) -> f32 {
    (byte & 255) as f32 / 255.0
}

impl Rgba {
    pub const fn hex(rgb: u32, alpha: f32) -> Self {
        Self([part(rgb >> 16), part(rgb >> 8), part(rgb), alpha])
    }
}

/// 사각형 하나. 위치와 그림판 좌표 모두 픽셀 단위 [x0, y0, x1, y1]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub rect: [f32; 4],
    pub source: [f32; 4],
    pub color: Rgba,
}

/// 한 프레임 동안 화면 위에 그릴 것을 모읍니다.
#[derive(Default)]
pub struct Canvas {
    pub atlas: Atlas,
    pub quads: Vec<Quad>,
    size: [i32; 2],
    scale: u32,
}

impl Canvas {
    /// 새 프레임을 시작합니다. `screen`은 실제 화면 픽셀 크기입니다.
    pub fn begin(&mut self, screen: [u32; 2]) {
        self.atlas.make_room();
        self.quads.clear();
        // 짧은 변 기준 360 가상 픽셀 안팎. 반드시 정수 배라야 도트 크기가 고르게 보입니다.
        let short = screen[0].min(screen[1]);
        self.scale = ((short as f32 / 360.0).round() as u32).max(1);
        self.size = screen.map(|v| v.div_ceil(self.scale) as i32);
    }

    /// 가상 화면 크기
    pub fn size(&self) -> [i32; 2] {
        self.size
    }

    /// 가상 픽셀 하나가 실제 몇 픽셀인지
    pub fn scale(&self) -> u32 {
        self.scale
    }

    pub fn rect(&mut self, [x0, y0, x1, y1]: [i32; 4], color: Rgba) {
        if x1 > x0 && y1 > y0 {
            let rect = [x0, y0, x1, y1].map(|v| v as f32);
            self.quads.push(Quad { rect, source: Atlas::solid(), color });
        }
    }

    /// 한 줄을 그리고 끝난 x를 돌려줍니다. `at`은 글자의 왼쪽 위
    pub fn text(&mut self, [mut x, y]: [i32; 2], text: &str, color: Rgba) -> i32 {
        let font = Font::galmuri();
        for letter in text.chars() {
            let glyph = font.glyph(letter);
            if letter != ' '
                && let Some(source) = self.atlas.place(font, &glyph)
            {
                let (left, top) = (x + glyph.offset[0], y + glyph.offset[1]);
                let [w, h] = glyph.size.map(|v| v as i32);
                let rect = [left, top, left + w, top + h].map(|v| v as f32);
                self.quads.push(Quad { rect, source, color });
            }
            x += glyph.advance;
        }
        x
    }

    /// 어떤 배경에서도 읽히도록 오른쪽 아래에 그림자를 깝니다.
    pub fn shadowed(&mut self, [x, y]: [i32; 2], text: &str, color: Rgba, shadow: Rgba) -> i32 {
        self.text([x + 1, y + 1], text, shadow);
        self.text([x, y], text, color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_is_a_whole_number_for_common_screens() {
        let mut canvas = Canvas::default();
        for (screen, scale) in [
            ([1280, 720], 2),
            ([1920, 1080], 3),
            ([2532, 1170], 3),
            ([3840, 2160], 6),
            ([500, 300], 1),
        ] {
            canvas.begin(screen);
            assert_eq!(canvas.scale(), scale, "{screen:?}");
        }
    }

    #[test]
    fn text_makes_one_quad_per_visible_letter() {
        let mut canvas = Canvas::default();
        canvas.begin([1280, 720]);
        let end = canvas.text([10, 10], "안녕 봄", Rgba::hex(0xffffff, 1.0));
        assert_eq!(canvas.quads.len(), 3);
        assert_eq!(end, 10 + Font::galmuri().width("안녕 봄"));
    }
}
