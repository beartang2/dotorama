//! 에셋 불러오기: PNG와 JSON을 읽어 그래픽 카드에 올릴 수 있는 픽셀로 만듭니다.
//!
//! 그래픽 카드를 직접 다루지는 않습니다. 결과는 모두 평범한 [`Image`]입니다.

mod image;
mod normals;

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use dotorama_scene::{SheetDef, Tileset};

pub use image::Image;

/// 불러온 스프라이트 시트
pub struct Sheet {
    pub def: SheetDef,
    pub color: Image,
    /// RGB = 노멀, A = 스스로 빛나는 정도
    pub normal_glow: Image,
}

impl Sheet {
    pub fn load(path: &Path) -> Result<Self> {
        let def: SheetDef = read_json(path)?;
        let color = Image::load(&path.with_file_name(&def.image))?;
        Self::build(def, color, path).with_context(|| path.display().to_string())
    }

    fn build(def: SheetDef, color: Image, path: &Path) -> Result<Self> {
        let [fw, fh] = def.frame;
        ensure!(fw > 0 && fh > 0, "frame 크기는 1 이상이어야 합니다");
        ensure!(
            color.width.is_multiple_of(fw) && color.height.is_multiple_of(fh),
            "이미지 {}×{}가 프레임 {fw}×{fh}로 나누어떨어지지 않습니다",
            color.width,
            color.height
        );
        let count = (color.width / fw) * (color.height / fh);
        for (name, anim) in &def.anims {
            ensure!(!anim.frames.is_empty(), "애니메이션 `{name}`에 프레임이 없습니다");
            if let Some(bad) = anim.frames.iter().find(|f| **f >= count) {
                anyhow::bail!("애니메이션 `{name}`의 프레임 {bad}이 없습니다 (전체 {count}장)");
            }
        }
        let hand_painted = path.with_file_name(def.image.replace(".png", "_n.png"));
        let mut normal_glow = if hand_painted.exists() {
            let image = Image::load(&hand_painted)?;
            ensure!(
                (image.width, image.height) == (color.width, color.height),
                "{}의 크기가 원본과 다릅니다",
                hand_painted.display()
            );
            image
        } else {
            normals::bevel(&color, def.frame)
        };
        let normals = normal_glow.pixels.as_chunks_mut::<4>().0.iter_mut();
        for (normal, pixel) in normals.zip(color.pixels.as_chunks::<4>().0) {
            let glows = pixel[3] > 0 && def.glow.iter().any(|c| c.0 == pixel[..3]);
            normal[3] = if glows { 255 } else { 0 };
        }
        Ok(Self { def, color: color.with_bleed(), normal_glow })
    }

    /// 프레임 번호의 텍스처 좌표 [u0, v0, u1, v1]
    pub fn frame_uv(&self, frame: u32) -> [f32; 4] {
        let [fw, fh] = self.def.frame;
        let columns = self.color.width / fw;
        let (x, y) = ((frame % columns) * fw, (frame / columns) * fh);
        let (w, h) = (self.color.width as f32, self.color.height as f32);
        [x as f32 / w, y as f32 / h, (x + fw) as f32 / w, (y + fh) as f32 / h]
    }

    /// 화면에 세울 크기(칸)
    pub fn size_units(&self) -> [f32; 2] {
        self.def.frame.map(|px| px as f32 / self.def.pixels_per_unit)
    }
}

/// 불러온 타일셋. 타일마다 한 장씩 잘라 두어 옆 타일 색이 새지 않습니다.
pub struct Tiles {
    pub def: Tileset,
    /// 타일은 항상 불투명하므로, 알파를 빛나는 정도로 씁니다. 0이면 빛나고 255면 보통입니다.
    pub layers: Vec<Image>,
}

impl Tiles {
    pub fn load(path: &Path) -> Result<Self> {
        let def: Tileset = read_json(path)?;
        let image = Image::load(&path.with_file_name(&def.image))?;
        Self::build(def, &image).with_context(|| path.display().to_string())
    }

    fn build(def: Tileset, image: &Image) -> Result<Self> {
        let size = def.tile_size;
        ensure!(size > 0, "tile_size는 1 이상이어야 합니다");
        ensure!(
            image.width.is_multiple_of(size) && image.height.is_multiple_of(size),
            "타일 이미지 {}×{}가 {size}로 나누어떨어지지 않습니다",
            image.width,
            image.height
        );
        let layers: Vec<_> = (0..image.height / size)
            .flat_map(|row| (0..image.width / size).map(move |col| (col, row)))
            .map(|(col, row)| {
                let mut tile = image.crop(col * size, row * size, size, size);
                for pixel in tile.pixels.as_chunks_mut::<4>().0 {
                    let glows = def.glow.iter().any(|c| c.0 == pixel[..3]);
                    pixel[3] = if glows { 0 } else { 255 };
                }
                tile
            })
            .collect();
        for (name, tile) in &def.tiles {
            ensure!(
                !tile.top.is_empty() && !tile.side.is_empty(),
                "타일 `{name}`에 top 또는 side가 비어 있습니다"
            );
            let all = tile.top.iter().chain(&tile.side).chain(tile.side_top.iter().flatten());
            for index in all {
                ensure!(
                    (*index as usize) < layers.len(),
                    "타일 `{name}`의 번호 {index}가 없습니다 (전체 {}장)",
                    layers.len()
                );
            }
        }
        Ok(Self { def, layers })
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("{}을(를) 읽을 수 없습니다", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("{} 형식 오류", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(json: serde_json::Value) -> SheetDef {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn sheet_checks_frames_and_marks_glow() {
        let mut image = Image::new(8, 4);
        image.set(5, 1, [255, 224, 128, 255]);
        let sheet = def(serde_json::json!({
            "image": "x.png", "frame": [4, 4], "pixels_per_unit": 4.0, "glow": ["#ffe080"],
            "anims": {"idle": {"frames": [0, 1]}}
        }));
        let built = Sheet::build(sheet.clone(), image, Path::new("없음/x.json")).unwrap();
        assert_eq!(built.frame_uv(1), [0.5, 0.0, 1.0, 1.0]);
        assert_eq!(built.size_units(), [1.0, 1.0]);
        assert_eq!(built.normal_glow.get(5, 1)[3], 255);
        assert_eq!(built.normal_glow.get(4, 1)[3], 0);

        let mut broken = sheet;
        broken.anims.get_mut("idle").unwrap().frames.push(2);
        let err = Sheet::build(broken, Image::new(8, 4), Path::new("없음/x.json")).err().unwrap();
        assert!(err.to_string().contains("전체 2장"));
    }

    #[test]
    fn tiles_are_cut_in_reading_order() {
        let mut image = Image::new(4, 4);
        image.set(2, 0, [9, 9, 9, 255]);
        image.set(0, 2, [7, 7, 7, 255]);
        let def = serde_json::from_value(serde_json::json!({
            "image": "t.png", "tile_size": 2, "glow": ["#070707"],
            "tiles": {"a": {"top": [1], "side": [2]}}
        }))
        .unwrap();
        let tiles = Tiles::build(def, &image).unwrap();
        assert_eq!(tiles.layers.len(), 4);
        assert_eq!(tiles.layers[1].get(0, 0), [9, 9, 9, 255]);
        assert_eq!(tiles.layers[2].get(0, 0), [7, 7, 7, 0], "빛나는 색");
    }
}
