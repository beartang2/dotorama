//! 한 스텝의 이동: 방향 정하기 → 걷기 → 서로 밀어내기 → 땅에 붙이기

use dotorama_scene::Mover;
use glam::Vec2;

use crate::ground::Ground;
use crate::{Brain, Collider, Event, Facing, Input, Motion, Position, STEP, SceneIndex};

/// 목표 속도에 다가가는 빠르기. 클수록 바로 멈추고 바로 출발합니다.
const RESPONSE: f32 = 14.0;
const RUN: f32 = 1.7;
const GRAVITY: f32 = 22.0;
/// 반 칸을 올라설 때의 속도
const CLIMB: f32 = 7.0;
const ARRIVED: f32 = 0.08;
/// 이 시간(초) 동안 막혀 있으면 목적지를 포기합니다.
const GIVE_UP: f32 = 0.8;

/// 걷기 애니메이션 시계로 발이 땅에 닿는 간격(초). 4장짜리 걷기를 초당 8장으로 볼 때 두 장마다입니다.
const STRIDE: f32 = 0.25;

/// 각자의 `Mover`에 따라 속도와 방향을 정합니다. `held`는 대화 중이라 멈춰 있어야 하는 엔티티입니다.
pub fn steer(
    ecs: &mut hecs::World,
    input: Input,
    held: Option<hecs::Entity>,
    events: &mut Vec<Event>,
) {
    for (entity, index, position, motion) in
        ecs.query_mut::<(hecs::Entity, &SceneIndex, &Position, &mut Motion)>()
    {
        let here = Vec2::new(position.now.x, position.now.z);
        let (wish, base) = if held == Some(entity) {
            (Vec2::ZERO, 1.0)
        } else {
            motion.brain.wish(here, motion.velocity, input)
        };
        let blend = 1.0 - (-RESPONSE * STEP).exp();
        motion.velocity = motion.velocity.lerp(wish, blend);
        if wish == Vec2::ZERO && motion.velocity.length() < 0.05 {
            motion.velocity = Vec2::ZERO;
        }
        let walking = wish != Vec2::ZERO;
        if walking != motion.walking {
            motion.walking = walking;
            motion.clock = 0.0;
        }
        // 빠르게 걸으면 발도 빨리 움직입니다.
        let pace = if walking { (motion.velocity.length() / base.max(0.1)).max(0.4) } else { 1.0 };
        let before = motion.clock;
        motion.clock += STEP * pace;
        if walking && (motion.clock / STRIDE) as u32 != (before / STRIDE) as u32 {
            events.push(Event::Footstep { entity: index.0, position: position.now });
        }
        if walking {
            motion.facing = facing(wish, motion.facing);
        }
    }
}

/// 대각선에서 방향이 깜빡이지 않도록, 지금 축이 충분히 약해졌을 때만 바꿉니다.
pub fn facing(wish: Vec2, current: Facing) -> Facing {
    let sideways = matches!(current, Facing::Left | Facing::Right);
    let bias = if sideways { 1.25 } else { 0.8 };
    if wish.x.abs() * bias > wish.y.abs() {
        if wish.x < 0.0 { Facing::Left } else { Facing::Right }
    } else if wish.y < 0.0 {
        Facing::Up
    } else {
        Facing::Down
    }
}

impl Brain {
    /// (원하는 속도, 기본 걷기 속도)
    fn wish(&mut self, here: Vec2, velocity: Vec2, input: Input) -> (Vec2, f32) {
        match self.mover.clone() {
            Mover::Player { speed } => {
                let direction = input.direction.clamp_length_max(1.0);
                (direction * speed * if input.run { RUN } else { 1.0 }, speed)
            }
            Mover::Patrol { points, speed, wait } => {
                self.target = points[self.next % points.len()].into();
                if self.travel_done(here, velocity, speed) {
                    self.next = (self.next + 1) % points.len();
                    self.rest = wait;
                }
                (self.toward(here, speed), speed)
            }
            Mover::Wander { range, speed } => {
                if self.travel_done(here, velocity, speed) {
                    let angle = self.random() * std::f32::consts::TAU;
                    let distance = self.random().sqrt() * range;
                    self.target = self.home + Vec2::from_angle(angle) * distance;
                    self.rest = 0.6 + self.random() * 2.5;
                }
                (self.toward(here, speed), speed)
            }
        }
    }

