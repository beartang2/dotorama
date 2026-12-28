// 간접광. 하늘빛과 땅빛만 섞습니다. 반사광을 계산해 보니 야외에서는 차이가 보이지 않았습니다 (docs/RESEARCH.md).
// 이 함수의 입력과 출력만 지키면 다른 파일은 고칠 필요가 없습니다.

fn indirect_light(position: vec3f, normal: vec3f) -> vec3f {
    return mix(globals.ground.rgb, globals.sky.rgb, normal.y * 0.5 + 0.5);
}
