use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use dotorama_engine::sim::Input;
use winit::event::{ElementState, TouchPhase, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

use crate::gamepad::Pad;

/// 손가락을 이만큼(포인트) 끌면 최고 속도로 걷습니다.
const STICK: f32 = 44.0;
/// 이보다 더 끌면 달립니다.
const RUN_AT: f32 = 1.9;
/// 이보다 짧고 거의 움직이지 않은 터치는 행동 버튼입니다.
const TAP: Duration = Duration::from_millis(250);

/// 키보드, 터치, 게임패드를 [`Input`]으로 바꿉니다.
///
/// 터치는 화면 아무 곳이나 누르고 끌면 그 자리가 조이스틱이 됩니다.
#[derive(Default)]
pub struct Controls {
    held: BTreeSet<KeyCode>,
    stick: Option<Stick>,
    pad: Pad,
    /// 다른 창을 쓰는 중. 게임패드는 창과 상관없이 신호가 오므로 직접 걸러야 합니다.
    away: bool,
    action: bool,
    fingers: u32,
    /// 성능 표시를 켰는지. F3 또는 세 손가락 터치로 바꿉니다.
    pub stats: bool,
    /// M으로 소리를 끄고 켭니다.
    pub muted: bool,
}

struct Stick {
    finger: u64,
    origin: [f32; 2],
    offset: [f32; 2],
    since: Instant,
}

impl Controls {
    pub fn handle(&mut self, event: &WindowEvent, scale: f32) {
        match event {
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(key) = event.physical_key else { return };
                match event.state {
                    ElementState::Pressed => {
                        let action = matches!(key, KeyCode::Space | KeyCode::Enter | KeyCode::KeyE);
                        self.action |= action && !event.repeat;
                        self.stats ^= key == KeyCode::F3 && !event.repeat;
                        self.muted ^= key == KeyCode::KeyM && !event.repeat;
                        self.held.insert(key);
                    }
                    ElementState::Released => {
                        self.held.remove(&key);
                    }
                }
            }
            WindowEvent::Focused(true) => self.away = false,
            // 창을 벗어난 사이에 뗀 키는 알 수 없으므로 모두 놓은 것으로 봅니다.
            WindowEvent::Focused(false) => {
                self.away = true;
                self.held.clear();
                self.stick = None;
                self.fingers = 0;
            }
            WindowEvent::Touch(touch) => {
                let at = [touch.location.x as f32 / scale, touch.location.y as f32 / scale];
                self.touch(touch.phase, touch.id, at);
            }
            _ => {}
        }
    }

    pub fn gamepad(&mut self, pad: Pad) {
        let pad = if self.away { Pad::default() } else { pad };
        self.action |= pad.action;
        self.pad = pad;
    }

    fn touch(&mut self, phase: TouchPhase, finger: u64, at: [f32; 2]) {
        match phase {
            TouchPhase::Started => {
                self.fingers += 1;
                self.stats ^= self.fingers == 3;
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.fingers = self.fingers.saturating_sub(1);
            }
            TouchPhase::Moved => {}
        }
        match phase {
            TouchPhase::Started if self.stick.is_none() => {
                let since = Instant::now();
                self.stick = Some(Stick { finger, origin: at, offset: [0.0; 2], since });
            }
            // 걷는 중에 다른 손가락으로 누르면 행동입니다.
            TouchPhase::Started => self.action = true,
            TouchPhase::Moved => {
                if let Some(stick) = self.stick.as_mut().filter(|s| s.finger == finger) {
                    stick.offset = [0, 1].map(|i| (at[i] - stick.origin[i]) / STICK);
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if let Some(stick) = self.stick.take_if(|s| s.finger == finger) {
                    let still = stick.offset.iter().all(|v| v.abs() < 0.25);
                    self.action |=
                        phase == TouchPhase::Ended && still && stick.since.elapsed() < TAP;
                }
            }
        }
    }

    /// 한 스텝의 입력. 행동은 한 번만 전달하고 비웁니다.
    pub fn step(&mut self) -> Input {
        let any =
            |keys: &[KeyCode]| f32::from(u8::from(keys.iter().any(|k| self.held.contains(k))));
        let mut x =
            any(&[KeyCode::ArrowRight, KeyCode::KeyD]) - any(&[KeyCode::ArrowLeft, KeyCode::KeyA]);
        let mut z =
            any(&[KeyCode::ArrowDown, KeyCode::KeyS]) - any(&[KeyCode::ArrowUp, KeyCode::KeyW]);
        let mut run = any(&[KeyCode::ShiftLeft, KeyCode::ShiftRight]) > 0.0;
        if let Some(stick) = &self.stick {
            let length = stick.offset[0].hypot(stick.offset[1]);
            // 손끝의 작은 떨림은 무시합니다.
            if length > 0.25 {
                [x, z] = stick.offset;
                run = length > RUN_AT;
            }
        }
        if self.pad.direction != [0.0, 0.0] {
            [x, z] = self.pad.direction;
        }
        run |= self.pad.run;
        Input { direction: [x, z].into(), run, action: std::mem::take(&mut self.action) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_a_finger_moves_and_running_needs_a_longer_drag() {
        let mut controls = Controls::default();
        controls.touch(TouchPhase::Started, 1, [100.0, 100.0]);
        assert_eq!(controls.step(), Input::default());
        controls.touch(TouchPhase::Moved, 1, [100.0 + STICK, 100.0]);
        let walk = controls.step();
        assert_eq!((walk.direction.x, walk.run), (1.0, false));
        controls.touch(TouchPhase::Moved, 1, [100.0 + STICK * 2.0, 100.0]);
        assert!(controls.step().run);
        controls.touch(TouchPhase::Ended, 1, [0.0, 0.0]);
        assert_eq!(controls.step(), Input::default());
    }

    #[test]
    fn gamepad_joins_the_keyboard() {
        let mut controls = Controls::default();
        controls.gamepad(Pad { direction: [0.5, 0.0], run: true, action: true });
        controls.gamepad(Pad { direction: [0.5, 0.0], run: true, action: false });
        let input = controls.step();
        assert_eq!((input.direction.x, input.run, input.action), (0.5, true, true));
        assert!(!controls.step().action, "한 번만");
        controls.gamepad(Pad::default());
        controls.held.insert(KeyCode::KeyD);
        assert_eq!(controls.step().direction.x, 1.0);
    }

    #[test]
    fn three_fingers_toggle_the_stats() {
        let mut controls = Controls::default();
        for finger in 0..3 {
            assert!(!controls.stats);
            controls.touch(TouchPhase::Started, finger, [0.0, 0.0]);
        }
        assert!(controls.stats);
    }

    #[test]
    fn tap_is_one_action() {
        let mut controls = Controls::default();
        controls.touch(TouchPhase::Started, 7, [10.0, 10.0]);
        controls.touch(TouchPhase::Ended, 7, [10.0, 10.0]);
        assert!(controls.step().action);
        assert!(!controls.step().action, "한 번만");
    }
}