    fn travel_done(&mut self, here: Vec2, velocity: Vec2, speed: f32) -> bool {
        if self.rest > 0.0 {
            self.rest -= STEP;
            self.stuck = 0.0;
            return false;
        }
        self.stuck = if velocity.length() < speed * 0.25 { self.stuck + STEP } else { 0.0 };
        let done = here.distance(self.target) < ARRIVED || self.stuck > GIVE_UP;
        if done {
            self.stuck = 0.0;
        }
        done
    }

    fn toward(&self, here: Vec2, speed: f32) -> Vec2 {
        if self.rest > 0.0 {
            return Vec2::ZERO;
        }
        let gap = self.target - here;
        // 도착 직전에는 지나치지 않게 줄입니다.
        gap.clamp_length_max(1.0).normalize_or_zero() * speed.min(gap.length() * RESPONSE * 0.5)
    }

    /// 0~1 난수 (xorshift32). 씨앗이 같으면 항상 같은 순서입니다.
    fn random(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random as f32 / u32::MAX as f32
    }
}

/// 축을 나눠 움직여 벽에 비스듬히 부딪히면 미끄러지게 합니다.
pub fn walk(ecs: &mut hecs::World, ground: &Ground) {
    for (position, collider, motion) in ecs.query_mut::<(&mut Position, &Collider, &mut Motion)>() {
        let delta = motion.velocity * STEP;
        let moved = slide(position, collider.radius, delta, ground);
        // 막힌 축의 속도를 없애야 벽에서 떨어질 때 튀지 않습니다.
        if !moved.0 {
            motion.velocity.x = 0.0;
        }
        if !moved.1 {
            motion.velocity.y = 0.0;
        }
    }
}

/// 움직인 축을 알려 줍니다.
fn slide(position: &mut Position, radius: f32, delta: Vec2, ground: &Ground) -> (bool, bool) {
    let y = position.now.y;
    let mut here = Vec2::new(position.now.x, position.now.z);
    let mut try_axis = |step: Vec2| {
        let free = !ground.blocks(here + step, radius, y);
        if free {
            here += step;
        }
        free
    };
    let x = try_axis(Vec2::new(delta.x, 0.0));
    let z = try_axis(Vec2::new(0.0, delta.y));
    (position.now.x, position.now.z) = (here.x, here.y);
    (x, z)
}

/// 겹친 몸체를 떼어 놓습니다. 씬 순서로 처리해 결과가 항상 같습니다.
pub fn separate(ecs: &mut hecs::World, ground: &Ground, order: &[hecs::Entity]) {
    let bodies: Vec<_> =
        order.iter().filter_map(|e| Some((*e, *ecs.get::<&Collider>(*e).ok()?))).collect();
    for (i, (a, body_a)) in bodies.iter().enumerate() {
        for (b, body_b) in &bodies[i + 1..] {
            if body_a.fixed && body_b.fixed {
                continue;
            }
            let (Ok(at_a), Ok(at_b)) =
                (ecs.get::<&Position>(*a).map(|p| p.now), ecs.get::<&Position>(*b).map(|p| p.now))
            else {
                continue;
            };
            if (at_a.y - at_b.y).abs() > 1.5 {
                continue;
            }
            let gap = Vec2::new(at_b.x - at_a.x, at_b.z - at_a.z);
            let overlap = body_a.radius + body_b.radius - gap.length();
            if overlap <= 0.0 {
                continue;
            }
            let push = gap.try_normalize().unwrap_or(Vec2::X) * overlap;
            let (share_a, share_b) = match (body_a.fixed, body_b.fixed) {
                (true, _) => (0.0, 1.0),
                (_, true) => (1.0, 0.0),
                _ => (0.5, 0.5),
            };
            for (entity, body, delta) in [(a, body_a, -push * share_a), (b, body_b, push * share_b)]
            {
                if let Ok(mut position) = ecs.get::<&mut Position>(*entity)
                    && delta != Vec2::ZERO
                {
                    slide(&mut position, body.radius, delta, ground);
                }
            }
        }
    }
}

/// 계단은 빠르게 올라서고, 낭떠러지는 중력으로 떨어집니다.
pub fn settle(ecs: &mut hecs::World, ground: &Ground) {
    for (position, collider, motion) in ecs.query_mut::<(&mut Position, &Collider, &mut Motion)>() {
        let flat = Vec2::new(position.now.x, position.now.z);
        let floor = ground.support(flat, collider.radius * 0.6);
        let y = &mut position.now.y;
        if *y <= floor {
            *y = (*y + CLIMB * STEP).min(floor);
            motion.fall = 0.0;
        } else {
            motion.fall += GRAVITY * STEP;
            *y = (*y - motion.fall * STEP).max(floor);
        }
    }
}
