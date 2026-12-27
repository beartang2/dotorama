use dotorama_sim::STEP;

/// 들쭉날쭉한 실제 시간을 고정 스텝으로 바꿉니다.
#[derive(Debug, Default)]
pub struct Clock {
    leftover: f32,
}

impl Clock {
    /// 한 번에 처리할 최대 스텝. 창을 끌거나 잠깐 멈춘 뒤 몰아서 계산하지 않게 합니다.
    const MAX_STEPS: u32 = 6;

    /// 지난 시간(초)만큼 진행해야 할 스텝 수
    pub fn advance(&mut self, seconds: f32) -> u32 {
        self.leftover += seconds.max(0.0);
        let steps = (self.leftover / STEP) as u32;
        if steps > Self::MAX_STEPS {
            self.leftover = 0.0;
            return Self::MAX_STEPS;
        }
        self.leftover -= steps as f32 * STEP;
        steps
    }

    /// 마지막 두 스텝 사이에서 화면이 있어야 할 위치 0~1
    pub fn alpha(&self) -> f32 {
        (self.leftover / STEP).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_match_elapsed_time() {
        let mut clock = Clock::default();
        let total: u32 = (0..144).map(|_| clock.advance(1.0 / 144.0)).sum();
        assert!((59..=60).contains(&total), "{total}");
    }

    #[test]
    fn long_pause_does_not_pile_up() {
        let mut clock = Clock::default();
        assert_eq!(clock.advance(10.0), Clock::MAX_STEPS);
        assert_eq!(clock.advance(0.0), 0);
    }
}
