//! 도트 그림 ↔ 글자. Claude가 픽셀을 눈으로 읽고 쓰는 방법입니다.

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use dotorama_engine::assets::Image;
use dotorama_engine::scene::Color;

const GLYPHS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
const MAX_SIDE: usize = 256;

/// 이미지를 글자 줄과 팔레트로 바꿉니다. 많이 쓰인 색부터 A, B, C 순서입니다.
pub fn to_rows(image: &Image) -> Result<(BTreeMap<char, Color>, Vec<String>)> {
    let mut counts: BTreeMap<[u8; 3], usize> = BTreeMap::new();
    for pixel in image.pixels.as_chunks::<4>().0.iter().filter(|p| p[3] >= 128) {
        *counts.entry([pixel[0], pixel[1], pixel[2]]).or_default() += 1;
    }
    ensure!(
        counts.len() <= GLYPHS.len(),
        "색이 {}가지라 글자로 나타낼 수 없습니다 (최대 {})",
        counts.len(),
        GLYPHS.len()
    );
    let mut colors: Vec<_> = counts.into_iter().collect();
    colors.sort_by_key(|(color, count)| (std::cmp::Reverse(*count), *color));
    let glyphs: BTreeMap<_, _> =
        colors.iter().map(|(color, _)| *color).zip(GLYPHS.chars()).collect();
    let rows = (0..image.height)
        .map(|y| {
            (0..image.width)
                .map(|x| match image.get(x, y) {
                    [r, g, b, a] if a >= 128 => glyphs[&[r, g, b]],
                    _ => '.',
                })
                .collect()
        })
        .collect();
    Ok((glyphs.into_iter().map(|(color, glyph)| (glyph, Color(color))).collect(), rows))
}

/// 프레임들을 가로로 이어 붙인 이미지와 한 프레임의 크기
pub fn from_frames(
    palette: &BTreeMap<char, Color>,
    frames: &[Vec<String>],
) -> Result<(Image, [u32; 2])> {
    let first = frames.first().context("프레임이 하나 이상 필요합니다")?;
    let height = first.len();
    let width = first.first().map_or(0, |row| row.chars().count());
    ensure!(
        (1..=MAX_SIDE).contains(&width) && (1..=MAX_SIDE).contains(&height),
        "프레임 크기는 한 변 1~{MAX_SIDE}이어야 합니다 (지금 {width}×{height})"
    );
    let mut image = Image::new((width * frames.len()) as u32, height as u32);
    for (i, rows) in frames.iter().enumerate() {
        ensure!(rows.len() == height, "프레임 {i}: {height}줄이어야 하는데 {}줄입니다", rows.len());
        for (y, row) in rows.iter().enumerate() {
            let count = row.chars().count();
            ensure!(
                count == width,
                "프레임 {i}의 {y}번째 줄: 너비가 {width}여야 하는데 {count}입니다"
            );
            for (x, glyph) in row.chars().enumerate() {
                if matches!(glyph, '.' | ' ') {
                    continue;
                }
                let Color([r, g, b]) = palette
                    .get(&glyph)
                    .with_context(|| format!("프레임 {i}: `{glyph}`가 palette에 없습니다"))?;
                image.set((i * width + x) as u32, y as u32, [*r, *g, *b, 255]);
            }
        }
    }
    Ok((image, [width as u32, height as u32]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uneven_rows_say_where() {
        let palette = BTreeMap::from([('a', Color::WHITE)]);
        let frames = vec![vec!["aa".into(), "a".into()]];
        let error = from_frames(&palette, &frames).unwrap_err().to_string();
        assert!(error.contains("1번째 줄"), "{error}");
    }
}
