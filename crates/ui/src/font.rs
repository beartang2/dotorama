use std::sync::LazyLock;

/// 갈무리11 (이민서, SIL OFL 1.1). 형식 설명은 tools/convert_font.py에 있습니다.
static GALMURI: LazyLock<Font> = LazyLock::new(|| {
    Font::parse(include_bytes!("../fonts/galmuri11.dotfont"))
        .expect("글꼴은 저장소에 들어 있습니다")
});

const HEADER: usize = 12;
const ENTRY: usize = 16;

/// 도트 글꼴. 글자는 필요할 때 표에서 바로 찾습니다.
pub struct Font {
    data: &'static [u8],
    count: usize,
    ascent: i32,
    descent: i32,
}

/// 글자 하나의 모양과 자리
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub code: char,
    pub advance: i32,
    pub size: [u32; 2],
    /// 펜 위치에서 왼쪽 위 모서리까지
    pub offset: [i32; 2],
    bits: usize,
}

impl Font {
    pub fn galmuri() -> &'static Self {
        &GALMURI
    }

    fn parse(data: &'static [u8]) -> Option<Self> {
        if data.get(..4)? != b"DOTF" {
            return None;
        }
        let count = u32::from_le_bytes(data.get(4..8)?.try_into().ok()?) as usize;
        let font = Self { data, count, ascent: i32::from(data[8]), descent: i32::from(data[9]) };
        (data.len() >= HEADER + count * ENTRY).then_some(font)
    }

    pub fn line_height(&self) -> i32 {
        self.ascent + self.descent + 2
    }

    fn entry(&self, index: usize) -> &'static [u8] {
        let start = HEADER + index * ENTRY;
        &self.data[start..start + ENTRY]
    }

    fn code(&self, index: usize) -> u32 {
        u32::from_le_bytes(self.entry(index)[..4].try_into().expect("4바이트"))
    }

    fn find(&self, letter: char) -> Option<Glyph> {
        let wanted = letter as u32;
        let (mut low, mut high) = (0, self.count);
        while low < high {
            let middle = (low + high) / 2;
            if self.code(middle) < wanted { low = middle + 1 } else { high = middle }
        }
        if low == self.count || self.code(low) != wanted {
            return None;
        }
        let entry = self.entry(low);
        let bits = u32::from_le_bytes(entry[4..8].try_into().expect("4바이트")) as usize;
        let signed = |byte: u8| i32::from(byte.cast_signed());
        Some(Glyph {
            code: letter,
            advance: i32::from(entry[8]),
            size: [u32::from(entry[9]), u32::from(entry[10])],
            offset: [signed(entry[11]), signed(entry[12])],
            bits,
        })
    }

    /// 글꼴에 없는 글자는 네모로 보여 줍니다. 조용히 사라지면 대사가 잘린 것을 알 수 없습니다.
    pub fn glyph(&self, letter: char) -> Glyph {
        self.find(letter).or_else(|| self.find('□')).or_else(|| self.find('?')).expect("기본 글자")
    }

    /// 글자의 도트 하나가 칠해져 있는지
    pub fn dot(&self, glyph: &Glyph, x: u32, y: u32) -> bool {
        let bit = glyph.bits + (y * glyph.size[0] + x) as usize;
        let byte = self.data[HEADER + self.count * ENTRY + bit / 8];
        byte >> (7 - bit % 8) & 1 == 1
    }

    pub fn width(&self, text: &str) -> i32 {
        text.chars().map(|c| self.glyph(c).advance).sum()
    }

    /// `width`를 넘지 않게 줄을 나눕니다. 낱말 사이에서 끊고, 한 낱말이 너무 길면 글자에서 끊습니다.
    pub fn wrap(&self, text: &str, width: i32) -> Vec<Line> {
        let mut lines = Vec::new();
        let mut start = 0;
        for paragraph in text.split('\n') {
            let mut line = Line { start, text: String::new() };
            for word in paragraph.split_inclusive(' ') {
                if !line.text.is_empty()
                    && self.width(&line.text) + self.width(word.trim_end()) > width
                {
                    lines.push(line.next());
                }
                for letter in word.chars() {
                    if letter != ' ' && self.width(&line.text) + self.glyph(letter).advance > width
                    {
                        lines.push(line.next());
                    }
                    line.text.push(letter);
                }
            }
            lines.push(line);
            start += paragraph.chars().count() + 1;
        }
        lines
    }
}

/// 나눈 줄 하나
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// 원문에서 이 줄이 시작하는 글자 번호
    pub start: usize,
    pub text: String,
}

impl Line {
    /// 지금까지의 줄을 내보내고, 바로 이어지는 빈 줄이 됩니다.
    fn next(&mut self) -> Self {
        let start = self.start + self.text.chars().count();
        std::mem::replace(self, Self { start, text: String::new() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(letter: char) -> Vec<String> {
        let font = Font::galmuri();
        let glyph = font.glyph(letter);
        (0..glyph.size[1])
            .map(|y| {
                (0..glyph.size[0]).map(|x| if font.dot(&glyph, x, y) { '#' } else { '.' }).collect()
            })
            .collect()
    }

    #[test]
    fn all_modern_hangul_is_included() {
        let font = Font::galmuri();
        assert!(('가'..='힣').all(|c| font.find(c).is_some()));
        assert_eq!(font.glyph('漢').code, font.glyph('□').code, "없는 글자는 네모");
    }

    #[test]
    fn bits_are_read_in_the_right_order() {
        let shape = picture('ㅣ');
        let column = shape[0].find('#').unwrap();
        assert!(
            shape.iter().all(|row| row.matches('#').count() == 1 && row.find('#') == Some(column))
        );
        assert_ne!(picture('도'), picture('토'));
    }

    #[test]
    fn wrapping_breaks_between_words_and_keeps_every_letter() {
        let font = Font::galmuri();
        let text = "광장 너머 언덕에서 폭포 소리가 들려.\n둘째 줄";
        let lines = font.wrap(text, 100);
        assert!(lines.iter().all(|l| font.width(l.text.trim_end()) <= 100), "{lines:?}");
        assert_eq!(lines.last().unwrap().text, "둘째 줄");
        assert!(lines[0].text.ends_with(' '), "낱말 사이에서 끊음: {lines:?}");
        for line in &lines {
            let original: String =
                text.chars().skip(line.start).take(line.text.chars().count()).collect();
            assert_eq!(original, line.text, "시작 위치가 원문과 맞음");
        }
    }

    #[test]
    fn a_word_longer_than_the_box_still_fits() {
        let font = Font::galmuri();
        let lines = font.wrap("가나다라마바사아자차카타파하", 40);
        assert!(lines.len() > 3 && lines.iter().all(|l| font.width(&l.text) <= 40), "{lines:?}");
    }
}
