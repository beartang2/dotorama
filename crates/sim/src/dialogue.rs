//! 말 걸기와 대화 진행. 대화하는 동안 플레이어와 상대는 멈춰서 서로를 봅니다.

use dotorama_scene::{Mover, Scene, Talk};
use glam::Vec2;

use crate::{Event, Facing, Motion, Position, STEP, World};

/// 1초에 나오는 글자 수
const PACE: f32 = 28.0;
/// 마침표와 쉼표 뒤에 쉬는 시간(글자 수로 환산)
const PAUSE: f32 = 7.0;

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
}

impl Dialogue {
    fn new(speaker: usize, lines: Vec<String>) -> Self {
        Self { speaker, lines, line: 0, shown: 0, wait: 1.0 }
    }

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

    /// 행동 버튼. 대사가 나오는 중이면 끝까지 보여 주고, 다 나왔으면 넘어갑니다. 끝났으면 false
    fn press(&mut self) -> bool {
        if !self.finished() {
            self.shown = self.text().chars().count();
            return true;
        }
        self.line += 1;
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

    fn player(&self, scene: &Scene) -> Option<usize> {
        scene.entities.iter().position(|e| matches!(e.mover, Some(Mover::Player { .. })))
    }

    /// (땅 위 위치, 바라보는 방향)
    fn stance(&self, index: usize) -> Option<(Vec2, Vec2)> {
        let entity = *self.order.get(index)?;
        let at = self.ecs.get::<&Position>(entity).ok()?.now;
        let facing = self.ecs.get::<&Motion>(entity).map_or(Vec2::Y, |m| match m.facing {
            Facing::Down => Vec2::Y,
            Facing::Up => Vec2::NEG_Y,
            Facing::Left => Vec2::NEG_X,
            Facing::Right => Vec2::X,
        });
        Some((Vec2::new(at.x, at.z), facing))
    }

    /// 대화를 한 스텝 진행합니다. 대화가 입력을 가져갔으면 true
    pub(crate) fn converse(&mut self, scene: &Scene, action: bool) -> bool {
        if let Some(dialogue) = &mut self.dialogue {
            if action && !dialogue.press() {
                self.dialogue = None;
                self.events.push(Event::TalkEnd);
            } else if dialogue.reveal() {
                self.events.push(Event::Letter { speaker: dialogue.speaker });
            }
            return true;
        }
        if !action {
            return false;
        }
        let Some(target) = self.talk_target(scene) else { return false };
        let entity = &scene.entities[target];
        let Some(talk) = &entity.talk else { return false };
        self.dialogue = Some(Dialogue::new(target, self.lines_for(&entity.id, talk)));
        self.met.insert(entity.id.clone());
        self.events.push(Event::TalkStart);
        self.face_each_other(scene, target);
        true
    }

    fn lines_for(&self, id: &str, talk: &Talk) -> Vec<String> {
        let first = talk.again.is_empty() || !self.met.contains(id);
        if first { talk.lines.clone() } else { talk.again.clone() }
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
        self.met.clone_from(&from.met);
        let Some(dialogue) = &from.dialogue else { return };
        let Some(speaker) = old.entities.get(dialogue.speaker) else { return };
        let same = |e: &dotorama_scene::Entity| e.id == speaker.id && e.talk == speaker.talk;
        if let Some(index) = new.entities.iter().position(same) {
            self.dialogue = Some(Dialogue { speaker: index, ..dialogue.clone() });
        }
    }
}
