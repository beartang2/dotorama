/// 화면이 아주 촘촘해도 내부 해상도는 이 높이까지만 씁니다. 도트 그래픽은 그 이상 차이가 안 납니다.
const MAX_HEIGHT: f32 = if cfg!(target_os = "ios") { 900.0 } else { 1440.0 };
/// 이보다 느린 프레임이 이어지면 해상도를 낮춥니다. 60Hz에서 한 프레임을 놓친 정도입니다.
const SLOW: f32 = 1.0 / 45.0;
const SAMPLES: u32 = 40;
const LOWEST: f32 = 0.5;

/// 느린 기기에서 내부 해상도를 단계적으로 낮춰 부드러움을 지킵니다.
#[derive(Debug)]
pub struct Quality {
    scale: f32,
    slow: u32,
    seen: u32,
}

impl Default for Quality {
    fn default() -> Self {
        Self { scale: 1.0, slow: 0, seen: 0 }
    }
}

impl Quality {
    pub fn internal_size(&mut self, screen: [u32; 2], frame_seconds: f32) -> [u32; 2] {
        // 창을 끌 때처럼 크게 멈춘 프레임은 성능과 관계없으므로 세지 않습니다.
        if frame_seconds < 0.25 {
            self.seen += 1;
            self.slow += u32::from(frame_seconds > SLOW);
        }
        if self.seen >= SAMPLES {
            if self.slow > SAMPLES / 2 && self.scale > LOWEST {
                self.scale = (self.scale * 0.85).max(LOWEST);
                log::info!(
                    "느린 프레임이 이어져 내부 해상도를 {:.0}%로 낮춥니다",
                    self.scale * 100.0
                );
            }
            (self.seen, self.slow) = (0, 0);
        }
        let cap = (MAX_HEIGHT / screen[1].min(screen[0]).max(1) as f32).min(1.0);
        screen.map(|v| ((v as f32 * cap * self.scale).round() as u32).max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slows_down_gradually_and_stops_at_the_floor() {
        let mut quality = Quality::default();
        assert_eq!(quality.internal_size([1280, 720], 0.016), [1280, 720]);
        for _ in 0..SAMPLES * 20 {
            quality.internal_size([1280, 720], 0.05);
        }
        assert_eq!(quality.internal_size([1280, 720], 0.05), [640, 360]);
    }

    #[test]
    fn one_long_pause_is_ignored() {
        let mut quality = Quality::default();
        for _ in 0..SAMPLES * 3 {
            quality.internal_size([800, 600], 1.0);
        }
        assert_eq!(quality.scale, 1.0);
    }
}
