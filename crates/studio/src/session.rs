//! 열려 있는 프로젝트 하나: 실행, 파일 감시, 저장

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Result;
use dotorama_engine::audio::{Mix, Speaker};
use dotorama_engine::scene::{Change, Scene, diff};
use dotorama_engine::sim::Input;
use dotorama_engine::{Clock, Project, Stage};

use crate::history::{Direction, History};

const WATCH_EVERY: Duration = Duration::from_millis(300);
const LOG_LINES: usize = 60;

pub struct Session {
    pub project: Project,
    pub scenes: Vec<String>,
    pub stage: Stage,
    pub playing: bool,
    pub speaker: Speaker,
    pub log: VecDeque<Entry>,
    /// 지금 파일에 있는 문제. 고칠 때까지 마지막으로 멀쩡했던 씬을 보여 줍니다.
    pub problem: Option<String>,
    pub history: History<Scene>,
    /// 다른 씬에 가 있는 동안 맡겨 둔 기록과 그때 저장돼 있던 씬. 문을 드나들어도 되돌릴 수 있습니다.
    shelved: BTreeMap<String, (History<Scene>, Scene)>,
    /// 파일에 저장된 씬. 드래그하는 동안에는 `stage.scene`이 이것보다 앞서 있습니다.
    saved: Scene,
    clock: Clock,
    /// 아직 전달하지 못한 행동 버튼. 빠른 화면에서는 스텝이 없는 프레임도 있습니다.
    action: bool,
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
        let stage = Stage::load(&project, &main_scene(&project, &scenes))?;
        let now = Instant::now();
        let mut session = Self {
            fingerprint: project.fingerprint(),
            project,
            scenes,
            saved: stage.scene.clone(),
            history: History::default(),
            shelved: BTreeMap::new(),
            stage,
            playing: true,
            speaker: Speaker::default(),
            log: VecDeque::new(),
            problem: None,
            clock: Clock::default(),
            action: false,
            last: now,
            checked: now,
        };
        session.note(format!("{} 열림", session.project.root().display()));
        Ok(session)
    }

    /// 파일이 바뀔 때마다 달라지는 값
    pub fn version(&self) -> u64 {
        self.fingerprint
    }

    pub fn note(&mut self, text: String) {
        self.log.push_front(Entry { at: Instant::now(), text });
        self.log.truncate(LOG_LINES);
    }

    /// 지금 열려 있는 씬
    pub fn scene(&self) -> &str {
        self.stage.name()
    }

    /// 다른 씬을 열거나 지금 씬을 처음부터 다시 시작합니다.
    pub fn start(&mut self, scene: &str) {
        match Stage::load(&self.project, scene) {
            Ok(stage) => {
                let left = self.scene().to_owned();
                self.stage = stage;
                self.arrive(&left);
            }
            Err(error) => self.problem = Some(format!("{error:#}")),
        }
    }

    /// 씬이 바뀐 뒤 부릅니다. 떠난 씬의 기록을 맡기고, 온 씬의 기록을 찾아옵니다.
    fn arrive(&mut self, left: &str) {
        self.problem = None;
        let here = self.scene().to_owned();
        if left == here {
            self.saved = self.stage.scene.clone();
            return;
        }
        let (history, saved) = self
            .shelved
            .remove(&here)
            .unwrap_or_else(|| (History::default(), self.stage.scene.clone()));
        let history = std::mem::replace(&mut self.history, history);
        let saved = std::mem::replace(&mut self.saved, saved);
        self.shelved.insert(left.to_owned(), (history, saved));
        // 떠나 있는 동안 파일이 바뀌었으면 그것도 되돌릴 수 있게 적어 둡니다.
        if self.saved != self.stage.scene {
            self.settle("파일에서 바뀜");
        }
    }

    pub fn alpha(&self) -> f32 {
        if self.playing { self.clock.alpha() } else { 1.0 }
    }

    /// 시간을 흘려보냅니다. 문으로 들어가 씬이 바뀌었으면 true
    pub fn run(&mut self, input: Input) -> bool {
        let now = Instant::now();
        let elapsed = (now - self.last).as_secs_f32();
        self.last = now;
        let left = self.scene().to_owned();
        if self.playing {
            self.action |= input.action;
            for _ in 0..self.clock.advance(elapsed) {
                // 한 번에 여러 스텝을 지나도 행동 버튼은 한 번만 눌립니다.
                let action = std::mem::take(&mut self.action);
                self.stage.step(Input { action, ..input });
            }
        }
        // 멈추면 소리도 서서히 멈춥니다.
        let mix = if self.playing { self.stage.mix() } else { Mix::default() };
        self.speaker.play(&mix);
        let moved = left != self.scene();
        if moved {
            self.arrive(&left);
        }
        moved
    }

    /// 가끔 파일이 바뀌었는지 확인합니다.
    pub fn watch(&mut self) {
        if self.checked.elapsed() >= WATCH_EVERY {
            self.checked = Instant::now();
            self.absorb();
        }
    }

    /// 다른 곳에서 고친 파일을 받아들입니다. 이것도 되돌릴 수 있습니다.
    fn absorb(&mut self) {
        let fingerprint = self.project.fingerprint();
        if fingerprint == self.fingerprint {
            return;
        }
        self.fingerprint = fingerprint;
        self.scenes = self.project.scene_names().unwrap_or_default();
        match self.stage.reload(&self.project) {
            Ok(_) => {
                self.problem = None;
                self.settle("파일에서 바뀜");
            }
            Err(error) => self.problem = Some(format!("{error:#}")),
        }
    }

    /// 파일의 최신 내용에 `change`만 얹어 저장합니다. 그 사이 Claude가 고친 다른 부분은 그대로 남습니다.
    pub fn save(&mut self, change: impl FnOnce(&mut Scene) -> Result<()>) {
        self.absorb();
        let written = (|| {
            let mut scene = self.project.load_scene(self.scene())?;
            change(&mut scene)?;
            self.project.save_scene(self.scene(), &scene)
        })();
        self.fingerprint = self.project.fingerprint();
        match written.and_then(|()| self.stage.reload(&self.project)) {
            Ok(_) => {
                self.problem = None;
                self.settle("Studio에서 저장");
            }
            Err(error) => {
                self.discard();
                self.problem = Some(format!("저장하지 못했습니다. {error:#}"));
            }
        }
    }

    /// 되돌리거나 다시 합니다.
    pub fn travel(&mut self, direction: Direction) {
        self.absorb();
        let Some(step) = self.history.peek(direction).cloned() else { return };
        let result = (self.project.save_scene(self.scene(), &step.state))
            .and_then(|()| self.stage.reload(&self.project));
        self.fingerprint = self.project.fingerprint();
        match result {
            Ok(_) => {
                let before = std::mem::replace(&mut self.saved, self.stage.scene.clone());
                self.history.travel(direction, before);
                self.problem = None;
                let verb = if direction == Direction::Undo { "되돌림" } else { "다시 함" };
                self.note(format!("{verb}: {}", step.label));
            }
            Err(error) => self.problem = Some(format!("{error:#}")),
        }
    }

    /// 저장하지 않은 드래그를 버리고 파일 내용으로 돌아갑니다.
    pub fn discard(&mut self) {
        self.stage.preview(self.saved.clone());
    }

    /// 방금 읽은 씬을 저장된 상태로 삼고, 바뀐 것을 기록에 남깁니다.
    fn settle(&mut self, how: &str) {
        let changes = diff(&self.saved, &self.stage.scene);
        let before = std::mem::replace(&mut self.saved, self.stage.scene.clone());
        if changes.is_empty() {
            // 씬은 그대로이고 그림이나 소리 파일만 바뀐 경우
            self.note(format!("{how}: 그림과 소리"));
            return;
        }
        let label = describe(&changes);
        self.note(format!("{how}: {label}"));
        self.history.record(label, before);
    }
}

