//! 열려 있는 프로젝트 하나: 실행, 파일 감시, 저장

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Result;
use dotorama_engine::audio::{Mix, Speaker};
use dotorama_engine::scene::{Change, Scene, diff};
use dotorama_engine::sim::Input;
use dotorama_engine::{Clock, Project, Stage};

const WATCH_EVERY: Duration = Duration::from_millis(300);
const LOG_LINES: usize = 60;

pub struct Session {
    pub project: Project,
    pub scenes: Vec<String>,
    pub scene: String,
    pub stage: Stage,
    pub playing: bool,
    pub speaker: Speaker,
    pub log: VecDeque<Entry>,
    /// 지금 파일에 있는 문제. 고칠 때까지 마지막으로 멀쩡했던 씬을 보여 줍니다.
    pub problem: Option<String>,
    clock: Clock,
    last: Instant,
    checked: Instant,
    fingerprint: u64,
}

pub struct Entry {
    pub at: Instant,
    pub text: String,
}

impl Session {
    pub fn open(path: PathBuf) -> Result<Self> {
        let project = Project::open(path)?;
        let scenes = project.scene_names()?;
        let scene = scenes.first().cloned().unwrap_or_default();
        let stage = Stage::load(&project, &scene)?;
        let now = Instant::now();
        let mut session = Self {
            fingerprint: project.fingerprint(),
            project,
            scenes,
            scene,
            stage,
            playing: true,
            speaker: Speaker::default(),
            log: VecDeque::new(),
            problem: None,
            clock: Clock::default(),
            last: now,
            checked: now,
        };
        session.note(format!("{} 열림", session.project.root().display()));
        Ok(session)
    }

    pub fn note(&mut self, text: String) {
        self.log.push_front(Entry { at: Instant::now(), text });
        self.log.truncate(LOG_LINES);
    }

    /// 다른 씬을 열거나 지금 씬을 처음부터 다시 시작합니다.
    pub fn start(&mut self, scene: &str) {
        match Stage::load(&self.project, scene) {
            Ok(stage) => {
                self.stage = stage;
                self.scene = scene.to_owned();
                self.problem = None;
            }
            Err(error) => self.problem = Some(format!("{error:#}")),
        }
    }

    pub fn alpha(&self) -> f32 {
        if self.playing { self.clock.alpha() } else { 1.0 }
    }

    /// 시간을 흘려보내고 파일 변경을 확인합니다. 다시 읽었으면 true
    pub fn update(&mut self, input: Input) -> bool {
        let now = Instant::now();
        let elapsed = (now - self.last).as_secs_f32();
        self.last = now;
        if self.playing {
            for _ in 0..self.clock.advance(elapsed) {
                self.stage.step(input);
            }
        }
        // 멈추면 소리도 서서히 멈춥니다.
        let mix = if self.playing { self.stage.mix() } else { Mix::default() };
        self.speaker.play(&mix);
        if now - self.checked < WATCH_EVERY {
            return false;
        }
        self.checked = now;
        let fingerprint = self.project.fingerprint();
        if fingerprint == self.fingerprint {
            return false;
        }
        self.fingerprint = fingerprint;
        self.scenes = self.project.scene_names().unwrap_or_default();
        match self.stage.reload(&self.project, &self.scene) {
            Ok(changes) => {
                self.problem = None;
                self.note(format!("파일에서 바뀜: {}", describe(&changes)));
            }
            Err(error) => self.problem = Some(format!("{error:#}")),
        }
        true
    }

    /// 파일의 최신 내용에 `change`만 얹어 저장합니다. 그 사이 Claude가 고친 다른 부분은 그대로 남습니다.
    pub fn save(&mut self, change: impl FnOnce(&mut Scene)) {
        match self.try_save(change) {
            Ok(changes) => {
                self.problem = None;
                self.note(format!("Studio에서 저장: {}", describe(&changes)));
            }
            Err(error) => self.problem = Some(format!("저장하지 못했습니다. {error:#}")),
        }
        self.fingerprint = self.project.fingerprint();
    }

    fn try_save(&mut self, change: impl FnOnce(&mut Scene)) -> Result<Vec<Change>> {
        let before = self.project.load_scene(&self.scene)?;
        let mut after = before.clone();
        change(&mut after);
        self.project.save_scene(&self.scene, &after)?;
        self.stage.reload(&self.project, &self.scene)?;
        Ok(diff(&before, &after))
    }
}

fn describe(changes: &[Change]) -> String {
    let list: Vec<_> = changes.iter().map(ToString::to_string).collect();
    if list.is_empty() { "그림".into() } else { summarize(&list) }
}

fn summarize(list: &[String]) -> String {
    const SHOWN: usize = 4;
    if list.len() <= SHOWN {
        return list.join(", ");
    }
    format!("{} 외 {}개", list[..SHOWN].join(", "), list.len() - SHOWN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_change_lists_are_shortened() {
        let list: Vec<_> = (0..6).map(|i| format!("a{i}")).collect();
        assert_eq!(summarize(&list), "a0, a1, a2, a3 외 2개");
    }
}
