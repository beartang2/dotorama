// 간접광. 나중에 Holographic Radiance Cascades로 바꿀 자리입니다 (docs/RESEARCH.md).
// 이 함수의 입력과 출력만 지키면 다른 파일은 고칠 필요가 없습니다.

fn indirect_light(position: vec3f, normal: vec3f) -> vec3f {
    return mix(globals.ground.rgb, globals.sky.rgb, normal.y * 0.5 + 0.5);
}
