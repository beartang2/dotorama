// 지형과 지붕. 물도 여기서 그립니다.

@group(1) @binding(0) var tiles: texture_2d_array<f32>;

struct WorldIn {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) layer: u32,
    @location(4) openness: f32,
    @location(5) water: f32,
}

struct WorldOut {
    @builtin(position) clip: vec4f,
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) @interpolate(flat) layer: u32,
    @location(4) openness: f32,
    @location(5) @interpolate(flat) water: f32,
}

@vertex
fn vs_world(in: WorldIn) -> WorldOut {
    var out: WorldOut;
    out.clip = globals.view_proj * vec4f(in.position, 1.0);
    out.position = in.position;
    out.normal = in.normal;
    out.uv = in.uv;
    out.layer = in.layer;
    out.openness = in.openness;
    out.water = in.water;
    return out;
}

// 알파는 투명도가 아니라 "빛나지 않는 정도"입니다.
fn tile_color(uv: vec2f, layer: u32, dx: vec2f, dy: vec2f) -> vec4f {
    let size = vec2f(textureDimensions(tiles));
    let footprint = (abs(dx) + abs(dy)) * size;
    return textureSampleGrad(tiles, texel_sampler, texel_uv(uv, size, footprint), layer, dx, dy);
}

// 물결은 도트 격자에 맞춰 계산해 물도 도트처럼 보이게 합니다.
fn wave_normal(at: vec2f, time: f32) -> vec3f {
    let a = sin(at.x * 2.1 + time * 1.3 + sin(at.y * 1.7 + time * 0.6) * 1.5);
    let b = sin(at.y * 3.3 - time * 1.1 + sin(at.x * 2.3 - time * 0.4) * 1.2);
    let c = sin((at.x + at.y) * 7.3 + time * 2.2);
    let d = sin(at.y * 11.0 - at.x * 4.0 - time * 2.9);
    return normalize(vec3f(a * 0.07 + c * 0.06, 1.0, b * 0.10 + c * 0.05 + d * 0.09));
}

fn is_land(cell: vec2i) -> bool {
    let size = vec2i(globals.fog_range.yz);
    if any(cell < vec2i(0)) || any(cell >= size) {
        return false;
    }
    return textureLoad(height_map, cell, 0).g < 0.5;
}

// 물가의 흰 거품. 가장 가까운 땅까지의 거리로 만듭니다.
fn shore(at: vec2f) -> f32 {
    let cell = vec2i(floor(at));
    let f = fract(at);
    var gap = 1.0;
    if is_land(cell + vec2i(-1, 0)) { gap = min(gap, f.x); }
    if is_land(cell + vec2i(1, 0)) { gap = min(gap, 1.0 - f.x); }
    if is_land(cell + vec2i(0, -1)) { gap = min(gap, f.y); }
    if is_land(cell + vec2i(0, 1)) { gap = min(gap, 1.0 - f.y); }
    return gap;
}

fn hash(n: f32) -> f32 {
    return fract(sin(n * 127.1) * 43758.547);
}

// 폭포: 세로 줄마다 다른 속도로 흘러내리는 도트
fn fall_color(in: WorldOut) -> vec3f {
    let texels = f32(textureDimensions(tiles).x);
    let column = floor((in.position.x + in.position.z) * texels * 0.5);
    let speed = 1.8 + hash(column) * 1.4;
    let along = (floor(in.position.y * texels) / texels + globals.camera.w * speed) * 1.6 + hash(column + 9.0) * 7.0;
    let segment = floor(along);
    let streak = mix(hash(column * 3.7 + segment), hash(column * 3.7 + segment + 1.0), smoothstep(0.35, 0.65, fract(along)));

    var s: Surface;
    s.position = in.position;
    s.normal = normalize(in.normal + vec3f(0.0, 0.6, 0.0));
    s.albedo = mix(vec3f(0.05, 0.17, 0.30), vec3f(0.62, 0.80, 0.90), pow(streak, 2.2) * 0.8 + 0.08);
    // 바닥에 부딪히는 곳은 하얗게 부서집니다.
    let splash = (1.0 - smoothstep(0.56, 0.72 + streak * 0.12, in.openness)) * step(in.water, 2.5);
    s.albedo = mix(s.albedo, vec3f(0.86, 0.93, 0.96), splash);
    s.openness = mix(max(in.openness, 0.8), in.openness, step(2.5, in.water));
    s.wrap = 0.5;
    s.shadow_point = in.position;
    s.sprite_shadows = 1.0;
    return lit(s);
}

fn water_color(in: WorldOut, dx: vec2f, dy: vec2f) -> vec3f {
    let texels = f32(textureDimensions(tiles).x);
    let time = globals.camera.w;
    let at = (floor(in.position.xz * texels) + 0.5) / texels;
    let normal = wave_normal(at, time);
    // 물속 바닥이 물결 따라 한 도트씩 일렁입니다.
    let shift = round(normal.xz * 10.0) / texels;
    let bed = tile_color(in.uv + shift, in.layer, dx, dy).rgb;

    var s: Surface;
    s.position = in.position;
    s.normal = vec3f(0.0, 1.0, 0.0);
    s.albedo = bed;
    s.openness = in.openness;
    s.wrap = 0.0;
    s.shadow_point = in.position;
    s.sprite_shadows = 1.0;
    var color = lit(s);

    let view = normalize(globals.camera.xyz - in.position);
    let fresnel = 0.04 + 0.96 * pow(1.0 - saturate(dot(normal, view)), 5.0);
    color = mix(color, globals.sky.rgb, saturate(fresnel * 1.6));

    // 반짝임: 해와 등불이 물결에 비친 모습
    let sun_half = normalize(view + globals.sun_dir.xyz);
    let sun_spark = pow(saturate(dot(normal, sun_half)), 220.0);
    color += globals.sun_color.rgb * sun_spark * 2.0 * sun_visibility(in.position, s.normal);
    let count = i32(globals.sun_dir.w);
    for (var i = 0; i < count; i++) {
        let light = lights[i];
        let gap = light.position - in.position;
        let distance_sq = dot(gap, gap);
        // 비친 빛은 바닥을 비추는 빛보다 멀리까지 보입니다.
        let reach = light.radius * 1.6;
        if distance_sq < reach * reach {
            let half_dir = normalize(view + gap / sqrt(distance_sq));
            let spark = pow(saturate(dot(normal, half_dir)), 160.0);
            color += light.color * spark * falloff(distance_sq, reach) * 5.0;
        }
    }

    let ripple = 0.10 + 0.05 * sin(time * 1.4 + at.x * 3.0 + at.y * 2.0);
    let gap = shore(at);
    let foam = select(0.0, 1.0, gap < ripple) + select(0.0, 0.35, gap > ripple + 0.1 && gap < ripple + 0.17);
    return mix(color, (globals.sky.rgb + direct_light(s)) * 0.75, saturate(foam) * 0.6);
}

@fragment
fn fs_world(in: WorldOut) -> @location(0) vec4f {
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    var color: vec3f;
    if in.water > 1.5 {
        color = fall_color(in);
    } else if in.water > 0.5 {
        color = water_color(in, dx, dy);
    } else {
        let tile = tile_color(in.uv, in.layer, dx, dy);
        var s: Surface;
        s.position = in.position;
        s.normal = normalize(in.normal);
        s.albedo = tile.rgb;
        s.openness = in.openness;
        s.wrap = 0.0;
        s.shadow_point = in.position;
        s.sprite_shadows = 1.0;
        color = mix(tile.rgb * 2.6, lit(s), tile.a);
    }
    return vec4f(apply_fog(color, in.position), 1.0);
}
