//! 게임패드. 꽂거나 연결하면 바로 쓸 수 있고, 여러 개면 마지막으로 만진 것을 따릅니다.

/// 이번 프레임의 게임패드 상태
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    /// 오른쪽이 +x, 화면 아래가 +z
    pub direction: [f32; 2],
    pub run: bool,
    /// 앞 프레임 이후 행동 버튼을 새로 눌렀는지
    pub action: bool,
    /// 앞 프레임 이후 메뉴 버튼을 새로 눌렀는지
    pub menu: bool,
}

#[cfg(not(target_os = "ios"))]
pub use real::Gamepad;

/// 쓰는 라이브러리(gilrs)가 iOS를 지원하지 않아 아이폰에서는 터치만 씁니다.
#[cfg(target_os = "ios")]
#[derive(Default)]
pub struct Gamepad;

#[cfg(target_os = "ios")]
impl Gamepad {
    pub fn poll(&mut self) -> Pad {
        Pad::default()
    }
}

#[cfg(not(target_os = "ios"))]
mod real {
    use gilrs::{Axis, Button, EventType, GamepadId, Gilrs};

    use super::{Pad, blend};

    pub struct Gamepad {
        gilrs: Option<Gilrs>,
        active: Option<GamepadId>,
    }

    impl Default for Gamepad {
        fn default() -> Self {
            let gilrs =
                Gilrs::new().inspect_err(|e| log::warn!("게임패드를 쓸 수 없습니다: {e}")).ok();
            Self { gilrs, active: None }
        }
    }

    impl Gamepad {
        pub fn poll(&mut self) -> Pad {
            let Some(gilrs) = &mut self.gilrs else { return Pad::default() };
            let (mut action, mut menu) = (false, false);
            while let Some(event) = gilrs.next_event() {
                match event.event {
                    EventType::Connected => {
                        log::info!("게임패드 연결: {}", gilrs.gamepad(event.id).name());
                    }
                    EventType::ButtonPressed(button, _) => {
                        self.active = Some(event.id);
                        action |= button == Button::South;
                        menu |= button == Button::Start;
                    }
                    EventType::AxisChanged(_, value, _) if value.abs() > 0.5 => {
                        self.active = Some(event.id);
                    }
                    _ => {}
                }
            }
            let Some(pad) = self.active.and_then(|id| gilrs.connected_gamepad(id)) else {
                return Pad::default();
            };
            let pressed = |button| f32::from(u8::from(pad.is_pressed(button)));
            let cross = [
                pressed(Button::DPadRight) - pressed(Button::DPadLeft),
                pressed(Button::DPadDown) - pressed(Button::DPadUp),
            ];
            // 스틱은 위가 +이고 화면은 아래가 +입니다.
            let stick = [pad.value(Axis::LeftStickX), -pad.value(Axis::LeftStickY)];
            let run = [Button::West, Button::East, Button::RightTrigger, Button::RightTrigger2];
            Pad {
                direction: blend(stick, cross),
                run: run.into_iter().any(|b| pad.is_pressed(b)),
                action,
                menu,
            }
        }
    }
}

/// 십자키를 누르면 십자키를, 아니면 스틱을 씁니다. 가만히 둔 스틱이 조금 기울어 있어도 걷지 않게 합니다.
#[cfg_attr(target_os = "ios", allow(dead_code))]
fn blend(stick: [f32; 2], cross: [f32; 2]) -> [f32; 2] {
    const DEAD: f32 = 0.22;
    if cross != [0.0, 0.0] {
        return cross;
    }
    let length = stick[0].hypot(stick[1]);
    if length < DEAD {
        return [0.0, 0.0];
    }
    // 경계에서 속도가 튀지 않게 0부터 다시 늘립니다.
    let scale = ((length - DEAD) / (1.0 - DEAD)).min(1.0) / length;
    stick.map(|v| v * scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drift_is_ignored_and_the_cross_wins() {
        assert_eq!(blend([0.15, -0.1], [0.0, 0.0]), [0.0, 0.0]);
        let edge = blend([0.23, 0.0], [0.0, 0.0])[0];
        assert!((0.0..0.03).contains(&edge), "{edge}");
        assert!((blend([1.0, 0.0], [0.0, 0.0])[0] - 1.0).abs() < 1e-6);
        assert_eq!(blend([0.9, 0.0], [0.0, -1.0]), [0.0, -1.0]);
    }
}
