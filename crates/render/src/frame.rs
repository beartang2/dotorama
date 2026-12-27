use bytemuck::{Pod, Zeroable};
use glam::camera::rh::proj::directx::{orthographic, perspective};
use glam::camera::rh::view::look_at_mat4;
use glam::{Mat4, Vec2, Vec3, Vec4};

use crate::passes::shadow::ShadowPass;
use crate::uniforms::{Globals, LightRaw, ShadowView};

/// 한 프레임에 계산하는 점 조명 최대 개수. 넘으면 카메라에서 먼 것부터 뺍니다.
pub const MAX_LIGHTS: usize = 64;
/// 스프라이트 그림자를 만드는 점 조명 최대 개수
pub const LAMP_SHADOWS: usize = 4;

/// 등불이 아래를 비추는 그림자 맵의 시야각
const LAMP_FOV: f32 = 150.0;

/// 한 프레임을 그리는 데 필요한 모든 것
#[derive(Clone, Debug)]
pub struct FrameInput {
    pub camera: CameraView,
    pub time: f32,
    /// 해를 향하는 방향
    pub sun_direction: Vec3,
    /// 선형 RGB × 세기
    pub sun_color: Vec3,
    pub sky: Vec3,
    pub ground: Vec3,
    pub fog_color: Vec3,
    pub fog_density: f32,
    pub fog_start: f32,
    pub post: PostSettings,
    pub lights: Vec<PointLight>,
    pub sprites: Vec<SpriteInstance>,
    pub particles: Vec<Particle>,
}

