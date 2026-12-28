use crate::canvas::{Canvas, Rgba};
use crate::font::Font;

// 밝은 낮에도 배경이 글자를 방해하지 않을 만큼 진하게 둡니다.
const PANEL: Rgba = Rgba::hex(0x1a1a30, 0.96);
const EDGE: Rgba = Rgba::hex(0xc9a56a, 1.0);
const EDGE_DARK: Rgba = Rgba::hex(0x6b4a3a, 1.0);
const PAPER: Rgba = Rgba::hex(0xf6ead2, 1.0);
const INK: Rgba = Rgba::hex(0x2a1f33, 1.0);
const SHADE: Rgba = Rgba::hex(0x0c0c18, 0.8);
const NAME: Rgba = Rgba::hex(0xffd08a, 1.0);

const MAX_WIDTH: i32 = 400;
const MARGIN: i32 = 12;
const PADDING: i32 = 12;
/// 한 번에 보여 줄 줄 수. 대사가 더 길면 상자가 위로 자랍니다.
const LINES: i32 = 3;

/// 대화창에 보여 줄 내용
pub struct Speech<'a> {
    pub name: &'a str,
    pub text: &'a str,
    /// 앞에서부터 보여 줄 글자 수
    pub shown: usize,
    pub finished: bool,
    pub time: f32,
}

/// 화면 아래쪽 대화창
pub fn dialogue(canvas: &mut Canvas, speech: &Speech<'_>) {
    let font = Font::galmuri();
    let [screen_w, screen_h] = canvas.size();
    let width = (screen_w - MARGIN * 2).min(MAX_WIDTH);
    let lines = font.wrap(speech.text, width - PADDING * 2 - 10);
    let rows = (lines.len() as i32).max(LINES);
    let height = rows * font.line_height() + PADDING * 2 - 2;
    let x = (screen_w - width) / 2;
    let y = screen_h - height - MARGIN;

    frame(canvas, [x, y, x + width, y + height]);
    if !speech.name.is_empty() {
        let tag = font.width(speech.name) + 14;
        let plate = [x + 8, y - 13, x + 8 + tag, y + 6];
        // 한 겹 더 깔아 뒤에 있는 대화창 테두리가 비치지 않게 합니다.
        canvas.rect(plate, PANEL);
        frame(canvas, plate);
        canvas.shadowed([x + 15, y - 12], speech.name, NAME, SHADE);
    }

    for (row, line) in lines.iter().enumerate() {
        let visible: String =
            line.text.chars().take(speech.shown.saturating_sub(line.start)).collect();
        let at = [x + PADDING, y + PADDING + row as i32 * font.line_height()];
        canvas.shadowed(at, &visible, PAPER, SHADE);
    }
    if speech.finished {
        let bob = i32::from((speech.time * 2.5).fract() < 0.5);
        canvas.text([x + width - 18, y + height - 17 + bob], "▼", EDGE);
    }
}

/// 말을 걸 수 있는 상대 머리 위의 말풍선. `at`은 뾰족한 끝이 가리킬 곳
pub fn prompt(canvas: &mut Canvas, [x, y]: [i32; 2], time: f32) {
    let y = y - 4 - i32::from((time * 1.6).fract() < 0.5);
    let (left, top) = (x - 9, y - 15);
    canvas.rect([left + 1, top, left + 18, top + 12], INK);
    canvas.rect([left, top + 1, left + 19, top + 11], INK);
    canvas.rect([left + 1, top + 1, left + 18, top + 11], PAPER);
    for step in 0..3 {
        canvas.rect([x - 2 + step, top + 11 + step, x + 3 - step, top + 12 + step], PAPER);
    }
    for dot in 0..3 {
        let dx = left + 4 + dot * 5;
        canvas.rect([dx, top + 5, dx + 2, top + 7], INK);
    }
}

/// 왼쪽 위 성능 표시
pub fn stats(canvas: &mut Canvas, lines: &[String]) {
    let font = Font::galmuri();
    let width = lines.iter().map(|l| font.width(l)).max().unwrap_or(0);
    let height = lines.len() as i32 * font.line_height();
    canvas.rect([4, 4, width + 14, height + 10], Rgba::hex(0x0c0c18, 0.7));
    for (row, line) in lines.iter().enumerate() {
        canvas.text([9, 7 + row as i32 * font.line_height()], line, PAPER);
    }
}

/// 모서리를 한 픽셀 깎은 두 겹 테두리 상자
fn frame(canvas: &mut Canvas, [x0, y0, x1, y1]: [i32; 4]) {
    canvas.rect([x0 + 1, y0 + 1, x1 - 1, y1 - 1], PANEL);
    for (rect, color) in [
        ([x0 + 1, y0, x1 - 1, y0 + 1], EDGE),
        ([x0 + 1, y1 - 1, x1 - 1, y1], EDGE_DARK),
        ([x0, y0 + 1, x0 + 1, y1 - 1], EDGE),
        ([x1 - 1, y0 + 1, x1, y1 - 1], EDGE_DARK),
    ] {
        canvas.rect(rect, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letters(text: &str, shown: usize) -> usize {
        let mut canvas = Canvas::default();
        canvas.begin([1280, 720]);
        let speech = Speech { name: "", text, shown, finished: false, time: 0.0 };
        dialogue(&mut canvas, &speech);
        let solid = crate::Atlas::solid();
        // 글자마다 그림자가 하나씩 더 있습니다.
        canvas.quads.iter().filter(|q| q.source != solid).count() / 2
    }

    #[test]
    fn only_revealed_letters_are_drawn_even_after_a_line_break() {
        assert_eq!(letters("가나다\n라마바", 0), 0);
        assert_eq!(letters("가나다\n라마바", 2), 2);
        // 줄바꿈도 한 글자로 셉니다.
        assert_eq!(letters("가나다\n라마바", 4), 3);
        assert_eq!(letters("가나다\n라마바", 5), 4);
        assert_eq!(letters("가나다\n라마바", 7), 6);
    }

    #[test]
    fn long_text_grows_the_box_instead_of_spilling() {
        let mut canvas = Canvas::default();
        canvas.begin([1280, 720]);
        let text = "도토리 숲 이야기 ".repeat(20);
        let speech = Speech { name: "곰", text: &text, shown: 999, finished: true, time: 0.0 };
        dialogue(&mut canvas, &speech);
        let [w, h] = canvas.size().map(|v| v as f32);
        assert!(canvas.quads.iter().all(|q| q.rect[0] >= 0.0 && q.rect[2] <= w && q.rect[3] <= h));
    }
}
