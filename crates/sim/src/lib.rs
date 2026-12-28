//! 고정 스텝 시뮬레이션. 화면도 파일도 모르고, 같은 입력이면 항상 같은 결과를 냅니다.

mod camera;
mod dialogue;
mod ground;
mod movement;

use std::collections::{BTreeMap, BTreeSet};

use dotorama_scene::{Mover, Scene};
use glam::{Vec2, Vec3};
use serde::Serialize;

pub use camera::CameraRig;
pub use dialogue::Dialogue;
pub use ground::Ground;

/// 한 스텝의 길이(초)
pub const STEP: f32 = 1.0 / 60.0;

/// 한 스텝 동안의 플레이어 입력
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    /// 이동 방향. x는 오른쪽, y는 화면 앞쪽(+Z). 길이 1을 넘으면 잘라 씁니다.
    pub direction: Vec2,
    pub run: bool,
    /// 행동 버튼을 이번 스텝에 눌렀는지. 가까이에 말을 걸 상대가 있으면 대화가 됩니다.
    pub action: bool,
}

/// 한 스텝 동안 일어난 일. 소리와 게임 규칙이 이것을 보고 반응합니다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// 발이 땅에 닿음. `entity`는 씬 순서
    Footstep {
        entity: usize,
        position: Vec3,
    },
    TalkStart,
    /// 대화 글자 하나가 나옴
    Letter {
        speaker: usize,
    },
    TalkEnd,
}

/// 씬에서 온 엔티티의 번호표. `Scene::entities`의 순서와 같습니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneIndex(pub usize);

/// 발밑 위치. 이전 스텝 값도 들고 있어 화면에서 부드럽게 이을 수 있습니다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub now: Vec3,
    pub prev: Vec3,
}

impl Position {
    fn at(point: Vec3) -> Self {
        Self { now: point, prev: point }
    }

    pub fn lerp(&self, alpha: f32) -> Vec3 {
        self.prev.lerp(self.now, alpha)
    }
}

/// 충돌 원
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Collider {
    pub radius: f32,
    pub fixed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing {
    Down,
    Up,
    Left,
    Right,
}

/// 움직이는 엔티티의 상태
#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    pub velocity: Vec2,
    pub fall: f32,
    pub facing: Facing,
    /// 걷는 속도에 맞춰 흐르는 애니메이션 시계(초)
    pub clock: f32,
    pub walking: bool,
    brain: Brain,
}

#[derive(Clone, Debug, PartialEq)]
struct Brain {
    mover: Mover,
    home: Vec2,
    target: Vec2,
    next: usize,
    rest: f32,
    stuck: f32,
    random: u32,
}

/// 실행 중인 씬. 게임 코드는 [`World::ecs`]에 자기 컴포넌트를 붙여 쓸 수 있습니다.
pub struct World {
    pub ecs: hecs::World,
    pub ground: Ground,
    pub camera: CameraRig,
    ids: BTreeMap<String, hecs::Entity>,
    order: Vec<hecs::Entity>,
    tick: u64,
    dialogue: Option<Dialogue>,
    /// 한 번이라도 말을 건 엔티티
    met: BTreeSet<String>,
    events: Vec<Event>,
}

/// 화면에 그릴 때 필요한 엔티티 상태
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    pub position: Vec3,
    /// 움직이는 엔티티면 `(상태, 방향, 좌우 뒤집기, 시계)`
    pub motion: Option<MotionPose>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionPose {
    pub walking: bool,
    pub facing: Facing,
    pub clock: f32,
}

/// Claude가 결과를 숫자로 확인할 때 쓰는 요약
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ActorState {
    pub id: String,
    pub pos: [f32; 3],
    pub walking: bool,
    pub facing: &'static str,
}

impl World {
    pub fn new(scene: &Scene, is_water: impl Fn(&str) -> bool) -> Self {
        let ground = Ground::new(&scene.terrain, is_water);
        let mut ecs = hecs::World::new();
        let mut ids = BTreeMap::new();
        let mut order = Vec::with_capacity(scene.entities.len());
        for (index, entity) in scene.entities.iter().enumerate() {
            let flat = Vec2::from_array(entity.pos);
            let height = ground.surface(flat) + entity.lift;
            let mut builder = hecs::EntityBuilder::new();
            builder.add(SceneIndex(index));
            builder.add(Position::at(Vec3::new(flat.x, height, flat.y)));
            if let Some(body) = &entity.body {
                let fixed = body.fixed || entity.mover.is_none();
                builder.add(Collider { radius: body.radius, fixed });
            }
            if let Some(mover) = &entity.mover {
                builder.add(Motion {
                    velocity: Vec2::ZERO,
                    fall: 0.0,
                    facing: Facing::Down,
                    clock: 0.0,
                    walking: false,
                    brain: Brain {
                        mover: mover.clone(),
                        home: flat,
                        target: flat,
                        next: 0,
                        rest: 0.0,
                        stuck: 0.0,
                        random: seed(&entity.id),
                    },
                });
            }
            let handle = ecs.spawn(builder.build());
            ids.insert(entity.id.clone(), handle);
            order.push(handle);
        }
        let mut world = Self {
            ecs,
            ground,
            camera: CameraRig::default(),
            ids,
            order,
            tick: 0,
            dialogue: None,
            met: BTreeSet::new(),
            events: Vec::new(),
        };
        world.camera = CameraRig::at(world.camera_goal(scene));
        world
    }

