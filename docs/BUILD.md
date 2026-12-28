# 빌드와 배포

`cargo xtask bundle <대상>`이 `dist/`에 묶음을 만듭니다. GitHub에 올리면 CI가 같은 명령으로 모든 플랫폼을 빌드하고, Actions 실행 화면 아래 **Artifacts**에 결과를 올립니다.

| 대상 | 빌드하는 곳 | 결과 |
|---|---|---|
| `mac` | macOS | `Dotorama Studio.app`, `Lantern Village.app` (Apple Silicon + Intel, macOS 14.2 이상) |
| `windows` | Windows | 실행 파일과 `assets` 폴더 |
| `linux` | Linux | 실행 파일과 `assets` 폴더 |
| `ios-sim` | macOS + Xcode | 시뮬레이터용 `Lantern.app` |
| `ios` | macOS + Xcode | 아이폰용 `Lantern.app` (서명 전) |

Linux에서 빌드하려면 소리와 게임패드 개발 파일이 필요합니다.

```bash
sudo apt install libasound2-dev libudev-dev
```

묶음에는 글꼴 라이선스(`licenses/`)가 함께 들어갑니다. 나눠 줄 때 지우지 마세요.

## 저장 파일 위치

| 운영체제 | 위치 |
|---|---|
| Mac, iPhone | `Library/Application Support/dotorama-lantern-village/save.json` |
| Windows | `%APPDATA%\dotorama-lantern-village\save.json` |
| Linux | `~/.local/share/dotorama-lantern-village/save.json` |

폴더 이름은 게임의 `.saves("이름")`에서 정합니다. 읽지 못한 저장 파일은 지우지 않고 `save.broken.json`으로 옮긴 뒤 처음부터 시작합니다.

## 맥에서 처음 열 때

Apple 개발자 인증서로 서명하지 않아서 처음에는 막힙니다. 한 번 열어 본 뒤 **시스템 설정 → 개인정보 보호 및 보안**에서 "그래도 열기"를 누르거나, 터미널에서 아래를 실행하세요.

```bash
xattr -dr com.apple.quarantine "/Applications/Dotorama Studio.app"
```

## 아이폰에 올리기

- **내 아이폰에서 시험:** 무료 Apple 계정으로 가능합니다. 설치한 앱은 7일 뒤 만료됩니다. 맥에 Xcode가 필요합니다.
- **다른 사람에게 배포:** Apple Developer Program(연 99달러)에 등록해 TestFlight나 App Store로 냅니다.

CI가 만드는 아이폰용 앱은 서명되어 있지 않아 그대로는 설치되지 않습니다. 서명 자동화는 [로드맵](ROADMAP.md)에 있습니다.

## 새 게임 만들기

1. `games/lantern`을 복사해 이름을 바꿉니다.
2. `architecture.toml`의 `게임`과 `[allow]`에 새 이름을 추가합니다.
3. `src/main.rs`에서 게임만의 규칙을 `Game` 트레이트로 씁니다. 필요 없으면 `.game(...)` 줄을 지우면 됩니다.
