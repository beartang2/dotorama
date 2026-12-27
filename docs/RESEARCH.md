# 논문과 기법 검토

"최신 논문이니까 쓴다"가 아니라 **HD-2D 도트 게임에 실제로 이득인지**로 골랐습니다. 채택하지 않은 것도 이유와 함께 남깁니다.

## 요약

| 주제 | 자료 | 판단 |
|---|---|---|
| 도트 확대 | 안티앨리어싱 포인트 샘플링 | **채택** |
| 도트 떨림 | Texel Splatting (Ebert, 2026) | 채택 안 함 |
| 지형 그림자 | 격자 광선 추적 (Amanatides & Woo, 1987) | **채택** |
| 스프라이트 입체감 | 도트용 노멀맵 비교 (Moreira 외, 2022) | **일부 채택** |
| 간접광 | Holographic Radiance Cascades (Freeman 외, 2025) | v0.2 후보 |
| 번짐 | CoD:AW 후처리 (Jimenez, 2014) | **채택** |
| 톤 매핑 | Khronos PBR Neutral | **채택** |

## 도트 확대: 안티앨리어싱 포인트 샘플링

원근 카메라에서는 도트 하나가 화면에서 3.7픽셀처럼 어중간한 크기가 됩니다. 최근접 샘플링만 쓰면 어떤 도트는 3픽셀, 어떤 도트는 4픽셀이 되어 움직일 때 자글거립니다. 도트 안쪽은 단색으로 두고 **경계 1픽셀만 섞으면** 크기가 균일해 보이면서 선명함도 유지됩니다.

- 참고 구현: <https://gist.github.com/d7samurai/9f17966ba6130a75d1bfb0f1894ed377>
- 적용: `render/src/shaders/texel.wgsl`

## 도트 떨림: Texel Splatting은 왜 안 쓰나

[Texel Splatting: Perspective-Stable 3D Pixel Art](https://arxiv.org/abs/2603.14587)는 3D 모델을 **실시간으로 도트처럼 보이게 바꿀 때** 생기는 떨림을 푸는 기법입니다. HD-2D는 사람이 찍은 도트가 텍스처로 이미 존재하고 물체에 붙어 있으므로 그 떨림 자체가 생기지 않습니다. 비용만 늘어 채택하지 않았습니다. 3D 모델을 도트로 변환하는 기능을 넣게 되면 다시 검토합니다.

## 지형 그림자: 격자 광선 추적

[A Fast Voxel Traversal Algorithm for Ray Tracing](https://www.eecs.yorku.ca/~amana/research/grid.pdf)은 광선이 지나는 격자 칸을 빠짐없이, 칸마다 비교와 덧셈 몇 번으로 찾습니다. 우리 지형이 높이 격자라서 그대로 맞습니다. 땅의 한 점에서 등불까지 선을 긋고, 지나는 칸의 지형이 선보다 높으면 그림자입니다.

- 장점: 등불마다 큐브 그림자 맵(6면)을 그릴 필요가 없고 경계가 정확합니다.
- 한계: 높이 격자로 표현되지 않는 것(다리 밑, 지붕 소품)은 이 방식으로 등불 그림자가 생기지 않습니다. 해 그림자는 그림자 맵이라 정상입니다.
- 적용: `render/src/shaders/lighting.wgsl`

## 스프라이트 입체감: 노멀맵

[Analysis and Compilation of Normal Map Generation Techniques for Pixel Art](https://arxiv.org/abs/2212.09692)는 여섯 가지 방법을 비교하고, 완전 자동 방식 중에는 손으로 그린 노멀맵을 대신할 만한 것이 없다고 결론짓습니다. 색에서 바로 Sobel을 뽑으면 이미 그려 넣은 명암을 홈으로 오해합니다.

그래서 이렇게 정했습니다.

- 기본값은 **외곽선 거리 기반 베벨을 약하게**. 속 모양을 추측하지 않고 둥근 가장자리만 줍니다.
- 색 기반 Sobel은 쓰지 않습니다.
- `이름_n.png`가 있으면 **손으로 그린 것을 항상 우선**합니다.
- 적용: `assets/src/normals.rs`

## 간접광: Holographic Radiance Cascades

[Holographic Radiance Cascades for 2D Global Illumination](https://arxiv.org/abs/2505.02041)은 노이즈 없이 일정한 비용으로 2D 전역 조명을 구합니다. 논문 수치로 RTX 3080 노트북에서 256² 0.55ms, 512² 1.85ms입니다. 우리 지형은 위에서 보면 2D라서 256² 정도로 충분해 보입니다.

바로 넣지 않은 이유도 논문에 있습니다. **광원이 프로브 간격의 약 8배보다 작으면 무늬가 생깁니다.** 등불은 작은 광원이라 정확히 이 경우에 해당합니다. 높이가 있는 지형을 2D로 줄이는 방법도 따로 풀어야 합니다. 그래서 간접광 계산을 `indirect.wgsl` 한 파일로 분리해 두고, v0.2에서 256² 실험으로 결정합니다.

## 번짐과 톤 매핑

- 블룸은 [Next Generation Post Processing in Call of Duty: Advanced Warfare](https://www.iryoku.com/next-generation-post-processing-in-call-of-duty-advanced-warfare/)의 단계별 축소와 확대 방식입니다. 작은 불빛이 움직여도 번짐이 깜빡이지 않습니다.
- 톤 매핑은 [Khronos PBR Neutral](https://github.com/KhronosGroup/ToneMapping/tree/main/PBR_Neutral)입니다. 영화풍 곡선은 색을 바꾸지만 이 방식은 일정 밝기까지 원래 색을 유지합니다. 도트 그래픽은 팔레트가 곧 디자인이라 색 보존을 우선했습니다.

## 그 밖에 쓴 기법

- **피사계 심도:** 황금각 나선으로 주변을 모으는 한 번짜리 흐림 (Dennis Gustafsson, 2018). 앞의 선명한 물체가 뒤로 번지지 않게 표본 크기를 제한합니다. 적용: `post.wgsl`의 `fs_gather`
- **안개 속 빛무리:** 시선을 따라 점 조명의 빛을 적분하는 닫힌 식 (Miles Macklin, 2010). 단계별로 쪼개 계산하지 않아 쌉니다. 적용: `lighting.wgsl`의 `apply_fog`

## 고정 시간 간격

시뮬레이션은 항상 1/60초 단위로만 진행하고 화면은 두 상태 사이를 보간합니다. 컴퓨터 속도와 관계없이 같은 입력이면 같은 결과가 나오기 때문에, Claude가 "오른쪽으로 2초 이동"을 실행해 결과를 숫자로 확인할 수 있습니다.
