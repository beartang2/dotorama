//! 외곽선 거리 기반 베벨 노멀맵.
//!
//! 색에서 모양을 추측하면 이미 그려 넣은 명암을 홈으로 오해합니다 (docs/RESEARCH.md).
//! 그래서 실루엣 가장자리만 둥글게 하고 안쪽은 정면을 보게 둡니다.

use crate::Image;

/// 이 거리(픽셀)보다 안쪽은 평평합니다.
const BEVEL_WIDTH: f32 = 4.0;
/// 가장자리에서 옆을 보는 정도. 1이면 완전히 옆면
const BEVEL_STRENGTH: f32 = 0.75;

/// 프레임마다 따로 계산해 옆 프레임의 외곽선이 섞이지 않게 합니다.
pub fn bevel(color: &Image, [fw, fh]: [u32; 2]) -> Image {
    let mut out = Image::new(color.width, color.height);
    for y0 in (0..color.height).step_by(fh as usize) {
        for x0 in (0..color.width).step_by(fw as usize) {
            bevel_frame(color, &mut out, x0, y0, fw, fh);
        }
    }
    out
}

fn bevel_frame(color: &Image, out: &mut Image, x0: u32, y0: u32, fw: u32, fh: u32) {
    let (w, h) = (fw as i32, fh as i32);
    let solid = |x: i32, y: i32| {
        x >= 0 && y >= 0 && x < w && y < h && color.get(x0 + x as u32, y0 + y as u32)[3] >= 128
    };
    let reach = BEVEL_WIDTH.ceil() as i32;
    // 가까운 바깥 픽셀까지의 거리. 베벨 폭이 작아 주변만 훑어도 충분합니다.
    let distance = |x: i32, y: i32| {
        let mut best = BEVEL_WIDTH;
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                if !solid(x + dx, y + dy) {
                    best = best.min(((dx * dx + dy * dy) as f32).sqrt());
                }
            }
        }
        best
    };
    let field: Vec<f32> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| if solid(x, y) { distance(x, y) } else { 0.0 })
        .collect();
    let at = |x: i32, y: i32| {
        if x < 0 || y < 0 || x >= w || y >= h { 0.0 } else { field[(y * w + x) as usize] }
    };
    for y in 0..h {
        for x in 0..w {
            // 이미지의 y는 아래로, 노멀의 y는 위로 커집니다.
            let gx = at(x - 1, y) - at(x + 1, y);
            let gy = at(x, y + 1) - at(x, y - 1);
            let edge = 1.0 - (at(x, y) - 1.0).clamp(0.0, BEVEL_WIDTH - 1.0) / (BEVEL_WIDTH - 1.0);
            let length = (gx * gx + gy * gy).sqrt();
            let (nx, ny) = if length > 0.0 && solid(x, y) {
                let tilt = edge * BEVEL_STRENGTH / length;
                (gx * tilt, gy * tilt)
            } else {
                (0.0, 0.0)
            };
            let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
            let encode = |v: f32| ((v * 0.5 + 0.5) * 255.0).round() as u8;
            out.set(x0 + x as u32, y0 + y as u32, [encode(nx), encode(ny), encode(nz), 255]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_face_outward_and_middle_faces_camera() {
        // 16×16 두 프레임. 첫 프레임에만 12×12 사각형
        let mut image = Image::new(32, 16);
        for y in 2..14 {
            for x in 2..14 {
                image.set(x, y, [200, 50, 50, 255]);
            }
        }
        let normal = bevel(&image, [16, 16]);
        let flat = [128, 128, 255, 255];
        assert_eq!(normal.get(8, 8), flat);
        assert_eq!(normal.get(24, 8), flat, "빈 프레임은 정면");
        assert!(normal.get(2, 8)[0] < 100, "왼쪽 가장자리는 왼쪽을 봅니다");
        assert!(normal.get(13, 8)[0] > 156, "오른쪽 가장자리는 오른쪽을 봅니다");
        assert!(normal.get(8, 2)[1] > 156, "위쪽 가장자리는 위를 봅니다");
    }
}
