use anyhow::{Context, Result};
use dotorama_render::FrameInput;
use dotorama_scene::{Change, Scene, diff};
use dotorama_sim::{Event, Facing, Input, STEP, World};
use glam::Vec2;

use crate::extract::{self, Shot};
use crate::mix::Cues;
use crate::project::{Assets, Project};
use crate::save::Save;

/// 문을 지날 때 완전히 어두워지기까지 걸리는 시간(초). 밝아지는 데도 똑같이 걸립니다.
const FADE: f32 = 0.35;

/// 게임마다 다른 규칙을 넣는 자리
pub trait Game {
    /// 씬이 새로 열릴 때마다 불립니다 (시작, 문으로 이동, 불러오기, 파일 다시 읽기).
    /// 씬은 파일에 적힌 처음 상태이므로, 기억해 둔 변화를 여기서 다시 입힙니다.
    fn enter(&mut self, _stage: &mut Stage) {}

    /// 고정 스텝마다 월드가 움직이기 직전에 불립니다.
    fn update(&mut self, stage: &mut Stage, input: &mut Input);
}

/// 실행 중인 씬 하나. 플레이어가 문으로 들어가면 스스로 다음 씬으로 바뀝니다.
pub struct Stage {
    pub scene: Scene,
    pub world: World,
    pub assets: Assets,
    /// 그림이나 지형이 바뀔 때마다 커집니다. [`crate::View`]가 다시 올릴지 판단합니다.
    pub(crate) revision: u64,
    pub(crate) cues: Cues,
    /// 이번 대화에서 나온 글자 수
    pub(crate) letters: u32,
    /// 지금 들어가고 있는 문 (씬 순서)
    crossing: Option<usize>,
    /// 화면이 어두운 정도. 1이면 완전히 검습니다.
    fade: f32,
    /// 아직 [`Game::enter`]를 부르지 않았는지
    fresh: bool,
}

impl Stage {
    pub fn load(project: &Project, name: &str) -> Result<Self> {
        let mut stage = Self::new(project, project.load_scene(name)?)?;
        stage.world.place = name.to_owned();
        Ok(stage)
    }

    pub fn new(project: &Project, scene: Scene) -> Result<Self> {
        let assets = Assets::load(project, &scene)?;
        let world = World::new(&scene, |tile| assets.is_water(tile));
        Ok(Self {
            scene,
            world,
            assets,
            revision: 1,
            cues: Cues::default(),
            letters: 0,
            crossing: None,
            fade: 0.0,
            fresh: true,
        })
    }

    /// 저장해 둔 자리에서 이어 합니다.
    pub fn resume(project: &Project, save: &Save) -> Result<Self> {
        let mut stage = Self::load(project, &save.scene)?;
        stage.world.memory = save.memory.clone();
        let [x, z] = save.pos;
        let (width, depth) = (stage.scene.terrain.width(), stage.scene.terrain.depth());
        // 저장한 뒤 지도가 작아졌으면 씬의 시작 위치를 씁니다.
        if (0.0..width as f32).contains(&x) && (0.0..depth as f32).contains(&z) {
            stage.world.place_player(&stage.scene, save.pos.into(), save.facing);
        }
        stage.fade = 1.0;
        Ok(stage)
    }

    /// 이어 하는 데 필요한 것. 플레이어가 없는 씬이면 `None`
    pub fn save(&self) -> Option<Save> {
        let (at, facing) = self.world.player_stance(&self.scene)?;
        Some(Save::new(&self.world.place, at, facing, &self.world.memory))
    }

    /// 지금 있는 씬의 이름
    pub fn name(&self) -> &str {
        &self.world.place
    }

    /// 화면이 어두운 정도 0~1
    pub fn fade(&self) -> f32 {
        self.fade
    }

    /// 파일이 바뀐 뒤 다시 읽습니다. 바뀌지 않은 캐릭터는 지금 자리에 그대로 있습니다.
    /// 읽는 데 실패하면 실행 중인 씬은 그대로 유지됩니다.
    pub fn reload(&mut self, project: &Project) -> Result<Vec<Change>> {
        let scene = project.load_scene(self.name())?;
        let assets = Assets::load(project, &scene)?;
        let changes = diff(&self.scene, &scene);
        self.world = self.world.reload(&self.scene, &scene, |tile| assets.is_water(tile));
        self.scene = scene;
        self.assets = assets;
        self.revision += 1;
        self.fresh = true;
        // 엔티티 순서가 달라졌을 수 있습니다.
        self.crossing = None;
        Ok(changes)
    }

