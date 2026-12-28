# 구조

## 한 줄 원칙

**파일이 진실이고, 의존은 한 방향으로만 흐른다.**

- 씬은 JSON 파일 하나입니다. Claude, Studio, 사람이 모두 같은 파일을 고치고, 엔진은 그 파일을 읽어 실행합니다. 그래서 누가 고쳐도 결과가 같고 Git으로 되돌릴 수 있습니다.
- 아래층은 위층을 모릅니다. 렌더러는 "씬"이라는 개념을 모르고, 시뮬레이션은 그래픽 카드가 있는지 모릅니다. 그래서 렌더러를 바꿔도 게임 규칙이 깨지지 않고, 게임 규칙은 화면 없이 테스트할 수 있습니다.

## 크레이트 의존 구조

아래 그림은 실제 `Cargo.toml`에서 **자동 생성**됩니다. 허용된 방향은 [`architecture.toml`](../architecture.toml)에 적혀 있고, 어기면 CI가 실패합니다.

<!-- arch:begin -->
```mermaid
flowchart TB
  subgraph L4["게임"]
    lantern
  end
  subgraph L3["실행"]
    app
    mcp
    studio
  end
  subgraph L2["조립"]
    engine
  end
  subgraph L1["기능"]
    assets
    sim
    render
    ui
    audio
  end
  subgraph L0["데이터"]
    scene
  end
  app --> engine
  assets --> scene
  engine --> assets
  engine --> audio
  engine --> render
  engine --> scene
  engine --> sim
  engine --> ui
  mcp --> engine
  sim --> scene
  studio --> engine
  lantern --> app
```
<!-- arch:end -->

| 층 | 크레이트 | 책임 | 일부러 모르는 것 |
|---|---|---|---|
| 데이터 | `scene` | 씬, 타일셋, 스프라이트 시트의 형식과 검증, 편집 명령 | 파일 시스템, 그래픽 |
| 기능 | `assets` | PNG와 시트 읽기, 도트용 노멀맵 만들기 | 게임 규칙, 그래픽 |
| 기능 | `sim` | 고정 시간 간격 시뮬레이션, 이동, 충돌, 애니메이션, 대화 진행, 카메라 추적 | 그래픽, 창, 파일 |
| 기능 | `render` | wgpu로 한 프레임 그리기 | 씬 형식, 게임 규칙 |
| 기능 | `ui` | 도트 글꼴, 대화창과 말풍선을 사각형 목록으로 배치 | 씬 형식, 그래픽 |
| 기능 | `audio` | 소리 파일 확인, 음악과 효과음 재생 | 씬 형식, 거리 계산 |
| 조립 | `engine` | 위를 모두 묶어 불러오기 → 실행 → 그리기 | 창, 운영체제 |
| 실행 | `app` | 창, 키보드, 터치, 게임패드, iOS 진입점 | 렌더링 내부 |
| 실행 | `mcp` | Claude용 도구 서버와 명령줄 | 렌더링 내부 |
| 실행 | `studio` | 미리보기 앱 | 렌더링 내부 |

## 한 프레임이 만들어지는 과정

```mermaid
flowchart LR
  subgraph 불러오기
    J[씬 JSON] --> V{검증}
    P[PNG와 시트 JSON] --> N[노멀맵 생성]
  end
  V -->|통과| W[시뮬레이션 월드]
  V -->|실패| E[오류 위치와 고치는 법]
  I[입력] --> W
  W -->|60Hz 고정 스텝| W
  W -->|문으로 들어감| J
  W -->|위치와 기억| K[저장 파일]
  K -->|이어 하기| W
  W -->|보간해서 추출| F[FrameInput]
  N --> G[GPU 텍스처]
  W --> X[Mix] --> A[스피커]
  F --> R[렌더러]
  G --> R
  R --> S[창 화면]
  R --> C[스크린샷 PNG]
```

`FrameInput`은 카메라, 조명, 스프라이트 목록만, `Mix`는 지금 들려야 하는 소리 목록만 담은 평범한 데이터입니다. 시뮬레이션이 그래픽, 소리와 만나는 지점은 이 둘뿐입니다.

