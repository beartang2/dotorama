//! 시뮬레이션 상태 → 렌더러 입력

use dotorama_render::{
    CameraView, FrameInput, Particle, ParticleKind, PointLight, PostSettings, SpriteInstance,
};
use dotorama_scene::{AnimDef, Emitter, EmitterKind, SheetDef, Sprite};
use dotorama_sim::{Facing, MotionPose};
use glam::{Vec2, Vec3};

use crate::stage::Stage;

/// 캐릭터의 발이 아니라 몸통을 화면 가운데에 둡니다.
const LOOK_UP: f32 = 0.9;

/// 찍는 방법을 잠깐 바꾸고 싶을 때. 비워 두면 씬의 카메라를 씁니다.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shot {
    /// 바라볼 [x, z]
    pub at: Option<[f32; 2]>,
    pub distance: Option<f32>,
    /// 도
    pub pitch: Option<f32>,
    /// 피사계 심도를 끄고 전체를 선명하게
    pub sharp: bool,
    /// 대화창과 말풍선을 숨김
    pub no_ui: bool,
}

pub fn frame(stage: &Stage, alpha: f32, aspect: f32, shot: &Shot) -> FrameInput {
    let scene = &stage.scene;
    let env = &scene.environment;
    let time = stage.world.time() + (alpha - 1.0) * dotorama_sim::STEP;

    let mut lights = Vec::new();
    let mut sprites = Vec::new();
    let mut particles = Vec::new();
    for (entity, pose) in scene.entities.iter().zip(stage.world.poses(alpha)) {
        let phase = hash(&entity.id);
        if let Some(light) = &entity.light {
            let intensity = light.intensity * flicker(time, phase, light.flicker);
            lights.push(PointLight {
                position: pose.position + Vec3::Y * light.height,
                radius: light.radius,
                color: light.color.linear() * intensity,
                shadows: light.shadows,
            });
        }
        if let Some(sprite) = &entity.sprite
            && let Some((index, sheet)) = stage.assets.sheet(&sprite.sheet)
        {
            let (anim, flip, clock) = pick_anim(&sheet.def, sprite, pose.motion, time + phase);
            let [mut u0, v0, mut u1, v1] = sheet.frame_uv(anim.frame_at(clock));
            if flip {
                std::mem::swap(&mut u0, &mut u1);
            }
            sprites.push(SpriteInstance {
                sheet: index,
                feet: pose.position,
                size: Vec2::from_array(sheet.size_units()),
                uv: [u0, v0, u1, v1],
                tint: sprite.tint.linear(),
                sway: sprite.sway,
            });
        }
        if let Some(body) = &entity.body
            && entity.sprite.is_some()
        {
            particles.push(Particle {
                kind: ParticleKind::Shade,
                center: pose.position + Vec3::Y * 0.02,
                size: body.radius * 3.6,
                color: Vec3::ZERO,
                alpha: 0.5,
            });
        }
        if let Some(emitter) = &entity.emitter {
            emit(emitter, pose.position, time, phase, &mut particles);
        }
    }

    let sun = &env.sun;
    let (azimuth, elevation) = (sun.azimuth.to_radians(), sun.elevation.to_radians());
    let sun_direction = Vec3::new(
        azimuth.sin() * elevation.cos(),
        elevation.sin(),
        -azimuth.cos() * elevation.cos(),
    );
    FrameInput {
        camera: camera(stage, alpha, aspect, shot),
        time,
        sun_direction,
        sun_color: sun.color.linear() * sun.intensity,
        sky: env.ambient.sky.linear() * env.ambient.intensity,
        ground: env.ambient.ground.linear() * env.ambient.intensity,
        fog_color: env.fog.color.linear(),
        fog_density: env.fog.density,
        fog_start: env.fog.start,
        post: PostSettings {
            blur: if shot.sharp { 0.0 } else { env.post.blur },
            focus_range: env.post.focus_range,
            bloom: env.post.bloom,
            exposure: env.post.exposure,
            saturation: env.post.saturation,
            vignette: env.post.vignette,
        },
        lights,
        sprites,
        particles,
    }
}

