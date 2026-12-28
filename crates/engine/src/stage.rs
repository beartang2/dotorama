use anyhow::Result;
use dotorama_render::FrameInput;
use dotorama_scene::{Change, Scene, diff};
use dotorama_sim::{Input, World};

use crate::extract::{self, Shot};
use crate::mix::Cues;
use crate::project::{Assets, Project};

/// 게임마다 다른 규칙을 넣는 자리. 고정 스텝마다 월드가 움직이기 직전에 불립니다.
pub trait Game {
    fn update(&mut self, stage: &mut Stage, input: &mut Input);
}

/// 실행 중인 씬 하나
pub struct Stage {
    pub scene: Scene,
    pub world: World,
    pub assets: Assets,
    /// 그림이나 지형이 바뀔 때마다 커집니다. [`crate::View`]가 다시 올릴지 판단합니다.
    pub(crate) revision: u64,
    pub(crate) cues: Cues,
    /// 이번 대화에서 나온 글자 수
    pub(crate) letters: u32,
}

impl Stage {
    pub fn load(project: &Project, name: &str) -> Result<Self> {
        Self::new(project, project.load_scene(name)?)
    }

    pub fn new(project: &Project, scene: Scene) -> Result<Self> {
        let assets = Assets::load(project, &scene)?;
        let world = World::new(&scene, |tile| assets.is_water(tile));
        Ok(Self { scene, world, assets, revision: 1, cues: Cues::default(), letters: 0 })
    }

    /// 파일이 바뀐 뒤 다시 읽습니다. 바뀌지 않은 캐릭터는 지금 자리에 그대로 있습니다.
    /// 읽는 데 실패하면 실행 중인 씬은 그대로 유지됩니다.
    pub fn reload(&mut self, project: &Project, name: &str) -> Result<Vec<Change>> {
        let scene = project.load_scene(name)?;
        let assets = Assets::load(project, &scene)?;
        let changes = diff(&self.scene, &scene);
        self.world = self.world.reload(&self.scene, &scene, |tile| assets.is_water(tile));
        self.scene = scene;
        self.assets = assets;
        self.revision += 1;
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
    }

    /// 화면의 한 점(0~1)에 보이는 엔티티를 찾습니다.
    pub fn pick(&self, at: [f32; 2], aspect: f32, shot: &Shot) -> Option<&str> {
        extract::pick(self, at, aspect, shot)
    }

    /// 1/60초 진행합니다.
    pub fn step(&mut self, input: Input) {
        self.world.step(&self.scene, input);
        self.listen();
    }

    /// 지금 상태를 렌더러가 이해하는 모양으로 뽑습니다.
    pub fn frame(&self, alpha: f32, aspect: f32, shot: &Shot) -> FrameInput {
        extract::frame(self, alpha, aspect, shot)
    }
}
