// 불티와 연기(카메라를 보는 네모), 발밑 그늘(바닥에 누운 원)

struct ParticleIn {
    @builtin(vertex_index) vertex: u32,
    @location(0) center: vec3f,
    @location(1) size: f32,
    @location(2) color: vec4f,
    // 0 = 네모, 1 = 바닥에 누운 부드러운 원
    @location(3) flat_blob: f32,
}

struct ParticleOut {
    @builtin(position) clip: vec4f,
    @location(0) local: vec2f,
    @location(1) @interpolate(flat) color: vec4f,
    @location(2) @interpolate(flat) flat_blob: f32,
    @location(3) position: vec3f,
}

@vertex
fn vs_particle(in: ParticleIn) -> ParticleOut {
    let local = vec2f(f32(in.vertex & 1u), f32(in.vertex >> 1u)) * 2.0 - 1.0;
    let half_size = in.size * 0.5;
    let upright = vec3f(local.x, local.y, 0.0) * half_size;
    let lying = vec3f(local.x, 0.0, local.y * 0.6) * half_size;
    var out: ParticleOut;
    out.position = in.center + select(upright, lying, in.flat_blob > 0.5);
    out.clip = globals.view_proj * vec4f(out.position, 1.0);
    out.local = local;
    out.color = in.color;
    out.flat_blob = in.flat_blob;
    return out;
}

@fragment
fn fs_particle(in: ParticleOut) -> @location(0) vec4f {
    var alpha = in.color.a;
    if in.flat_blob > 0.5 {
        let d = saturate(1.0 - length(in.local));
        alpha *= d * d * (3.0 - 2.0 * d);
        return vec4f(in.color.rgb * alpha, alpha);
    }
    return vec4f(in.color.rgb * alpha, alpha);
}