/// 항상 -Z 쪽을 보며 내려다보는 카메라
#[derive(Clone, Copy, Debug)]
pub struct CameraView {
    pub focus: Vec3,
    pub distance: f32,
    /// 라디안
    pub pitch: f32,
    /// 세로 시야각(라디안)
    pub fov: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct PostSettings {
    pub blur: f32,
    pub focus_range: f32,
    pub bloom: f32,
    pub exposure: f32,
    pub saturation: f32,
    pub vignette: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct PointLight {
    pub position: Vec3,
    pub radius: f32,
    /// 선형 RGB × 세기
    pub color: Vec3,
    pub shadows: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct SpriteInstance {
    pub sheet: usize,
    /// 발밑 가운데
    pub feet: Vec3,
    pub size: Vec2,
    /// [u0, v0, u1, v1]. u0과 u1을 바꾸면 좌우가 뒤집힙니다.
    pub uv: [f32; 4],
    /// 선형 RGB
    pub tint: Vec3,
    pub sway: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub kind: ParticleKind,
    pub center: Vec3,
    pub size: f32,
    /// 선형 RGB. 1보다 크면 번집니다.
    pub color: Vec3,
    pub alpha: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParticleKind {
    /// 바닥에 누운 부드러운 그늘
    Shade,
    /// 뒤를 가리는 연기
    Smoke,
    /// 뒤에 더해지는 빛
    Glow,
}

impl CameraView {
    pub fn eye(&self) -> Vec3 {
        self.focus + Vec3::new(0.0, self.pitch.sin(), self.pitch.cos()) * self.distance
    }

    pub(crate) fn planes(&self) -> (f32, f32) {
        ((self.distance * 0.1).max(0.1), self.distance * 4.0 + 60.0)
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let (near, far) = self.planes();
        perspective(self.fov, aspect, near, far) * look_at_mat4(self.eye(), self.focus, Vec3::Y)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SpriteRaw {
    pub feet: Vec3,
    pub sway: f32,
    pub size: Vec2,
    pub uv: [f32; 4],
    pub tint: Vec3,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct ParticleRaw {
    pub center: Vec3,
    pub size: f32,
    pub color: [f32; 4],
    pub flat: f32,
}

/// 그래픽 카드에 올릴 모양으로 정리한 프레임
pub struct Prepared {
    pub globals: Globals,
    pub lights: Vec<LightRaw>,
    /// 0번은 해, 나머지는 등불
    pub shadow_views: Vec<ShadowView>,
    pub sprites: Vec<SpriteRaw>,
    /// (시트 번호, 인스턴스 범위)
    pub batches: Vec<(usize, std::ops::Range<u32>)>,
    pub particles: Vec<ParticleRaw>,
    /// 종류별 끝 위치: 그늘, 연기, 빛
    pub particle_ends: [u32; 3],
    pub clear: Vec3,
}

impl FrameInput {
    pub(crate) fn prepare(&self, size: [u32; 2], sheets: usize, shadow: &ShadowPass) -> Prepared {
        let eye = self.camera.eye();
        let (sun_view, sun_texel) = self.sun_view(shadow.sun_size());
        let mut shadow_views = vec![ShadowView {
            view_proj: sun_view,
            light: self.sun_direction.extend(0.0),
            extra: Vec4::new(self.time, 0.0, 0.0, 0.0),
        }];

        let mut nearest: Vec<_> = self.lights.iter().collect();
        nearest.sort_by(|a, b| {
            let gap = |l: &PointLight| l.position.distance_squared(self.camera.focus);
            gap(a).total_cmp(&gap(b))
        });
        nearest.truncate(MAX_LIGHTS);
        let mut lamp_view_proj = [Mat4::IDENTITY; LAMP_SHADOWS];
        let mut used = 0;
        let lights: Vec<_> = nearest
            .iter()
            .map(|light| {
                let slot = if !light.shadows {
                    -1.0
                } else if used < LAMP_SHADOWS {
                    let view = lamp_view(light);
                    lamp_view_proj[used] = view;
                    shadow_views.push(ShadowView {
                        view_proj: view,
                        light: light.position.extend(1.0),
                        extra: Vec4::new(self.time, 0.0, 0.0, 0.0),
                    });
                    used += 1;
                    used as f32
                } else {
                    0.0
                };
                LightRaw {
                    position: light.position,
                    radius: light.radius,
                    color: light.color,
                    shadow: slot,
                }
            })
            .collect();

        let mut order: Vec<_> = self.sprites.iter().filter(|s| s.sheet < sheets).collect();
        order.sort_by_key(|s| s.sheet);
        // 내려다보면 세로가 cos만큼 눌려 보이므로, 그만큼 늘려 도트가 정사각형으로 보이게 합니다.
        let stretch = 1.0 / self.camera.pitch.cos().max(0.4);
        let sprites: Vec<_> = order
            .iter()
            .map(|s| SpriteRaw {
                feet: s.feet,
                sway: s.sway,
                size: s.size * Vec2::new(1.0, stretch),
                uv: s.uv,
                tint: s.tint,
            })
            .collect();
        let mut batches: Vec<(usize, std::ops::Range<u32>)> = Vec::new();
        for (i, sprite) in order.iter().enumerate() {
            let i = i as u32;
            match batches.last_mut() {
                Some((sheet, range)) if *sheet == sprite.sheet => range.end = i + 1,
                _ => batches.push((sprite.sheet, i..i + 1)),
            }
        }

        let mut by_kind: Vec<_> = self.particles.iter().collect();
        by_kind.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.center.z.total_cmp(&b.center.z)));
        let end = |kind| by_kind.partition_point(|p| p.kind <= kind) as u32;
        let particle_ends = [ParticleKind::Shade, ParticleKind::Smoke, ParticleKind::Glow].map(end);
        let particles = by_kind
            .iter()
            .map(|p| ParticleRaw {
                center: p.center,
                size: p.size,
                color: p.color.extend(p.alpha).to_array(),
                flat: f32::from(u8::from(p.kind == ParticleKind::Shade)),
            })
            .collect();

        Prepared {
            globals: Globals {
                view_proj: self.camera.view_proj(size[0] as f32 / size[1] as f32),
                sun_view_proj: sun_view,
                lamp_view_proj,
                camera: eye.extend(self.time),
                sun_dir: self.sun_direction.extend(lights.len() as f32),
                sun_color: self.sun_color.extend(sun_texel),
                sky: self.sky.extend(0.0),
                ground: self.ground.extend(0.0),
                fog: self.fog_color.extend(self.fog_density),
                // 지형 크기는 ScenePass가 채웁니다.
                fog_range: Vec4::new(self.fog_start, 0.0, 0.0, 0.0),
            },
            lights,
            shadow_views,
            sprites,
            batches,
            particles,
            particle_ends,
            clear: self.fog_color,
        }
    }

    /// 해 그림자 맵이 볼 영역. 카메라가 움직여도 그림자 가장자리가 떨리지 않게 픽셀 단위로 맞춥니다.
    fn sun_view(&self, resolution: u32) -> (Mat4, f32) {
        let half = (self.camera.distance * 1.05).clamp(8.0, 40.0);
        let texel = half * 2.0 / resolution as f32;
        let up = if self.sun_direction.y > 0.99 { Vec3::NEG_Z } else { Vec3::Y };
        // 화면 위쪽(먼 쪽)이 더 넓게 보이므로 중심을 조금 뒤로 옮깁니다.
        let center = self.camera.focus - Vec3::Z * half * 0.25;
        let rotation = look_at_mat4(Vec3::ZERO, -self.sun_direction, up);
        let mut origin = rotation.transform_point3(center);
        origin.x = (origin.x / texel).round() * texel;
        origin.y = (origin.y / texel).round() * texel;
        let projection = orthographic(
            origin.x - half,
            origin.x + half,
            origin.y - half,
            origin.y + half,
            -origin.z - 60.0,
            -origin.z + 60.0,
        );
        (projection * rotation, texel)
    }
}

fn lamp_view(light: &PointLight) -> Mat4 {
    let reach = light.radius.max(1.0);
    perspective(LAMP_FOV.to_radians(), 1.0, 0.05, reach)
        * look_at_mat4(light.position, light.position - Vec3::Y, Vec3::NEG_Z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_looks_at_its_focus() {
        let camera =
            CameraView { focus: Vec3::new(3.0, 1.0, 5.0), distance: 10.0, pitch: 0.5, fov: 0.5 };
        let center = camera.view_proj(1.5).project_point3(camera.focus);
        assert!(center.x.abs() < 1e-5 && center.y.abs() < 1e-5, "{center}");
        assert!((0.0..1.0).contains(&center.z));
        let right = camera.view_proj(1.5).project_point3(camera.focus + Vec3::X);
        assert!(right.x > 0.0, "+X는 화면 오른쪽");
        let front = camera.view_proj(1.5).project_point3(camera.focus + Vec3::Z);
        assert!(front.y < 0.0, "+Z는 화면 아래쪽");
    }

    #[test]
    fn ground_under_a_lamp_is_inside_its_shadow_map() {
        let light = PointLight {
            position: Vec3::new(4.0, 2.0, 4.0),
            radius: 6.0,
            color: Vec3::ONE,
            shadows: true,
        };
        let at = lamp_view(&light).project_point3(Vec3::new(6.0, 0.0, 3.0));
        assert!(at.x > 0.0 && at.x < 1.0 && at.y > 0.0 && at.y < 1.0, "{at}");
        assert!(at.z > 0.0 && at.z < 1.0);
    }
}