/// 화면에서 쏜 광선이 처음 닿는 스프라이트
pub fn pick<'a>(stage: &'a Stage, at: [f32; 2], aspect: f32, shot: &Shot) -> Option<&'a str> {
    let camera = camera(stage, 1.0, aspect, shot);
    let ndc = Vec3::new(at[0] * 2.0 - 1.0, 1.0 - at[1] * 2.0, 0.5);
    let eye = camera.eye();
    let ray = camera.view_proj(aspect).inverse().project_point3(ndc) - eye;
    let mut best: Option<(f32, &str)> = None;
    for (entity, pose) in stage.scene.entities.iter().zip(stage.world.poses(1.0)) {
        let Some(sprite) = &entity.sprite else { continue };
        let Some((_, sheet)) = stage.assets.sheet(&sprite.sheet) else { continue };
        // 스프라이트는 z가 일정한 판이므로, 광선이 그 z에 닿는 곳만 보면 됩니다.
        let t = (pose.position.z - eye.z) / ray.z;
        let hit = eye + ray * t - pose.position;
        let [width, height] = sheet.size_units();
        let inside =
            hit.x.abs() < width * 0.5 && (0.0..height / camera.pitch.cos()).contains(&hit.y);
        if t > 0.0 && inside && best.is_none_or(|(near, _)| t < near) {
            best = Some((t, &entity.id));
        }
    }
    best.map(|(_, id)| id)
}

fn camera(stage: &Stage, alpha: f32, aspect: f32, shot: &Shot) -> CameraView {
    let camera = &stage.scene.camera;
    let focus = match shot.at {
        Some(at) => {
            let at = Vec2::from_array(at);
            Vec3::new(at.x, stage.world.ground.surface(at), at.y)
        }
        None => stage.world.camera.focus(alpha),
    };
    // 세로로 긴 화면(폰을 세워 든 경우)에서는 좌우가 너무 좁아지지 않게 시야를 넓힙니다.
    let widen = (1.2 / aspect).clamp(1.0, 2.6);
    let half = (camera.fov.to_radians() * 0.5).tan() * widen;
    CameraView {
        focus: focus + Vec3::Y * LOOK_UP,
        distance: shot.distance.unwrap_or(camera.distance).clamp(2.0, 200.0),
        pitch: shot.pitch.unwrap_or(camera.pitch).clamp(15.0, 60.0).to_radians(),
        fov: half.atan() * 2.0,
    }
}

/// 움직이는 엔티티는 `walk_side` 같은 이름을 찾고, 없으면 덜 자세한 이름으로 물러섭니다.
fn pick_anim<'a>(
    sheet: &'a SheetDef,
    sprite: &Sprite,
    motion: Option<MotionPose>,
    ambient_clock: f32,
) -> (&'a AnimDef, bool, f32) {
    let fallback = || sheet.anims.values().next().expect("불러올 때 확인했습니다");
    let Some(motion) = motion else {
        let anim = sheet.anims.get(&sprite.anim).unwrap_or_else(fallback);
        return (anim, sprite.flip, ambient_clock);
    };
    let (direction, left) = match motion.facing {
        Facing::Down => ("down", false),
        Facing::Up => ("up", false),
        Facing::Right => ("side", false),
        Facing::Left => ("side", true),
    };
    let state = if motion.walking { "walk" } else { "idle" };
    let names = [
        format!("{state}_{direction}"),
        format!("idle_{direction}"),
        state.to_owned(),
        sprite.anim.clone(),
    ];
    let anim = names.iter().find_map(|name| sheet.anims.get(name)).unwrap_or_else(fallback);
    (anim, left != sprite.flip, motion.clock)
}

/// 불꽃처럼 불규칙한 밝기. 주기가 다른 파동을 겹쳐 반복이 드러나지 않게 합니다.
fn flicker(time: f32, phase: f32, amount: f32) -> f32 {
    let t = time + phase;
    let wave = (t * 9.1).sin() * 0.45 + (t * 13.7 + 1.3).sin() * 0.3 + (t * 4.3).sin() * 0.25;
    1.0 - amount * 0.35 * (wave * 0.5 + 0.5)
}

