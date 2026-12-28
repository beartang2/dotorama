# Dotorama

**도트(dot) + 디오라마(diorama).** 3D 무대에 도트 캐릭터를 세우는 2.5D(HD-2D 계열) 전용 게임 엔진입니다. Rust와 wgpu로 만들고, Claude가 직접 씬을 고치고 실행하고 화면을 확인할 수 있게 설계했습니다.

![데모 게임 등불 마을](docs/images/village.jpg)

> 상태: v0.3. 데모 게임이 Windows(DX12), Mac(Metal), Linux(Vulkan), iOS 시뮬레이터에서 빌드되고 실행되는 것을 CI로 확인합니다.

![문으로 들어간 집 안. 대답을 고를 수 있습니다](docs/images/house.jpg)

## 구성

| 이름 | 하는 일 |
|---|---|
| **Dotorama Studio** | 맥(그리고 Windows, Linux)에서 씬을 실시간으로 보는 앱. 파일이 바뀌면 바로 반영 |
| **dotorama-mcp** | Claude가 엔진을 다루는 창구. 씬 수정, 시뮬레이션, 스크린샷 |
| **lantern** | 데모 게임. Windows, Mac, Linux, iOS용으로 빌드 |

## 빠른 시작

```bash
# 데모 게임 실행
cargo run --release -p lantern

# 미리보기 앱
cargo run --release -p dotorama-studio -- games/lantern/assets

# 창 없이 스크린샷 한 장
cargo run --release -p dotorama-mcp -- shot games/lantern/assets village out.png
```

처음 빌드는 몇 분 걸립니다. Linux에서는 Vulkan 드라이버와 `libasound2-dev`, `libudev-dev`가 필요합니다. 설치 없이 바로 써 보려면 [Actions](https://github.com/beartang2/dotorama/actions)의 최근 실행에서 `dotorama-mac` 같은 묶음을 받으세요.

### 데모 게임 조작

| | 키보드 | 게임패드 | 터치 |
|---|---|---|---|
| 이동 | 방향키, WASD | 왼쪽 스틱, 십자키 | 아무 곳이나 누르고 끌기 |
| 달리기 | Shift | X, B, 오른쪽 트리거 | 더 멀리 끌기 |
| 말 걸기, 등불 | 스페이스, 엔터, E | A | 짧게 누르기 |
| 대답 고르기 | 위아래, 마우스 | 위아래 | 대답을 직접 누르기 |
| 메뉴 | Esc, P | 메뉴 버튼 | 오른쪽 위 단추 |
| 성능 표시 | F3 | | 세 손가락 |
| 소리 끄기 | M | | |

진행 상황은 자동으로 저장되고 다음에 켜면 이어집니다. 처음부터 하려면 메뉴에서 "처음부터 다시"를 고르세요.

게임패드 버튼 이름은 Xbox 기준입니다. 아이폰에서는 아직 게임패드를 쓸 수 없습니다.

## Claude 연결

![Studio의 놓기 도구로 새 물체를 고르는 모습](docs/images/studio.jpg)

저장소를 Claude Code로 열면 `.mcp.json` 덕분에 `dotorama` 도구가 자동으로 잡힙니다. 자세한 사용법은 [docs/CLAUDE_WORKFLOW.md](docs/CLAUDE_WORKFLOW.md)에 있습니다.

## 문서

- [ARCHITECTURE.md](docs/ARCHITECTURE.md): 구조와 다이어그램
- [RESEARCH.md](docs/RESEARCH.md): 검토한 논문과 채택 여부
- [DECISIONS.md](docs/DECISIONS.md): 왜 이렇게 만들었는지
- [CLAUDE_WORKFLOW.md](docs/CLAUDE_WORKFLOW.md): Claude와 함께 작업하기
- [BUILD.md](docs/BUILD.md): 빌드, 설치, 아이폰에 올리기
- [ROADMAP.md](docs/ROADMAP.md): 지금 되는 것과 다음에 할 것
