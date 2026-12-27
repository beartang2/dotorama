//! 셰이더와 주고받는 값의 메모리 모양. 짝은 shaders/common.wgsl과 shaders/post.wgsl입니다.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Globals {
    pub view_proj: Mat4,
    pub sun_view_proj: Mat4,
    pub lamp_view_proj: [Mat4; 4],
    pub camera: Vec4,
    pub sun_dir: Vec4,
    pub sun_color: Vec4,
    pub sky: Vec4,
    pub ground: Vec4,
    pub fog: Vec4,
    pub fog_range: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct LightRaw {
    pub position: Vec3,
    pub radius: f32,
    pub color: Vec3,
    pub shadow: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct ShadowView {
    pub view_proj: Mat4,
    pub light: Vec4,
    pub extra: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct PostParams {
    pub lens: Vec4,
    pub amount: Vec4,
    pub grade: Vec4,
}
