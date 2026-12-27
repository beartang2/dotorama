// 똑바로 선 도트 스프라이트

@group(1) @binding(0) var sheet_color: texture_2d<f32>;
@group(1) @binding(1) var sheet_normal: texture_2d<f32>;

struct SpriteIn {
    @builtin(vertex_index) vertex: u32,
    // 발밑 가운데
    @location(0) feet: vec3f,
    @location(1) sway: f32,
    @location(2) size: vec2f,
    // u0 > u1이면 좌우가 뒤집힌 것
    @location(3) uv: vec4f,
    @location(4) tint: vec3f,
}

struct SpriteOut {
    @builtin(position) clip: vec4f,
    @location(0) position: vec3f,
    @location(1) uv: vec2f,
    @location(2) @interpolate(flat) frame: vec4f,
    @location(3) @interpolate(flat) feet: vec3f,
    @location(4) @interpolate(flat) tint: vec3f,
}

fn corner(vertex: u32) -> vec2f {
    return vec2f(f32(vertex & 1u), f32(vertex >> 1u));
}

// 바람에 흔들리는 양. 밑동은 고정되고 위로 갈수록 크게 움직입니다.
fn sway_offset(feet: vec3f, sway: f32, up: f32, time: f32) -> f32 {
    let phase = feet.x * 0.7 + feet.z * 1.3;
    let wind = sin(time * 1.4 + phase) + 0.5 * sin(time * 3.1 + phase * 2.0);
    return wind * sway * up * up;
}

@vertex
fn vs_sprite(in: SpriteIn) -> SpriteOut {
    let c = corner(in.vertex);
    let x = (c.x - 0.5) * in.size.x + sway_offset(in.feet, in.sway, c.y, globals.camera.w);
    var out: SpriteOut;
    out.position = in.feet + vec3f(x, c.y * in.size.y, 0.0);
    out.clip = globals.view_proj * vec4f(out.position, 1.0);
    out.uv = vec2f(mix(in.uv.x, in.uv.z, c.x), mix(in.uv.w, in.uv.y, c.y));
    out.frame = in.uv;
    out.feet = in.feet;
    out.tint = in.tint;
    return out;
}

@fragment
fn fs_sprite(in: SpriteOut) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(sheet_color));
    let footprint = fwidth(in.uv) * size;
    let half_texel = 0.5 / size;
    let low = min(in.frame.xy, in.frame.zw) + half_texel;
    let high = max(in.frame.xy, in.frame.zw) - half_texel;
    let uv = clamp(texel_uv(in.uv, size, footprint), low, high);
    let color = textureSampleLevel(sheet_color, texel_sampler, uv, 0.0);
    if color.a < 0.05 {
        discard;
    }
    let packed = textureSampleLevel(sheet_normal, texel_sampler, uv, 0.0);
    var normal = packed.xyz * 2.0 - 1.0;
    normal.x *= sign(in.frame.z - in.frame.x);

    var s: Surface;
    s.position = in.position;
    // 살짝 위를 보게 해서 하늘빛과 높은 해를 자연스럽게 받습니다.
    s.normal = normalize(normal + vec3f(0.0, 0.4, 0.0));
    s.albedo = color.rgb * in.tint;
    s.openness = 1.0;
    s.wrap = 0.6;
    // 자기 그림자에 가려지지 않게 해 쪽으로 옮겨서 검사합니다.
    let toward_sun = normalize(globals.sun_dir.xyz * vec3f(1.0, 0.0, 1.0) + vec3f(0.0, 0.0, 1e-4));
    s.shadow_point = vec3f(in.feet.x, in.position.y, in.feet.z) + toward_sun * 0.35;
    s.sprite_shadows = 0.0;
    var lit_color = lit(s);
    // 스스로 빛나는 도트는 조명을 무시하고 1보다 밝게 해 번지게 합니다.
    lit_color = mix(lit_color, color.rgb * 3.2, packed.a);
    return vec4f(apply_fog(lit_color, in.position), color.a);
}
