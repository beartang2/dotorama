/// 되돌릴 수 있는 변경의 최대 수
const LIMIT: usize = 100;

/// 되돌리기와 다시 하기. 변경마다 바뀌기 전 상태를 통째로 기억합니다.
///
/// 씬은 수십 KB라 통째로 두어도 가볍고, Claude나 편집기가 바꾼 것도 똑같이 되돌릴 수 있습니다.
#[derive(Debug)]
pub struct History<T> {
    past: Vec<Step<T>>,
    future: Vec<Step<T>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step<T> {
    /// 사람이 읽을 설명. 예: "lamp_path 수정"
    pub label: String,
    pub state: T,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Undo,
    Redo,
}

impl<T> Default for History<T> {
    fn default() -> Self {
        Self { past: Vec::new(), future: Vec::new() }
    }
}

impl<T: Clone> History<T> {
    /// 새 변경을 적습니다. 되돌렸던 것은 더 이상 다시 할 수 없습니다.
    pub fn record(&mut self, label: String, before: T) {
        self.future.clear();
        self.past.push(Step { label, state: before });
        if self.past.len() > LIMIT {
            self.past.remove(0);
        }
    }

    /// 다음에 갈 상태
    pub fn peek(&self, direction: Direction) -> Option<&Step<T>> {
        match direction {
            Direction::Undo => self.past.last(),
            Direction::Redo => self.future.last(),
        }
    }

    /// `peek`으로 본 상태로 옮겨 간 뒤 부릅니다. `current`는 옮기기 전 상태입니다.
    pub fn travel(&mut self, direction: Direction, current: T) {
        let (from, to) = match direction {
            Direction::Undo => (&mut self.past, &mut self.future),
            Direction::Redo => (&mut self.future, &mut self.past),
        };
        if let Some(step) = from.pop() {
            to.push(Step { label: step.label, state: current });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(history: &mut History<i32>, now: &mut i32, direction: Direction) -> Option<String> {
        let step = history.peek(direction)?.clone();
        history.travel(direction, *now);
        *now = step.state;
        Some(step.label)
    }

    #[test]
    fn back_and_forth() {
        let (mut history, mut now) = (History::default(), 0);
        for next in 1..=3 {
            history.record(format!("{next}로"), now);
            now = next;
        }
        assert_eq!(go(&mut history, &mut now, Direction::Undo).unwrap(), "3로");
        go(&mut history, &mut now, Direction::Undo);
        assert_eq!(now, 1);
        assert_eq!(go(&mut history, &mut now, Direction::Redo).unwrap(), "2로");
        assert_eq!(now, 2);

        history.record("9로".into(), now);
        now = 9;
        assert_eq!(
            go(&mut history, &mut now, Direction::Redo),
            None,
            "새로 바꾸면 다시 하기는 사라짐"
        );
        go(&mut history, &mut now, Direction::Undo);
        assert_eq!(now, 2);
    }

    #[test]
    fn oldest_steps_are_forgotten() {
        let mut history = History::default();
        (0..LIMIT as i32 + 5).for_each(|i| history.record(String::new(), i));
        assert_eq!(history.past.len(), LIMIT);
        assert_eq!(history.past[0].state, 5);
    }
}
