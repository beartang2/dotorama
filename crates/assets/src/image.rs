use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

use anyhow::{Context, Result, bail};

/// 8비트 RGBA 이미지. 투명도는 색에 미리 곱하지 않습니다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Image {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, pixels: vec![0; (width * height * 4) as usize] }
    }

    pub fn load(path: &Path) -> Result<Self> {
        let file =
            File::open(path).with_context(|| format!("{}을(를) 열 수 없습니다", path.display()))?;
        Self::decode(BufReader::new(file)).with_context(|| path.display().to_string())
    }

    fn decode(reader: impl std::io::BufRead + std::io::Seek) -> Result<Self> {
        let mut decoder = png::Decoder::new(reader);
        decoder.set_transformations(png::Transformations::ALPHA | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info()?;
        let size = reader.output_buffer_size().context("이미지가 너무 큽니다")?;
        let mut buffer = vec![0; size];
        let info = reader.next_frame(&mut buffer)?;
        buffer.truncate(info.buffer_size());
        let pixels = match info.color_type {
            png::ColorType::Rgba => buffer,
            png::ColorType::GrayscaleAlpha => {
                buffer.as_chunks::<2>().0.iter().flat_map(|[v, a]| [*v, *v, *v, *a]).collect()
            }
            other => bail!("지원하지 않는 PNG 색 형식입니다: {other:?}"),
        };
        Ok(Self { width: info.width, height: info.height, pixels })
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file =
            File::create(path).with_context(|| format!("{}에 쓸 수 없습니다", path.display()))?;
        self.encode(BufWriter::new(file))
    }

    pub fn to_png(&self) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        self.encode(&mut out)?;
        Ok(out)
    }

    fn encode(&self, writer: impl Write) -> Result<()> {
        let mut encoder = png::Encoder::new(writer, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&self.pixels)?;
        Ok(())
    }

    pub fn get(&self, x: u32, y: u32) -> [u8; 4] {
        let i = self.index(x, y);
        self.pixels[i..i + 4].try_into().expect("픽셀은 4바이트입니다")
    }

    pub fn set(&mut self, x: u32, y: u32, pixel: [u8; 4]) {
        let i = self.index(x, y);
        self.pixels[i..i + 4].copy_from_slice(&pixel);
    }

    fn index(&self, x: u32, y: u32) -> usize {
        assert!(x < self.width && y < self.height, "({x}, {y})는 이미지 밖입니다");
        ((y * self.width + x) * 4) as usize
    }

    /// 투명한 픽셀에 이웃한 불투명 픽셀의 색을 칠합니다. 투명도는 그대로입니다.
    ///
    /// 도트 경계를 섞을 때 투명 픽셀의 검은색이 끼어들어 테두리가 어두워지는 것을 막습니다.
    pub fn with_bleed(&self) -> Self {
        let mut out = self.clone();
        for y in 0..self.height {
            for x in 0..self.width {
                if self.get(x, y)[3] > 0 {
                    continue;
                }
                let (mut sum, mut count) = ([0u32; 3], 0);
                for ny in y.saturating_sub(1)..=(y + 1).min(self.height - 1) {
                    for nx in x.saturating_sub(1)..=(x + 1).min(self.width - 1) {
                        let [r, g, b, a] = self.get(nx, ny);
                        if a > 0 {
                            sum = [
                                sum[0] + u32::from(r),
                                sum[1] + u32::from(g),
                                sum[2] + u32::from(b),
                            ];
                            count += 1;
                        }
                    }
                }
                if count > 0 {
                    let [r, g, b] = sum.map(|v| (v / count) as u8);
                    out.set(x, y, [r, g, b, 0]);
                }
            }
        }
        out
    }

    pub fn crop(&self, x: u32, y: u32, width: u32, height: u32) -> Self {
        let mut out = Self::new(width, height);
        for row in 0..height {
            for col in 0..width {
                out.set(col, row, self.get(x + col, y + row));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_round_trip() {
        let mut image = Image::new(3, 2);
        image.set(2, 1, [10, 20, 30, 128]);
        let png = image.to_png().unwrap();
        assert_eq!(Image::decode(std::io::Cursor::new(png)).unwrap(), image);
    }
}