    /// 저장하기 전에 바뀐 모습을 미리 봅니다. 새로운 그림 파일은 읽지 않습니다.
    pub fn preview(&mut self, scene: Scene) {
        let roofs = |s: &Scene| -> Vec<_> {
            s.entities.iter().filter(|e| e.roof.is_some()).cloned().collect()
        };
        if scene.terrain != self.scene.terrain || roofs(&scene) != roofs(&self.scene) {
            self.revision += 1;
        }
        self.world = self.world.reload(&self.scene, &scene, |tile| self.assets.is_water(tile));
        self.scene = scene;
        self.crossing = None;
    }

    /// 게임 규칙을 거쳐 1/60초 진행합니다.
    pub fn play_step(&mut self, game: &mut dyn Game, mut input: Input) {
        if std::mem::take(&mut self.fresh) {
            game.enter(self);
        }
        if self.crossing.is_none() {
            game.update(self, &mut input);
        }
        self.step(input);
    }

    /// 1/60초 진행합니다.
    pub fn step(&mut self, input: Input) {
        let input = if self.crossing.is_some() { Input::default() } else { input };
        self.world.step(&self.scene, input);
        self.listen();
        self.cross();
    }

    /// 문으로 들어가면 어두워졌다가, 새 씬에서 다시 밝아집니다.
    fn cross(&mut self) {
        if self.crossing.is_none() {
            let door = self.world.events().iter().find_map(|event| match event {
                Event::Door { entity } => Some(*entity),
                _ => None,
            });
            self.crossing = door;
            let sound = door.and_then(|i| self.scene.entities[i].door.as_ref()?.sound.clone());
            if let (Some(file), Some((at, _))) = (sound, self.world.player_stance(&self.scene)) {
                let height = self.world.ground.surface(at);
                self.play(&file, glam::Vec3::new(at.x, height, at.y));
            }
        }
        let change = STEP / FADE;
        let Some(door) = self.crossing else {
            self.fade = (self.fade - change).max(0.0);
            return;
        };
        self.fade = (self.fade + change).min(1.0);
        if self.fade < 1.0 {
            return;
        }
        self.crossing = None;
        if let Err(error) = self.travel(door) {
            log::warn!("문 너머로 갈 수 없습니다. {error:#}");
        }
    }

    fn travel(&mut self, door: usize) -> Result<()> {
        let door = self.scene.entities[door].door.as_ref().context("문이 아닙니다")?;
        let mut next = Self::load(self.assets.project(), &door.scene)?;
        let (at, facing) = arrival(&next.scene, &door.to)?;
        next.world.place_player(&next.scene, at, facing);
        next.world.memory = std::mem::take(&mut self.world.memory);
        next.revision = self.revision + 1;
        next.fade = 1.0;
        // 문 여는 소리처럼 아직 내지 않은 효과음은 가지고 갑니다.
        next.cues = std::mem::take(&mut self.cues);
        *self = next;
        Ok(())
    }

    /// 지금 상태를 렌더러가 이해하는 모양으로 뽑습니다.
    pub fn frame(&self, alpha: f32, aspect: f32, shot: &Shot) -> FrameInput {
        extract::frame(self, alpha, aspect, shot)
    }
}

/// 도착할 자리와 바라볼 방향. 문이면 들어가는 방향의 반대쪽, 즉 나오는 쪽을 봅니다.
pub(crate) fn arrival(scene: &Scene, id: &str) -> Result<(Vec2, Facing)> {
    let entity = scene.entity(id).with_context(|| {
        let doors: Vec<_> =
            scene.entities.iter().filter(|e| e.door.is_some()).map(|e| e.id.as_str()).collect();
        format!("도착할 엔티티 `{id}`가 없습니다. 그 씬에 있는 문: {}", doors.join(", "))
    })?;
    let facing = entity.door.as_ref().map_or(Facing::Down, |d| d.enter.opposite());
    Ok((entity.pos.into(), facing))
}
