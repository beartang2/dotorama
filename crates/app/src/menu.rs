//! 일시정지 메뉴. 열려 있는 동안 게임은 멈춥니다.

use dotorama_engine::sim::Input;
use dotorama_engine::ui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    ToggleSound,
    Restart,
    Quit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Closed,
    Main,
    /// 되돌릴 수 없는 일이라 한 번 더 묻습니다.
    ConfirmRestart,
}

#[derive(Default)]
pub struct Menu {
    page: Page,
    cursor: usize,
    tilted: bool,
}

/// iOS 앱은 스스로 끄지 않습니다. 홈으로 나가는 것은 사용자가 합니다.
const CAN_QUIT: bool = cfg!(not(target_os = "ios"));

impl Menu {
    pub fn is_open(&self) -> bool {
        self.page != Page::Closed
    }

    pub fn toggle(&mut self) {
        self.go(if self.is_open() { Page::Closed } else { Page::Main });
    }

    fn go(&mut self, page: Page) {
        *self = Self { page, cursor: 0, tilted: true };
    }

    pub fn show(&self, muted: bool) -> Option<ui::Menu<'static>> {
        let (title, items) = match self.page {
            Page::Closed => return None,
            Page::Main => {
                let sound = if muted { "소리 켜기" } else { "소리 끄기" };
                let mut items = vec!["계속하기", sound, "처음부터 다시"];
                items.extend(CAN_QUIT.then_some("저장하고 끝내기"));
                ("잠깐 멈춤", items)
            }
            Page::ConfirmRestart => {
                ("지금까지 한 것이 지워집니다", vec!["그만두기", "지우고 처음부터"])
            }
        };
        Some(ui::Menu { title, items, cursor: self.cursor })
    }

    /// 키보드와 게임패드로 고르기
    pub fn steer(&mut self, input: Input) -> Option<Command> {
        let count = self.show(false)?.items.len();
        let tilted = input.direction.y.abs() > 0.5;
        if tilted && !self.tilted {
            let step = if input.direction.y > 0.0 { 1 } else { count - 1 };
            self.cursor = (self.cursor + step) % count;
        }
        self.tilted = tilted;
        if input.action { self.choose(self.cursor) } else { None }
    }

    pub fn choose(&mut self, item: usize) -> Option<Command> {
        match (self.page, item) {
            (Page::Main, 1) => {
                self.cursor = 1;
                return Some(Command::ToggleSound);
            }
            (Page::Main, 2) => self.go(Page::ConfirmRestart),
            (Page::Main, 3) => return Some(Command::Quit),
            (Page::ConfirmRestart, 0) => self.go(Page::Main),
            (Page::ConfirmRestart, 1) => {
                self.go(Page::Closed);
                return Some(Command::Restart);
            }
            _ => self.go(Page::Closed),
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tilt(menu: &mut Menu, y: f32) {
        menu.steer(Input { direction: [0.0, y].into(), ..Default::default() });
        menu.steer(Input::default());
    }

    fn press(menu: &mut Menu) -> Option<Command> {
        menu.steer(Input { action: true, ..Default::default() })
    }

    #[test]
    fn restart_asks_first_and_defaults_to_keeping() {
        let mut menu = Menu::default();
        assert_eq!(press(&mut menu), None, "닫혀 있으면 아무 일도 없음");
        menu.toggle();
        menu.steer(Input::default());
        tilt(&mut menu, 1.0);
        tilt(&mut menu, 1.0);
        assert_eq!(press(&mut menu), None);
        assert_eq!(press(&mut menu), None, "처음 고른 것은 그만두기");
        assert!(menu.is_open());
        menu.choose(2);
        menu.steer(Input::default());
        tilt(&mut menu, 1.0);
        assert_eq!(press(&mut menu), Some(Command::Restart));
        assert!(!menu.is_open());
    }

    #[test]
    fn cursor_wraps_around() {
        let mut menu = Menu::default();
        menu.toggle();
        menu.steer(Input::default());
        tilt(&mut menu, -1.0);
        let shown = menu.show(false).unwrap();
        assert_eq!(shown.cursor, shown.items.len() - 1);
    }
}
