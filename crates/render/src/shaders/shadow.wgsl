// 그림자 맵. 깊이만 기록합니다.

struct ShadowView {
    view_proj: mat4x4f,
    // xyz = 광원 위치(등불) 또는 방향(해), w = 1이면 위치
    light: vec4f,
    // x = 시간
    extra: vec4f,
}

@group(0) @binding(0) var<uniform> shadow_view: ShadowView;
@group(1) @binding(0) var sheet_color: texture_2d<f32>;

@vertex
fn vs_world_shadow(@location(0) position: vec3f) -> @builtin(position) vec4f {
    return shadow_view.view_proj * vec4f(position, 1.0);
}

struct SpriteIn {
    @builtin(vertex_index) vertex: u32,
    @location(0) feet: vec3f,
    @location(1) sway: f32,
    @location(2) size: vec2f,
    @location(3) uv: vec4f,
    @location(4) tint: vec3f,
}

struct ShadowOut {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn vs_sprite_shadow(in: SpriteIn) -> ShadowOut {
    let c = vec2f(f32(in.vertex & 1u), f32(in.vertex >> 1u));
    // 빛을 정면으로 보게 돌려야 옆에서 비춰도 그림자가 실선처럼 얇아지지 않습니다.
    let toward = shadow_view.light.xz - in.feet.xz * shadow_view.light.w;
    let forward = normalize(toward + vec2f(0.0, 1e-4));
    let right = vec3f(forward.y, 0.0, -forward.x);
    let phase = in.feet.x * 0.7 + in.feet.z * 1.3;
    let time = shadow_view.extra.x;
    let wind = (sin(time * 1.4 + phase) + 0.5 * sin(time * 3.1 + phase * 2.0)) * in.sway * c.y * c.y;
    let x = (c.x - 0.5) * in.size.x;
    let position = in.feet + right * x + vec3f(wind, c.y * in.size.y, 0.0);
    var out: ShadowOut;
    out.clip = shadow_view.view_proj * vec4f(position, 1.0);
    out.uv = vec2f(mix(in.uv.x, in.uv.z, c.x), mix(in.uv.w, in.uv.y, c.y));
    return out;
}

@fragment
fn fs_sprite_shadow(in: ShadowOut) {
    let size = vec2f(textureDimensions(sheet_color));
    let texel = vec2i(min(in.uv * size, size - 1.0));
    if textureLoad(sheet_color, texel, 0).a < 0.5 {
        discard;
    }
}
