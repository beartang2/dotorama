use std::collections::VecDeque;

use dotorama_render::Gpu;

/// 최근 프레임 시간으로 성능을 잽니다.
#[derive(Debug, Default)]
pub struct Meter {
    frames: VecDeque<f32>,
}

impl Meter {
    /// 약 2초 (60Hz 기준)
    const WINDOW: usize = 120;

    /// 앞 프레임부터 지금까지 걸린 시간(초)을 기록합니다.
    pub fn tick(&mut self, seconds: f32) {
        self.frames.push_back(seconds);
        if self.frames.len() > Self::WINDOW {
            self.frames.pop_front();
        }
    }

    /// (평균 초당 프레임, 가장 느린 프레임의 밀리초)
    pub fn read(&self) -> (f32, f32) {
        let total: f32 = self.frames.iter().sum();
        let worst = self.frames.iter().copied().fold(0.0, f32::max);
        let fps = if total > 0.0 { self.frames.len() as f32 / total } else { 0.0 };
        (fps, worst * 1000.0)
    }

    /// 화면에 띄울 글
    pub fn lines(&self, gpu: &Gpu, screen: [u32; 2], internal: [u32; 2]) -> Vec<String> {
        let (fps, worst) = self.read();
        let percent = internal[1] * 100 / screen[1].max(1);
        vec![
            format!("{fps:.0} FPS  가장 느린 프레임 {worst:.1}ms"),
            format!(
                "화면 {}×{}  내부 {}×{} ({percent}%)",
                screen[0], screen[1], internal[0], internal[1]
            ),
            gpu.describe(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn average_and_worst_frame() {
        let mut meter = Meter::default();
        assert_eq!(meter.read(), (0.0, 0.0));
        for i in 0..200 {
            meter.tick(if i == 199 { 0.05 } else { 0.01 });
        }
        let (fps, worst) = meter.read();
        assert!((95.0..100.0).contains(&fps), "{fps}");
        assert!((worst - 50.0).abs() < 0.01);
    }
}
