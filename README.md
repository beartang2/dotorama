# Dotorama

**도트(dot) + 디오라마(diorama).** 3D 무대에 도트 캐릭터를 세우는 2.5D(HD-2D 계열) 전용 게임 엔진입니다. Rust와 wgpu로 만들고, Claude가 직접 씬을 고치고 실행하고 화면을 확인할 수 있게 설계했습니다.

> 상태: v0.1 개발 중

## 구성

| 이름 | 하는 일 |
|---|---|
| **Dotorama Studio** | 맥(그리고 Windows, Linux)에서 씬을 실시간으로 보는 앱. 파일이 바뀌면 바로 반영 |
| **dotorama-mcp** | Claude가 엔진을 다루는 창구. 씬 수정, 시뮬레이션, 스크린샷 |
| **lantern** | 데모 게임. Windows, Mac, Linux, iOS용으로 빌드 |

## 빠른 시작

```bash
# 데모 게임 실행 (방향키 또는 WASD로 이동, Shift로 달리기)
cargo run --release -p lantern

# 미리보기 앱
cargo run --release -p dotorama-studio -- games/lantern/assets

# 창 없이 스크린샷 한 장
cargo run --release -p dotorama-mcp -- shot games/lantern/assets village out.png
```

Linux에서는 `libasound2-dev` 없이도 되지만 Vulkan 드라이버가 필요합니다.

## Claude 연결

저장소를 Claude Code로 열면 `.mcp.json` 덕분에 `dotorama` 도구가 자동으로 잡힙니다. 자세한 사용법은 [docs/CLAUDE_WORKFLOW.md](docs/CLAUDE_WORKFLOW.md)에 있습니다.

## 문서

- [ARCHITECTURE.md](docs/ARCHITECTURE.md): 구조와 다이어그램
- [RESEARCH.md](docs/RESEARCH.md): 검토한 논문과 채택 여부
- [DECISIONS.md](docs/DECISIONS.md): 왜 이렇게 만들었는지
- [ROADMAP.md](docs/ROADMAP.md): 지금 되는 것과 다음에 할 것
