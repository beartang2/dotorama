use glam::Vec3;

use crate::STEP;

/// 따라가는 데 걸리는 대략적인 시간(초)
const SMOOTH: f32 = 0.22;

/// 목표를 부드럽게 따라가는 카메라 초점 (임계 감쇠 스프링)
#[derive(Clone, Copy, Debug, Default)]
pub struct CameraRig {
    now: Vec3,
    prev: Vec3,
    velocity: Vec3,
}

impl CameraRig {
    pub fn at(point: Vec3) -> Self {
        Self { now: point, prev: point, velocity: Vec3::ZERO }
    }

    pub fn focus(&self, alpha: f32) -> Vec3 {
        self.prev.lerp(self.now, alpha)
    }

    pub(crate) fn follow(&mut self, goal: Vec3) {
        self.prev = self.now;
        let omega = 2.0 / SMOOTH;
        let decay = (-omega * STEP).exp();
        let offset = self.now - goal;
        let pull = (self.velocity + omega * offset) * STEP;
        self.velocity = (self.velocity - omega * pull) * decay;
        self.now = goal + (offset + pull) * decay;
    }
}