/// 입자는 상태를 저장하지 않고 시간에서 바로 계산합니다. 그래서 언제 찍어도 같은 그림이 나옵니다.
fn emit(emitter: &Emitter, origin: Vec3, time: f32, phase: f32, out: &mut Vec<Particle>) {
    let color = emitter.color.linear();
    let area = Vec3::from_array(emitter.area);
    for i in 0..emitter.count {
        let random =
            |salt: f32| fract((phase * 7.31 + f32::from(i) * 12.9898 + salt).sin() * 43_758.547);
        let spread = Vec3::new(random(1.0) - 0.5, 0.0, random(2.0) - 0.5) * area;
        match emitter.kind {
            EmitterKind::Ember => {
                let life = fract(time * (0.25 + 0.2 * random(3.0)) + random(4.0));
                let sway = (time * 2.0 + random(5.0) * 9.0).sin() * 0.12 * life;
                out.push(Particle {
                    kind: ParticleKind::Glow,
                    center: origin + spread + Vec3::new(sway, life * area.y, 0.0),
                    size: 0.0625 * (1.2 - life * 0.6),
                    color: color * 4.0,
                    alpha: (1.0 - life) * (life * 8.0).min(1.0),
                });
            }
            EmitterKind::Firefly => {
                let drift = Vec3::new(
                    (time * 0.31 + random(3.0) * 9.0).sin() * 0.8,
                    (random(4.0) + (time * 0.43 + random(5.0) * 9.0).sin() * 0.15) * area.y,
                    (time * 0.27 + random(6.0) * 9.0).cos() * 0.8,
                );
                let blink = ((time * (0.8 + random(7.0)) + random(8.0) * 6.3).sin() - 0.1).max(0.0);
                out.push(Particle {
                    kind: ParticleKind::Glow,
                    center: origin + spread + drift + Vec3::Y * 0.3,
                    size: 0.07,
                    color: color * 6.0,
                    alpha: blink,
                });
            }
            EmitterKind::Smoke => {
                let life = fract(time * 0.12 + f32::from(i) / f32::from(emitter.count.max(1)));
                let lean = life * life * 0.8 + (time * 0.7 + random(3.0) * 6.0).sin() * 0.08 * life;
                out.push(Particle {
                    kind: ParticleKind::Smoke,
                    center: origin + spread + Vec3::new(lean, life * area.y, 0.0),
                    size: 0.2 + life * 0.55,
                    color,
                    alpha: 0.35 * (1.0 - life) * (life * 6.0).min(1.0),
                });
            }
        }
    }
}

fn fract(v: f32) -> f32 {
    v - v.floor()
}

/// 엔티티마다 다른 0~10 값. 불꽃과 나무가 똑같이 움직이지 않게 합니다.
fn hash(id: &str) -> f32 {
    let h = id.bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    (h % 10_000) as f32 / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(names: &[&str]) -> SheetDef {
        let anims = names
            .iter()
            .enumerate()
            .map(|(i, n)| ((*n).to_owned(), AnimDef { frames: vec![i as u32], fps: 1.0 }))
            .collect();
        SheetDef {
            image: "x.png".into(),
            frame: [16, 16],
            pixels_per_unit: 16.0,
            glow: vec![],
            anims,
        }
    }

    #[test]
    fn animation_falls_back_to_a_less_specific_name() {
        let sprite: Sprite = serde_json::from_str(r#"{"sheet": "x.json"}"#).unwrap();
        let motion = |facing| Some(MotionPose { walking: true, facing, clock: 0.0 });

        let full = sheet(&["idle", "walk_side", "walk_up"]);
        let (anim, flip, _) = pick_anim(&full, &sprite, motion(Facing::Left), 0.0);
        assert_eq!((anim.frames[0], flip), (1, true));

        let simple = sheet(&["idle"]);
        let (anim, flip, _) = pick_anim(&simple, &sprite, motion(Facing::Down), 0.0);
        assert_eq!((anim.frames[0], flip), (0, false));
    }

    #[test]
    fn flicker_never_brightens() {
        for i in 0..500 {
            let v = flicker(i as f32 * 0.03, 2.0, 1.0);
            assert!((0.6..=1.0).contains(&v), "{v}");
        }
    }
}
