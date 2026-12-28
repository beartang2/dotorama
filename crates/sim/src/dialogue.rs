//! 말 걸기와 대화 진행. 대화하는 동안 플레이어와 상대는 멈춰서 서로를 봅니다.

use std::collections::BTreeMap;

use dotorama_scene::{Choice, Mover, Scene, Talk};
use glam::Vec2;

use crate::{Event, Input, Motion, Position, STEP, World};

/// 1초에 나오는 글자 수
const PACE: f32 = 28.0;
/// 마침표와 쉼표 뒤에 쉬는 시간(글자 수로 환산)
const PAUSE: f32 = 7.0;
/// 대답을 옮기는 데 필요한 스틱 기울기
const TILT: f32 = 0.5;
/// 대답이 나온 직후 이 시간(초) 동안은 행동 버튼을 무시합니다.
/// 대사를 빨리 넘기던 손이 첫 대답을 골라 버리지 않게 합니다.
const CALM: f32 = 0.25;

/// 지금 열려 있는 대화
#[derive(Clone, Debug, PartialEq)]
pub struct Dialogue {
    /// 말하는 엔티티 (씬 순서)
    pub speaker: usize,
    lines: Vec<String>,
    line: usize,
    shown: usize,
    /// 다음 글자까지 남은 양. 문장 부호 뒤에서 늘어납니다.
    wait: f32,
    /// 마지막 대사 뒤에 고를 대답. 고르고 나면 비웁니다.
    choices: Vec<Choice>,
    cursor: usize,
    /// 대답이 화면에 나온 뒤 흐른 시간(초)
    offered: f32,
    /// 스틱을 기울인 채인지. 한 번 기울일 때 한 칸만 옮깁니다.
    tilted: bool,
    /// 끝나면 기억할 값
    set: BTreeMap<String, i32>,
    /// 끝나면 "만난 적 있음"으로 기억할지
    remember: bool,
}

impl Dialogue {
    /// 지금 대사 전체
    pub fn text(&self) -> &str {
        &self.lines[self.line]
    }

    /// 지금까지 나온 글자 수
    pub fn shown(&self) -> usize {
        self.shown
    }

    /// 대사가 끝까지 나와 다음으로 넘어갈 수 있는지
    pub fn finished(&self) -> bool {
        self.shown >= self.text().chars().count()
    }

    pub fn progress(&self) -> (usize, usize) {
        (self.line + 1, self.lines.len())
    }

    /// 대답을 고르는 중이면 (대답들, 지금 가리키는 번호)
    pub fn choosing(&self) -> Option<(&[Choice], usize)> {
        let last = self.line + 1 == self.lines.len();
        (last && self.finished() && !self.choices.is_empty())
            .then_some((self.choices.as_slice(), self.cursor))
    }

    /// 글자를 내보냅니다. 이번 스텝에 새 글자가 나왔으면 true
    fn reveal(&mut self) -> bool {
        self.wait -= PACE * STEP;
        if self.wait > 0.0 || self.finished() {
            return false;
        }
        let letter = self.text().chars().nth(self.shown).unwrap_or(' ');
        self.shown += 1;
        let stop = matches!(letter, '.' | ',' | '!' | '?' | '…' | '\n') && !self.finished();
        self.wait += if stop { PAUSE } else { 1.0 };
        !letter.is_whitespace()
    }

    /// 위아래로 대답을 옮깁니다. 끝에서 더 가면 반대쪽 끝으로 돌아갑니다. 옮겼으면 true
    fn aim(&mut self, vertical: f32) -> bool {
        let tilted = vertical.abs() > TILT;
        let moved = tilted && !self.tilted;
        self.tilted = tilted;
        if moved {
            let count = self.choices.len();
            let step = if vertical > 0.0 { 1 } else { count - 1 };
            self.cursor = (self.cursor + step) % count;
        }
        moved
    }

    fn pick(&mut self, answer: Option<usize>) -> bool {
        let Some(answer) = answer else { return false };
        let valid = self.choosing().is_some_and(|(choices, _)| answer < choices.len());
        if valid {
            self.cursor = answer;
        }
        valid
    }

    /// 행동 버튼. 대사가 나오는 중이면 끝까지 보여 주고, 다 나왔으면 넘어갑니다. 끝났으면 false
    fn press(&mut self) -> bool {
        if !self.finished() {
            self.shown = self.text().chars().count();
            return true;
        }
        if self.choosing().is_some() {
            let choice = std::mem::take(&mut self.choices).swap_remove(self.cursor);
            self.set.extend(choice.set);
            self.remember = !choice.ask_again;
            self.lines = choice.lines;
            self.line = 0;
        } else {
            self.line += 1;
        }
        (self.shown, self.wait) = (0, 1.0);
        self.line < self.lines.len()
    }
}

impl World {
    pub fn dialogue(&self) -> Option<&Dialogue> {
        self.dialogue.as_ref()
    }

