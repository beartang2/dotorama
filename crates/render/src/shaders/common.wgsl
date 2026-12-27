// 모든 셰이더가 공유하는 값. Rust 쪽 짝은 uniforms.rs입니다.

struct Globals {
    view_proj: mat4x4f,
    sun_view_proj: mat4x4f,
    lamp_view_proj: array<mat4x4f, 4>,
    // xyz = 카메라 위치, w = 시간(초)
    camera: vec4f,
    // xyz = 해를 향하는 방향, w = 점 조명 개수
    sun_dir: vec4f,
    // rgb = 해 색 × 세기, w = 해 그림자 맵 1픽셀의 실제 크기
    sun_color: vec4f,
    sky: vec4f,
    ground: vec4f,
    // rgb = 색, w = 짙기
    fog: vec4f,
    // x = 안개 시작 거리, yz = 지형 크기(칸)
    fog_range: vec4f,
}

struct PointLight {
    position: vec3f,
    radius: f32,
    color: vec3f,
    // 음수 = 그림자 없음, 0 = 지형 그림자만, 1~4 = 스프라이트 그림자 맵 번호 + 1
    shadow: f32,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var<uniform> lights: array<PointLight, 64>;
@group(0) @binding(2) var height_map: texture_2d<f32>;
@group(0) @binding(3) var sun_shadow: texture_depth_2d;
@group(0) @binding(4) var lamp_shadow: texture_depth_2d_array;
@group(0) @binding(5) var shadow_sampler: sampler_comparison;
@group(0) @binding(6) var texel_sampler: sampler;