    /// 씬 파일이 바뀌었을 때 새 월드를 만들되, 바뀌지 않은 엔티티는 지금 위치를 이어받습니다.
    pub fn reload(
        &self,
        old_scene: &Scene,
        new_scene: &Scene,
        is_water: impl Fn(&str) -> bool,
    ) -> Self {
        let mut next = Self::new(new_scene, is_water);
        for entity in &new_scene.entities {
            let same_start = old_scene
                .entity(&entity.id)
                .is_some_and(|old| old.pos == entity.pos && old.mover == entity.mover);
            let (Some(from), Some(to)) = (self.find(&entity.id), next.find(&entity.id)) else {
                continue;
            };
            if !same_start {
                continue;
            }
            if let (Ok(motion), Ok(mut position)) =
                (self.ecs.get::<&Motion>(from), self.ecs.get::<&Position>(from).map(|p| *p))
            {
                // 지형이 솟았으면 그 위로 올립니다.
                let flat = Vec2::new(position.now.x, position.now.z);
                position.now.y = position.now.y.max(next.ground.surface(flat));
                position.prev = position.now;
                let motion = (*motion).clone();
                let _ = next.ecs.insert(to, (position, motion));
            }
        }
        next.tick = self.tick;
        next.keep_dialogue(self, old_scene, new_scene);
        next.camera = CameraRig::at(next.camera_goal(new_scene));
        next
    }

    pub fn find(&self, id: &str) -> Option<hecs::Entity> {
        self.ids.get(id).copied()
    }

    /// 마지막 스텝에서 일어난 일
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// 엔티티의 발밑 위치
    pub fn position(&self, id: &str) -> Option<Vec3> {
        self.ecs.get::<&Position>(self.find(id)?).ok().map(|p| p.now)
    }

    /// 시작부터 흐른 시간(초)
    pub fn time(&self) -> f32 {
        self.tick as f32 * STEP
    }

    /// 1/60초 진행합니다.
    pub fn step(&mut self, scene: &Scene, input: Input) {
        for position in self.ecs.query_mut::<&mut Position>() {
            position.prev = position.now;
        }
        self.events.clear();
        let talking = self.converse(scene, input.action);
        let input = if talking { Input::default() } else { input };
        let speaker = self.dialogue.as_ref().and_then(|d| self.order.get(d.speaker).copied());
        movement::steer(&mut self.ecs, input, speaker, &mut self.events);
        movement::walk(&mut self.ecs, &self.ground);
        movement::separate(&mut self.ecs, &self.ground, &self.order);
        movement::settle(&mut self.ecs, &self.ground);
        self.tick += 1;
        let goal = self.camera_goal(scene);
        self.camera.follow(goal);
    }

    fn camera_goal(&self, scene: &Scene) -> Vec3 {
        let followed = scene.camera.follow.as_deref().and_then(|id| self.find(id));
        if let Some(position) = followed.and_then(|e| self.ecs.get::<&Position>(e).ok()) {
            return position.now;
        }
        let at = Vec2::from_array(scene.camera.at);
        Vec3::new(at.x, self.ground.surface(at), at.y)
    }

    /// 씬 순서대로, `alpha`(0~1)만큼 이전 스텝에서 이번 스텝으로 보간한 상태
    pub fn poses(&self, alpha: f32) -> Vec<Pose> {
        self.order
            .iter()
            .map(|entity| {
                let position =
                    self.ecs.get::<&Position>(*entity).map_or(Vec3::ZERO, |p| p.lerp(alpha));
                let motion = self.ecs.get::<&Motion>(*entity).ok().map(|m| MotionPose {
                    walking: m.walking,
                    facing: m.facing,
                    clock: m.clock,
                });
                Pose { position, motion }
            })
            .collect()
    }

    /// 움직이는 엔티티들의 현재 상태
    pub fn actors(&self) -> Vec<ActorState> {
        self.ids
            .iter()
            .filter_map(|(id, entity)| {
                let motion = self.ecs.get::<&Motion>(*entity).ok()?;
                let position = self.ecs.get::<&Position>(*entity).ok()?;
                Some(ActorState {
                    id: id.clone(),
                    pos: position.now.to_array().map(|v| (v * 1000.0).round() / 1000.0),
                    walking: motion.walking,
                    facing: match motion.facing {
                        Facing::Down => "down",
                        Facing::Up => "up",
                        Facing::Left => "left",
                        Facing::Right => "right",
                    },
                })
            })
            .collect()
    }
}

/// id마다 다른, 실행할 때마다 같은 난수 씨앗 (FNV-1a)
fn seed(id: &str) -> u32 {
    id.bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193)) | 1
}

#[cfg(test)]
mod tests;
