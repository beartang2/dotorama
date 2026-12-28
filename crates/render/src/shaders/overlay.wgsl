// 화면 위에 겹치는 글자와 상자. 모든 효과가 끝난 뒤에 그리므로 흐려지거나 번지지 않습니다.

struct Screen {
    // xy = 가상 픽셀 → 클립 좌표 배율, z = 그림판 한 변, w = 1이면 출력이 sRGB 형식
    params: vec4f,
}

@group(0) @binding(0) var<uniform> screen: Screen;
@group(0) @binding(1) var atlas: texture_2d<f32>;

struct Out {
    @builtin(position) clip: vec4f,
    @location(0) source: vec2f,
    @location(1) @interpolate(flat) color: vec4f,
}

@vertex
fn vs_overlay(
    @builtin(vertex_index) vertex: u32,
    @location(0) rect: vec4f,
    @location(1) source: vec4f,
    @location(2) color: vec4f,
) -> Out {
    let c = vec2f(f32(vertex & 1u), f32(vertex >> 1u));
    let at = mix(rect.xy, rect.zw, c) * screen.params.xy;
    var out: Out;
    out.clip = vec4f(at.x - 1.0, 1.0 - at.y, 0.0, 1.0);
    out.source = mix(source.xy, source.zw, c);
    out.color = color;
    return out;
}

@fragment
fn fs_overlay(in: Out) -> @location(0) vec4f {
    // 도트를 섞지 않고 그대로 읽어 글자가 또렷합니다.
    let alpha = in.color.a * textureLoad(atlas, vec2i(in.source), 0).r;
    var rgb = in.color.rgb;
    if screen.params.w > 0.5 {
        rgb = select(pow((rgb + 0.055) / 1.055, vec3f(2.4)), rgb / 12.92, rgb <= vec3f(0.04045));
    }
    return vec4f(rgb * alpha, alpha);
}
