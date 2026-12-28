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
/// 고르는 목록 한 줄의 높이. 손가락으로 누를 수 있을 만큼 큽니다.
const ROW: i32 = 19;

/// 대화창에 보여 줄 내용
pub struct Speech<'a> {
    pub name: &'a str,
    pub text: &'a str,
    /// 앞에서부터 보여 줄 글자 수
    pub shown: usize,
    pub finished: bool,
    pub time: f32,
}

/// 고를 수 있는 대답
pub struct Answers<'a> {
    pub texts: Vec<&'a str>,
    pub cursor: usize,
}

/// 화면 아래쪽 대화창. 고를 대답이 있으면 상자 위 오른쪽에 띄우고, 대답마다 누를 수 있는 자리를 돌려줍니다.
pub fn dialogue(
    canvas: &mut Canvas,
    speech: &Speech<'_>,
    answers: Option<&Answers<'_>>,
) -> Vec<[i32; 4]> {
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
    if let Some(answers) = answers {
        let wide = answers.texts.iter().map(|t| font.width(t)).max().unwrap_or(0) + 34;
        let tall = answers.texts.len() as i32 * ROW + 10;
        let [right, bottom] = [x + width - 6, y - 5];
        return list(canvas, [right - wide, bottom - tall], wide, &answers.texts, answers.cursor);
    }
    if speech.finished {
        let bob = i32::from((speech.time * 2.5).fract() < 0.5);
        canvas.text([x + width - 18, y + height - 17 + bob], "▼", EDGE);
    }
    Vec::new()
}

/// 가운데에 뜨는 메뉴
pub struct Menu<'a> {
    pub title: &'a str,
    pub items: Vec<&'a str>,
    pub cursor: usize,
}

/// 항목마다 누를 수 있는 자리를 돌려줍니다.
pub fn menu(canvas: &mut Canvas, menu: &Menu<'_>) -> Vec<[i32; 4]> {
    let font = Font::galmuri();
    let [screen_w, screen_h] = canvas.size();
    canvas.rect([0, 0, screen_w, screen_h], Rgba::hex(0x0c0c18, 0.55));
    let widest = menu.items.iter().map(|t| font.width(t)).max().unwrap_or(0).max(110);
    let width = (widest + 44).max(font.width(menu.title) + 28);
    let height = 30 + menu.items.len() as i32 * ROW + 10;
    let (x, y) = ((screen_w - width) / 2, (screen_h - height) / 2);
    // 목록과 제목이 한 상자로 보이게 바깥 테두리를 먼저 그립니다.
    frame(canvas, [x, y, x + width, y + height]);
    let title = x + (width - font.width(menu.title)) / 2;
    canvas.shadowed([title, y + 8], menu.title, NAME, SHADE);
    canvas.rect([x + 10, y + 26, x + width - 10, y + 27], EDGE_DARK);
    rows(canvas, [x, y + 32], width, &menu.items, menu.cursor)
}

/// 오른쪽 위 메뉴 단추. 터치하는 기기에서만 보입니다.
pub fn menu_button(canvas: &mut Canvas) -> [i32; 4] {
    // 아이폰의 둥근 모서리와 노치에 가려지지 않게 안쪽으로 들입니다.
    let x = canvas.size()[0] - 84;
    let area = [x, 12, x + 24, 34];
    frame(canvas, area);
    for bar in 0..3 {
        canvas.rect([x + 6, 17 + bar * 5, x + 18, 19 + bar * 5], PAPER);
    }
    area
}

/// 화면 전체를 어둡게 덮습니다.
pub fn curtain(canvas: &mut Canvas, dark: f32) {
    let [w, h] = canvas.size();
    canvas.rect([0, 0, w, h], Rgba::hex(0x000000, dark));
}

fn list(
    canvas: &mut Canvas,
    [x, y]: [i32; 2],
    width: i32,
    items: &[&str],
    cursor: usize,
) -> Vec<[i32; 4]> {
    frame(canvas, [x, y, x + width, y + items.len() as i32 * ROW + 10]);
    rows(canvas, [x, y + 5], width, items, cursor)
}

fn rows(
    canvas: &mut Canvas,
    [x, y]: [i32; 2],
    width: i32,
    items: &[&str],
    cursor: usize,
) -> Vec<[i32; 4]> {
    let mut areas = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let top = y + i as i32 * ROW;
        let area = [x + 5, top, x + width - 5, top + ROW];
        let chosen = i == cursor;
        if chosen {
            canvas.rect(area, Rgba::hex(0xc9a56a, 0.22));
            canvas.text([x + 9, top + 3], "▶", EDGE);
        }
        canvas.shadowed([x + 22, top + 3], item, if chosen { NAME } else { PAPER }, SHADE);
        areas.push(area);
    }
    areas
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
        dialogue(&mut canvas, &speech, None);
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
        dialogue(&mut canvas, &speech, None);
        let [w, h] = canvas.size().map(|v| v as f32);
        assert!(canvas.quads.iter().all(|q| q.rect[0] >= 0.0 && q.rect[2] <= w && q.rect[3] <= h));
    }
    #[test]
    fn every_answer_gets_its_own_area_on_screen() {
        let mut canvas = Canvas::default();
        canvas.begin([844, 390]);
        let speech = Speech { name: "", text: "갈래?", shown: 9, finished: true, time: 0.0 };
        let answers = Answers { texts: vec!["응", "나중에", "싫어", "글쎄"], cursor: 1 };
        let areas = dialogue(&mut canvas, &speech, Some(&answers));
        assert_eq!(areas.len(), 4);
        assert!(areas.windows(2).all(|w| w[0][3] <= w[1][1]), "겹치지 않음: {areas:?}");
        assert!(areas[0][1] >= 0, "작은 화면에서도 위로 넘치지 않음: {areas:?}");

        let items = vec!["계속하기", "처음부터 다시"];
        let areas = menu(&mut canvas, &Menu { title: "잠깐 멈춤", items, cursor: 0 });
        assert_eq!(areas.len(), 2);
    }
}
