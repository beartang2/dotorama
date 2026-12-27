// 안티앨리어싱 포인트 샘플링 (docs/RESEARCH.md "도트 확대")
//
// 도트 안쪽에서는 도트 중심의 색을 그대로 쓰고, 도트 경계가 화면 한 픽셀 안에 들어올 때만
// 두 도트를 섞습니다. 실제 섞기는 선형 필터가 하므로 텍스처는 한 번만 읽습니다.

fn texel_uv(uv: vec2f, size: vec2f, footprint: vec2f) -> vec2f {
    let position = uv * size;
    let seam = floor(position + 0.5);
    let offset = clamp((position - seam) / max(footprint, vec2f(1e-5)), vec2f(-0.5), vec2f(0.5));
    return (seam + offset) / size;
}