    /// 지금 행동 버튼을 누르면 말을 걸게 될 엔티티 (씬 순서)
    pub fn talk_target(&self, scene: &Scene) -> Option<usize> {
        if self.dialogue.is_some() {
            return None;
        }
        let player = self.player(scene)?;
        let (from, facing) = self.stance(player)?;
        let candidates = scene.entities.iter().enumerate().filter(|(i, _)| *i != player);
        candidates
            .filter_map(|(i, entity)| {
                let talk = entity.talk.as_ref()?;
                let gap = self.stance(i)?.0 - from;
                // 여럿이 가까우면 바라보는 쪽을 고릅니다.
                let score = gap.length() - 0.4 * gap.normalize_or_zero().dot(facing);
                (gap.length() <= talk.reach).then_some((score, i))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i)| i)
    }

    pub(crate) fn player(&self, scene: &Scene) -> Option<usize> {
        scene.entities.iter().position(|e| matches!(e.mover, Some(Mover::Player { .. })))
    }

    /// (땅 위 위치, 바라보는 방향)
    fn stance(&self, index: usize) -> Option<(Vec2, Vec2)> {
        let entity = *self.order.get(index)?;
        let at = self.ecs.get::<&Position>(entity).ok()?.now;
        let facing = self.ecs.get::<&Motion>(entity).map_or(Vec2::Y, |m| m.facing.vector());
        Some((Vec2::new(at.x, at.z), facing))
    }

    /// 대화를 한 스텝 진행합니다. 대화가 입력을 가져갔으면 true
    pub(crate) fn converse(&mut self, scene: &Scene, input: Input) -> bool {
        if let Some(dialogue) = &mut self.dialogue {
            let picked = dialogue.pick(input.pick);
            if dialogue.choosing().is_some() && dialogue.aim(input.direction.y) {
                self.events.push(Event::Cursor);
            }
            let choosing = dialogue.choosing().is_some();
            let action = input.action && (!choosing || dialogue.offered > CALM);
            if choosing {
                dialogue.offered += STEP;
            }
            if (action || picked) && !dialogue.press() {
                self.finish_talk(scene);
            } else if dialogue.reveal() {
                self.events.push(Event::Letter { speaker: dialogue.speaker });
            }
            return true;
        }
        if !input.action {
            return false;
        }
        let Some(target) = self.talk_target(scene) else { return false };
        let entity = &scene.entities[target];
        let Some(talk) = &entity.talk else { return false };
        self.dialogue = Some(self.open_talk(target, &entity.id, talk));
        self.events.push(Event::TalkStart);
        self.face_each_other(scene, target);
        true
    }

    /// 기억을 보고 어떤 대화를 할지 고릅니다.
    fn open_talk(&self, speaker: usize, id: &str, talk: &Talk) -> Dialogue {
        let case = talk.cases.iter().find(|c| self.memory.has(&c.when));
        let met = self.memory.has(&self.met_name(id)) && !talk.again.is_empty();
        let (lines, choices, set) = match case {
            Some(case) => (&case.lines, case.choices.clone(), case.set.clone()),
            None if met => (&talk.again, Vec::new(), BTreeMap::new()),
            None => (&talk.lines, talk.choices.clone(), talk.set.clone()),
        };
        Dialogue {
            speaker,
            lines: lines.clone(),
            line: 0,
            shown: 0,
            wait: 1.0,
            choices,
            cursor: 0,
            offered: 0.0,
            // 걸어오면서 말을 걸었을 때 누르고 있던 방향으로 대답이 옮겨 가지 않게 합니다.
            tilted: true,
            set,
            remember: case.is_none(),
        }
    }

    fn finish_talk(&mut self, scene: &Scene) {
        self.events.push(Event::TalkEnd);
        let Some(done) = self.dialogue.take() else { return };
        for (name, value) in &done.set {
            self.memory.set(name, *value);
        }
        if let Some(speaker) = scene.entities.get(done.speaker).filter(|_| done.remember) {
            self.memory.set(&self.met_name(&speaker.id), 1);
        }
    }

    fn met_name(&self, id: &str) -> String {
        format!("met/{}/{id}", self.place)
    }

    fn face_each_other(&mut self, scene: &Scene, target: usize) {
        let Some(player) = self.player(scene) else { return };
        let (Some((a, _)), Some((b, _))) = (self.stance(player), self.stance(target)) else {
            return;
        };
        for (index, look) in [(player, b - a), (target, a - b)] {
            if let Ok(mut motion) = self.ecs.get::<&mut Motion>(self.order[index]) {
                motion.facing = crate::movement::facing(look, motion.facing);
            }
        }
    }

    /// 씬 파일이 바뀌었을 때 열려 있던 대화를 이어갈 수 있으면 이어갑니다.
    pub(crate) fn keep_dialogue(&mut self, from: &World, old: &Scene, new: &Scene) {
        let Some(dialogue) = &from.dialogue else { return };
        let Some(speaker) = old.entities.get(dialogue.speaker) else { return };
        let same = |e: &dotorama_scene::Entity| e.id == speaker.id && e.talk == speaker.talk;
        if let Some(index) = new.entities.iter().position(same) {
            self.dialogue = Some(Dialogue { speaker: index, ..dialogue.clone() });
        }
    }
}