씬을 옮기면 월드를 새로 만들고 `Memory`만 넘겨줍니다. 저장 파일도 "어느 씬의 어디에 서 있고 무엇을 기억하는지"가 전부입니다. 그래서 저장한 뒤 씬 파일을 고쳐도 이어 할 수 있습니다.

## 렌더링 순서

```mermaid
flowchart TB
  A1[해 그림자 맵<br/>지형 + 스프라이트] --> M
  A2[등불 그림자 맵 최대 4개<br/>스프라이트만] --> M
  H[지형 높이 텍스처] -->|격자 광선 추적으로<br/>지형 그림자| M
  M[본 렌더링<br/>HDR, MSAA 4배] --> D[피사계 심도<br/>틸트 시프트]
  D --> B[블룸<br/>단계별 축소와 확대]
  B --> T[톤 매핑, 색 보정, 비네트]
  T --> L[대화창, 말풍선, 메뉴<br/>화면 해상도 그대로]
  L --> O[출력]
```

단계마다 필요한 이유는 이렇습니다.

1. 지형이 높이 격자이기 때문에 → 등불 그림자를 셰이더 안에서 격자 광선 추적으로 구할 수 있고 → 등불이 늘어나도 지형 그림자용 텍스처가 필요 없습니다.
2. 스프라이트는 격자가 아니기 때문에 → 등불마다 작은 그림자 맵을 따로 그리고 → 캐릭터 그림자가 등불 반대쪽으로 길게 눕습니다.
3. 밝기를 HDR로 저장하기 때문에 → 등불처럼 1.0보다 밝은 부분만 자연스럽게 번지고 → 따로 "빛나는 부분"을 골라낼 필요가 없습니다.

## Claude와 Studio가 함께 일하는 방식

```mermaid
sequenceDiagram
  participant U as 사용자
  participant C as Claude
  participant M as dotorama-mcp
  participant F as 씬 파일
  participant S as Studio (맥 앱)
  U->>C: 다리 옆에 등불 하나 더
  C->>M: scene_edit
  M->>M: 검증
  M->>F: 저장
  F-->>S: 변경 감지
  S-->>U: 바로 반영, 바뀐 항목 표시
  C->>M: screenshot
  M-->>C: PNG
  C->>U: 결과 확인 후 보고
```

MCP 서버와 Studio는 서로 직접 통신하지 않습니다. 파일만 보면 되기 때문에 → 둘 중 하나가 꺼져 있어도 나머지가 동작하고 → 편집기에서 손으로 고친 것도 똑같이 반영됩니다.

## 좌표와 단위

- 1칸 = 1 단위 = 기본 16픽셀. 오른쪽 +X, 위 +Y, 화면 앞쪽 +Z.
- 씬에서 위치는 `[x, z]`로 적고 높이는 지형에서 자동으로 구합니다. 그래서 캐릭터가 공중에 뜨거나 땅에 묻히는 실수가 생기지 않습니다. 띄우고 싶으면 `lift`를 씁니다.
- 지형 높이는 반 칸 단위입니다. 반 칸은 걸어 올라갈 수 있고, 한 칸부터는 벽입니다.

## 바꾸기 쉬운 지점

| 바꾸고 싶은 것 | 고칠 곳 | 다른 곳에 미치는 영향 |
|---|---|---|
| 간접광 계산 (실내나 동굴용) | `render/src/shaders/indirect.wgsl` | 없음 |
| 대화창과 메뉴 모양 | `ui/src/widgets.rs` | 없음 |
| 메뉴 항목 | `app/src/menu.rs` | 없음 |
| 새 엔티티 기능 | `scene`에 필드 → `sim`에 규칙 | 렌더러는 그대로 |
| wgpu 버전 올리기 | `render`와 창을 만드는 `app`, `studio` | `scene`, `sim`, `assets`는 그대로 |
| 새 플랫폼 | `app` | 나머지 그대로 |
