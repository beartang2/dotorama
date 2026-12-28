//! 고정 스텝 시뮬레이션. 화면도 파일도 모르고, 같은 입력이면 항상 같은 결과를 냅니다.

mod camera;
mod dialogue;
mod ground;
mod memory;
mod movement;

use std::collections::BTreeMap;

use dotorama_scene::{Mover, Scene};
use glam::{Vec2, Vec3};
use serde::Serialize;

pub use camera::CameraRig;
pub use dialogue::Dialogue;
pub use dotorama_scene::Heading as Facing;
pub use ground::Ground;
pub use memory::Memory;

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
    /// 대답을 고르는 중이면 이 번호를 바로 고릅니다. 손가락으로 대답을 직접 눌렀을 때 씁니다.
    pub pick: Option<usize>,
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
    /// 다른 대답으로 옮겨 감
    Cursor,
    TalkEnd,
    /// 플레이어가 문으로 들어감. `entity`는 씬 순서
    Door {
        entity: usize,
    },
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
    /// 이 씬의 이름. 기억할 때 다른 씬의 같은 id와 헷갈리지 않게 합니다.
    pub place: String,
    pub memory: Memory,
    /// 지난 스텝에 문으로 들어가는 중이었는지
    entering: bool,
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
    pub facing: Facing,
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
            place: String::new(),
            memory: Memory::default(),
            // 문 안에서 시작하면 한 번 멈추거나 돌아서야 다시 들어갑니다.
            entering: true,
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
        next.place.clone_from(&self.place);
        next.memory.clone_from(&self.memory);
        next.entering = self.entering;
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
        let talking = self.converse(scene, input);
        let input = if talking { Input::default() } else { input };
        let speaker = self.dialogue.as_ref().and_then(|d| self.order.get(d.speaker).copied());
        movement::steer(&mut self.ecs, input, speaker, &mut self.events);
        movement::walk(&mut self.ecs, &self.ground);
        movement::separate(&mut self.ecs, &self.ground, &self.order);
        movement::settle(&mut self.ecs, &self.ground);
        self.enter_doors(scene);
        self.tick += 1;
        let goal = self.camera_goal(scene);
        self.camera.follow(goal);
    }

    /// 플레이어를 그 자리에 세우고 카메라도 바로 옮깁니다.
    pub fn place_player(&mut self, scene: &Scene, at: Vec2, facing: Facing) {
        let Some(player) = self.player(scene).and_then(|i| self.order.get(i).copied()) else {
            return;
        };
        let height = self.ground.surface(at);
        if let Ok((position, motion)) =
            self.ecs.query_one_mut::<(&mut Position, &mut Motion)>(player)
        {
            *position = Position::at(Vec3::new(at.x, height, at.y));
            motion.facing = facing;
        }
        self.camera = CameraRig::at(self.camera_goal(scene));
    }

    /// 플레이어의 땅 위 위치와 바라보는 방향
    pub fn player_stance(&self, scene: &Scene) -> Option<(Vec2, Facing)> {
        let player = *self.order.get(self.player(scene)?)?;
        let at = self.ecs.get::<&Position>(player).ok()?.now;
        let facing = self.ecs.get::<&Motion>(player).ok()?.facing;
        Some((Vec2::new(at.x, at.z), facing))
    }

    /// 문 안에서 들어가는 방향으로 걷기 시작한 순간을 알립니다.
    fn enter_doors(&mut self, scene: &Scene) {
        let door = self.door_ahead(scene);
        if let Some(entity) = door.filter(|_| !self.entering) {
            self.events.push(Event::Door { entity });
        }
        self.entering = door.is_some();
    }

    fn door_ahead(&self, scene: &Scene) -> Option<usize> {
        let index = self.player(scene)?;
        let walking = self.ecs.get::<&Motion>(*self.order.get(index)?).ok()?.walking;
        let (at, facing) = self.player_stance(scene).filter(|_| walking)?;
        scene.entities.iter().position(|e| {
            e.door.as_ref().is_some_and(|door| {
                let gap = (at - Vec2::from_array(e.pos)).abs() * 2.0;
                facing == door.enter && gap.cmple(Vec2::from_array(door.size)).all()
            })
        })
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
                    facing: motion.facing,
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
