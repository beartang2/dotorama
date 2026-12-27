// 화면 효과: 피사계 심도 → 블룸 → 톤 매핑

// passes/post.rs의 BLOOM_LEVELS와 같아야 합니다.
const BLOOM_LEVELS: f32 = 5.0;

struct PostParams {
    // x = near, y = far, z = 초점 거리, w = 선명한 범위
    lens: vec4f,
    // x = 최대 흐림 반경(절반 해상도 픽셀), y = 흐림이 최대가 되는 거리, z = 블룸 세기, w = 노출
    amount: vec4f,
    // x = 채도, y = 비네트, z = 1이면 셰이더에서 sRGB로 변환, w = 시간
    grade: vec4f,
}

@group(0) @binding(0) var<uniform> post: PostParams;
@group(0) @binding(1) var linear_sampler: sampler;
@group(1) @binding(0) var source: texture_2d<f32>;
@group(2) @binding(0) var scene_depth: texture_depth_multisampled_2d;
@group(3) @binding(0) var blurred: texture_2d<f32>;
@group(3) @binding(1) var bloom: texture_2d<f32>;

struct ScreenOut {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn vs_screen(@builtin(vertex_index) vertex: u32) -> ScreenOut {
    let uv = vec2f(f32((vertex << 1u) & 2u), f32(vertex & 2u));
    var out: ScreenOut;
    out.uv = uv;
    out.clip = vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
    return out;
}

// 흐림 정도 -1(가까움)~1(멂). 0이면 선명
fn blur_amount(uv: vec2f) -> f32 {
    let size = vec2f(textureDimensions(scene_depth));
    let depth = textureLoad(scene_depth, vec2i(min(uv * size, size - 1.0)), 0);
    let near = post.lens.x;
    let far = post.lens.y;
    let distance = near * far / (far - depth * (far - near));
    let off = distance - post.lens.z;
    return sign(off) * saturate((abs(off) - post.lens.w) / post.amount.y);
}

@fragment
fn fs_prefilter(in: ScreenOut) -> @location(0) vec4f {
    // 아주 밝은 점 하나가 흐림 원을 지배하지 않게 눌러 둡니다.
    let color = min(textureSampleLevel(source, linear_sampler, in.uv, 0.0).rgb, vec3f(12.0));
    return vec4f(color, blur_amount(in.uv));
}

// 황금각 나선으로 주변을 모읍니다. 앞에 있는 선명한 물체의 색이 뒤로 번지지 않게,
// 뒤쪽 표본의 크기는 가운데 픽셀의 두 배까지만 인정합니다.
@fragment
fn fs_gather(in: ScreenOut) -> @location(0) vec4f {
    let texel = 1.0 / vec2f(textureDimensions(source));
    let limit = post.amount.x;
    let center = textureSampleLevel(source, linear_sampler, in.uv, 0.0);
    let center_size = abs(center.a) * limit;
    var color = center.rgb;
    var total = 1.0;
    var foreground = 0.0;
    var radius = 1.0;
    var direction = vec2f(1.0, 0.0);
    let turn = mat2x2f(-0.7373688, 0.6754903, -0.6754903, -0.7373688);
    for (var i = 0; i < 56; i++) {
        if radius >= limit {
            break;
        }
        let tap = textureSampleLevel(source, linear_sampler, in.uv + direction * texel * radius, 0.0);
        var size = abs(tap.a) * limit;
        if tap.a > center.a {
            size = min(size, center_size * 2.0);
        }
        let weight = smoothstep(radius - 0.5, radius + 0.5, size);
        color += mix(color / total, tap.rgb, weight);
        total += 1.0;
        foreground += weight * step(tap.a, -0.01);
        direction = turn * direction;
        radius += 1.3 / radius;
    }
    return vec4f(color / total, saturate(foreground / total * 2.0));
}

// Jimenez(2014)의 13점 축소. 겹치는 네모 다섯 개의 평균이라 작은 불빛이 깜빡이지 않습니다.
@fragment
fn fs_bloom_down(in: ScreenOut) -> @location(0) vec4f {
    let t = 1.0 / vec2f(textureDimensions(source));
    var sum = tap(in.uv) * 0.125;
    sum += (tap(in.uv + t * vec2f(-1.0, -1.0)) + tap(in.uv + t * vec2f(1.0, -1.0))
        + tap(in.uv + t * vec2f(-1.0, 1.0)) + tap(in.uv + t * vec2f(1.0, 1.0))) * 0.125;
    sum += (tap(in.uv + t * vec2f(0.0, -2.0)) + tap(in.uv + t * vec2f(-2.0, 0.0))
        + tap(in.uv + t * vec2f(2.0, 0.0)) + tap(in.uv + t * vec2f(0.0, 2.0))) * 0.0625;
    sum += (tap(in.uv + t * vec2f(-2.0, -2.0)) + tap(in.uv + t * vec2f(2.0, -2.0))
        + tap(in.uv + t * vec2f(-2.0, 2.0)) + tap(in.uv + t * vec2f(2.0, 2.0))) * 0.03125;
    return vec4f(sum, 1.0);
}

fn tap(uv: vec2f) -> vec3f {
    return textureSampleLevel(source, linear_sampler, uv, 0.0).rgb;
}

// 3×3 텐트 확대. 위 단계에 더해집니다.
@fragment
fn fs_bloom_up(in: ScreenOut) -> @location(0) vec4f {
    let t = 1.0 / vec2f(textureDimensions(source));
    var sum = tap(in.uv) * 4.0;
    sum += (tap(in.uv + t * vec2f(-1.0, 0.0)) + tap(in.uv + t * vec2f(1.0, 0.0))
        + tap(in.uv + t * vec2f(0.0, -1.0)) + tap(in.uv + t * vec2f(0.0, 1.0))) * 2.0;
    sum += tap(in.uv + t * vec2f(-1.0, -1.0)) + tap(in.uv + t * vec2f(1.0, -1.0))
        + tap(in.uv + t * vec2f(-1.0, 1.0)) + tap(in.uv + t * vec2f(1.0, 1.0));
    return vec4f(sum / 16.0, 1.0);
}

// Khronos PBR Neutral. 0.8 정도까지는 도트 팔레트 색을 그대로 둡니다.
fn tone_map(input: vec3f) -> vec3f {
    let start = 0.8 - 0.04;
    let desaturation = 0.15;
    let x = min(input.r, min(input.g, input.b));
    let offset = select(0.04, x - 6.25 * x * x, x < 0.08);
    let color = input - offset;
    let peak = max(color.r, max(color.g, color.b));
    if peak < start {
        return color;
    }
    let d = 1.0 - start;
    let new_peak = 1.0 - d * d / (peak + d - start);
    let g = 1.0 - 1.0 / (desaturation * (peak - new_peak) + 1.0);
    return mix(color * new_peak / peak, vec3f(new_peak), g);
}

fn to_srgb(c: vec3f) -> vec3f {
    return select(1.055 * pow(c, vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308));
}

// 어두운 하늘에 띠가 생기지 않게 하는 작은 잡음
fn noise(at: vec2f) -> f32 {
    return fract(52.9829189 * fract(dot(at, vec2f(0.06711056, 0.00583715))));
}

@fragment
fn fs_final(in: ScreenOut) -> @location(0) vec4f {
    let sharp = textureSampleLevel(source, linear_sampler, in.uv, 0.0).rgb;
    let soft = textureSampleLevel(blurred, linear_sampler, in.uv, 0.0);
    let own = smoothstep(0.02, 0.25, abs(blur_amount(in.uv)));
    let amount = select(0.0, max(own, soft.a), post.amount.x > 0.5);
    var color = mix(sharp, soft.rgb, amount);
    let glow = textureSampleLevel(bloom, linear_sampler, in.uv, 0.0).rgb / BLOOM_LEVELS;
    color = mix(color, glow, post.amount.z);

    let centered = in.uv * 2.0 - 1.0;
    color *= post.amount.w * (1.0 - post.grade.y * smoothstep(0.5, 1.9, dot(centered, centered)));
    let gray = dot(color, vec3f(0.2126, 0.7152, 0.0722));
    color = max(mix(vec3f(gray), color, post.grade.x), vec3f(0.0));
    color = saturate(tone_map(color));
    let grain = (noise(in.clip.xy) - 0.5) / 255.0;
    if post.grade.z > 0.5 {
        return vec4f(to_srgb(color) + grain, 1.0);
    }
    return vec4f(color + grain * 0.5, 1.0);
}
