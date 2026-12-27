struct Surface {
    position: vec3f,
    normal: vec3f,
    albedo: vec3f,
    // 구석이 어두워지는 정도. 1이면 트인 곳
    openness: f32,
    // 빛이 옆과 뒤로 감싸 도는 정도. 얇은 스프라이트가 새까매지지 않게 합니다.
    wrap: f32,
    // 그림자를 검사할 위치
    shadow_point: vec3f,
    // 1이면 스프라이트 그림자 맵도 봅니다. 스프라이트는 자기 그림자에 가려지므로 0
    sprite_shadows: f32,
}

fn diffuse(normal: vec3f, to_light: vec3f, wrap: f32) -> f32 {
    return saturate((dot(normal, to_light) + wrap) / (1.0 + wrap));
}

fn sun_visibility(position: vec3f, normal: vec3f) -> f32 {
    // 비스듬한 면일수록 더 띄워 줄무늬 그림자를 막습니다.
    let slope = 1.0 - saturate(dot(normal, globals.sun_dir.xyz));
    let lifted = position + normal * globals.sun_color.w * (1.0 + 2.0 * slope);
    let clip = globals.sun_view_proj * vec4f(lifted, 1.0);
    let uv = clip.xy * vec2f(0.5, -0.5) + 0.5;
    if any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) || clip.z > 1.0 {
        return 1.0;
    }
    let texel = 1.0 / vec2f(textureDimensions(sun_shadow));
    var sum = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = vec2f(f32(x), f32(y)) * texel * 1.25;
            sum += textureSampleCompareLevel(sun_shadow, shadow_sampler, uv + offset, clip.z - 0.0006);
        }
    }
    return sum / 9.0;
}

// 땅의 한 점에서 등불까지 격자를 한 칸씩 따라가며, 지형이 시선을 가리는지 봅니다.
// Amanatides & Woo (1987)의 2차원 형태입니다.
fn terrain_visibility(start: vec3f, target_point: vec3f) -> f32 {
    let ray = target_point - start;
    var cell = vec2i(floor(start.xz));
    let last = vec2i(floor(target_point.xz));
    let step_dir = vec2i(sign(ray.xz));
    let inv = 1.0 / max(abs(ray.xz), vec2f(1e-6));
    let ahead = select(start.xz - floor(start.xz), ceil(start.xz) - start.xz, ray.xz > vec2f(0.0));
    var next = ahead * inv;
    var t = 0.0;
    let size = vec2i(globals.fog_range.yz);
    for (var i = 0; i < 48; i++) {
        let leave = min(min(next.x, next.y), 1.0);
        if all(cell >= vec2i(0)) && all(cell < size) {
            let ground = textureLoad(height_map, cell, 0).r;
            let lowest = start.y + ray.y * select(leave, t, ray.y >= 0.0);
            if lowest < ground - 0.001 {
                return 0.0;
            }
        }
        if leave >= 1.0 || all(cell == last) {
            break;
        }
        if next.x < next.y {
            cell.x += step_dir.x;
            next.x += inv.x;
        } else {
            cell.y += step_dir.y;
            next.y += inv.y;
        }
        t = leave;
    }
    return 1.0;
}

// 등불에서 아래를 내려다본 그림자 맵. 스프라이트만 들어 있습니다.
fn lamp_sprite_visibility(slot: i32, position: vec3f) -> f32 {
    let clip = globals.lamp_view_proj[slot] * vec4f(position, 1.0);
    if clip.w <= 0.0 {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    let uv = ndc.xy * vec2f(0.5, -0.5) + 0.5;
    let edge = max(abs(ndc.x), abs(ndc.y));
    if edge >= 1.0 {
        return 1.0;
    }
    let texel = 1.0 / vec2f(textureDimensions(lamp_shadow));
    var sum = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = vec2f(f32(x), f32(y)) * texel * 1.5;
            sum += textureSampleCompareLevel(lamp_shadow, shadow_sampler, uv + offset, slot, ndc.z - 0.0004);
        }
    }
    return mix(sum / 9.0, 1.0, smoothstep(0.85, 1.0, edge));
}

fn falloff(distance_sq: f32, radius: f32) -> f32 {
    let ratio = distance_sq / (radius * radius);
    let window = saturate(1.0 - ratio * ratio);
    return window * window / (distance_sq + 1.0);
}

fn direct_light(s: Surface) -> vec3f {
    var total = vec3f(0.0);
    let sun = diffuse(s.normal, globals.sun_dir.xyz, s.wrap);
    if sun > 0.0 {
        total += globals.sun_color.rgb * sun * sun_visibility(s.shadow_point, s.normal);
    }
    let count = i32(globals.sun_dir.w);
    for (var i = 0; i < count; i++) {
        let light = lights[i];
        let gap = light.position - s.position;
        let distance_sq = dot(gap, gap);
        if distance_sq >= light.radius * light.radius {
            continue;
        }
        let amount = diffuse(s.normal, gap / sqrt(distance_sq), s.wrap) * falloff(distance_sq, light.radius);
        if amount <= 0.0005 {
            continue;
        }
        var visible = 1.0;
        if light.shadow >= 0.0 {
            visible = terrain_visibility(s.shadow_point + s.normal * 0.03, light.position);
            if visible > 0.0 && light.shadow >= 1.0 && s.sprite_shadows > 0.0 {
                visible = lamp_sprite_visibility(i32(light.shadow) - 1, s.shadow_point);
            }
        }
        total += light.color * amount * visible;
    }
    return total;
}

fn lit(s: Surface) -> vec3f {
    let bounce = indirect_light(s.position, s.normal) * s.openness;
    // 직사광에도 구석 어두움을 조금 섞어 블록 사이 틈이 살아납니다.
    return s.albedo * (bounce + direct_light(s) * mix(0.75, 1.0, s.openness));
}

// 카메라와 물체 사이의 안개. 등불 주위 안개는 빛을 받아 뿌옇게 빛납니다.
fn apply_fog(color: vec3f, position: vec3f) -> vec3f {
    let to_surface = position - globals.camera.xyz;
    let distance = length(to_surface);
    let ray = to_surface / distance;
    let density = globals.fog.w;
    let amount = 1.0 - exp(-max(distance - globals.fog_range.x, 0.0) * density);
    var glow = vec3f(0.0);
    let count = i32(globals.sun_dir.w);
    for (var i = 0; i < count; i++) {
        let light = lights[i];
        let q = globals.camera.xyz - light.position;
        let b = dot(ray, q);
        let c = dot(q, q);
        // 시선이 빛 옆을 스치는 거리. 0.35보다 가까우면 눈부심이 무한대로 가지 않게 막습니다.
        let miss_sq = max(c - b * b, 0.12);
        if miss_sq > light.radius * light.radius {
            continue;
        }
        let s = inverseSqrt(miss_sq);
        let along = s * (atan((distance + b) * s) - atan(b * s));
        let window = saturate(1.0 - miss_sq / (light.radius * light.radius));
        glow += light.color * along * window * window;
    }
    return mix(color, globals.fog.rgb, amount) + glow * min(density, 0.08) * 0.16;
}