/// 처음 열 씬: 엔티티가 가장 많은 것. 방 하나짜리 씬보다 마을이 먼저 보입니다.
fn main_scene(project: &Project, scenes: &[String]) -> String {
    let size = |name: &&String| project.load_scene(name).map_or(0, |s| s.entities.len());
    scenes.iter().max_by_key(size).cloned().unwrap_or_default()
}

fn describe(changes: &[Change]) -> String {
    let list: Vec<_> = changes.iter().map(ToString::to_string).collect();
    summarize(&list)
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
    use std::fs;
    use std::path::Path;

    use super::*;

    fn session() -> (tempfile::TempDir, Session) {
        let dir = tempfile::tempdir().unwrap();
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/lantern/assets");
        for folder in ["scenes", "tiles", "sprites", "sounds"] {
            fs::create_dir(dir.path().join(folder)).unwrap();
            for entry in fs::read_dir(from.join(folder)).unwrap() {
                let entry = entry.unwrap();
                fs::copy(entry.path(), dir.path().join(folder).join(entry.file_name())).unwrap();
            }
        }
        let session = Session::open(dir.path().to_owned()).unwrap();
        (dir, session)
    }

    #[test]
    fn edits_from_studio_and_from_files_can_both_be_undone() {
        let (_dir, mut session) = session();
        let hero =
            |s: &Session| s.project.load_scene("village").unwrap().entity("hero").unwrap().pos;
        let start = hero(&session);

        session.save(|scene| {
            scene.entities[0].pos = [10.0, 17.0];
            Ok(())
        });
        // Claude가 파일을 직접 고친 상황
        let mut scene = session.project.load_scene("village").unwrap();
        scene.entities[0].pos = [12.0, 17.0];
        session.project.save_scene("village", &scene).unwrap();
        session.absorb();
        assert_eq!(session.stage.scene.entities[0].pos, [12.0, 17.0]);

        session.travel(Direction::Undo);
        assert_eq!(hero(&session), [10.0, 17.0]);
        session.travel(Direction::Undo);
        assert_eq!(hero(&session), start);
        session.travel(Direction::Undo);
        assert_eq!(hero(&session), start, "더 되돌릴 것이 없으면 그대로");
        session.travel(Direction::Redo);
        assert_eq!(hero(&session), [10.0, 17.0]);
        assert_eq!(session.stage.scene.entities[0].pos, [10.0, 17.0]);
    }

    #[test]
    fn each_scene_keeps_its_own_history() {
        let (_dir, mut session) = session();
        assert_eq!(session.scene(), "village", "큰 씬을 먼저 엽니다");
        let start = session.stage.scene.entities[0].pos;
        session.save(|scene| {
            scene.entities[0].pos = [10.0, 17.0];
            Ok(())
        });
        session.start("house");
        assert!(session.history.peek(Direction::Undo).is_none());
        // 집에 있는 동안 Claude가 마을을 고침
        let mut village = session.project.load_scene("village").unwrap();
        village.entities[0].pos = [11.0, 17.0];
        session.project.save_scene("village", &village).unwrap();

        session.start("village");
        assert_eq!(session.stage.scene.entities[0].pos, [11.0, 17.0]);
        session.travel(Direction::Undo);
        assert_eq!(session.stage.scene.entities[0].pos, [10.0, 17.0]);
        session.travel(Direction::Undo);
        assert_eq!(session.stage.scene.entities[0].pos, start);
    }

    #[test]
    fn a_press_between_steps_is_not_lost() {
        let (_dir, mut session) = session();
        let sign = session.stage.scene.entity("sign").unwrap().pos;
        session.stage.world.place_player(
            &session.stage.scene,
            [sign[0] - 0.7, sign[1]].into(),
            dotorama_engine::sim::Facing::Right,
        );
        // 스텝이 없을 만큼 짧은 프레임에 누르고, 다음 프레임에서 진행합니다.
        session.last = Instant::now();
        session.run(Input { action: true, ..Default::default() });
        session.last -= Duration::from_millis(50);
        session.run(Input::default());
        assert!(session.stage.world.dialogue().is_some());
    }

    #[test]
    fn walking_through_a_door_switches_the_open_scene() {
        let (_dir, mut session) = session();
        let door = session.stage.scene.entity("house_a_door").unwrap().pos;
        session.stage.world.place_player(
            &session.stage.scene,
            [door[0], door[1] + 0.6].into(),
            dotorama_engine::sim::Facing::Up,
        );
        let input = Input { direction: [0.0, -1.0].into(), ..Default::default() };
        let mut moved = false;
        for _ in 0..200 {
            session.last -= Duration::from_millis(50);
            moved |= session.run(input);
            if moved {
                break;
            }
        }
        assert!(moved);
        assert_eq!((session.scene(), &session.saved), ("house", &session.stage.scene));
    }

    #[test]
    fn rejected_edit_restores_the_view() {
        let (_dir, mut session) = session();
        let before = session.stage.scene.clone();
        let mut broken = before.clone();
        broken.entities[0].pos = [900.0, 0.0];
        session.stage.preview(broken);
        session.save(|scene| {
            scene.entities[0].pos = [900.0, 0.0];
            Ok(())
        });
        assert!(session.problem.is_some());
        assert_eq!(session.stage.scene, before);
        assert!(session.history.peek(Direction::Undo).is_none());
    }

    #[test]
    fn long_change_lists_are_shortened() {
        let list: Vec<_> = (0..6).map(|i| format!("a{i}")).collect();
        assert_eq!(summarize(&list), "a0, a1, a2, a3 외 2개");
    }
}
