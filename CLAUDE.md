# Dotorama

도트 2.5D(HD-2D 계열) 게임 엔진. Rust 2024, wgpu 30. 구조는 docs/ARCHITECTURE.md, 이유는 docs/DECISIONS.md.

## 자주 쓰는 명령

```bash
cargo test --workspace                       # 전체 테스트 (그래픽 장치가 없으면 렌더링 테스트는 건너뜀)
cargo clippy --workspace --all-targets       # 경고 0개를 유지
cargo fmt --all
cargo xtask arch                             # 의존 방향 검사 + 구조 그림 갱신
cargo run -p dotorama-mcp -- shot games/lantern/assets village out/shot.png --sharp
cargo run -p dotorama-mcp -- play games/lantern/assets village right:2,up:1,act:3 out/talk.png
```

## 지켜야 할 것

- **아래층은 위층을 모릅니다.** 의존을 추가하면 `cargo xtask arch`를 실행하세요. `architecture.toml`의 규칙을 바꾸려면 docs/DECISIONS.md에 이유를 남기세요.
- `scene`과 `sim`에는 그래픽, 파일, 시계, 진짜 난수를 넣지 않습니다. 같은 입력이면 같은 결과가 나와야 합니다.
- 씬 형식에 필드를 추가하면 `validate.rs`의 검사와 테스트도 함께 추가합니다. 오류 문구는 어디를 어떻게 고칠지 알려 줘야 합니다.
- `uniforms.rs`와 `common.wgsl`, `post.wgsl`의 구조체는 필드 순서까지 같아야 합니다.
- wgpu는 egui와 같은 버전이어야 합니다.
- 소리는 들어 볼 수 없습니다. 언제 무엇이 나는지는 `Stage::mix` 테스트로 확인하고, 어울림은 사용자에게 들어 봐 달라고 하세요.
- 되돌리기는 `Session::save`를 거친 변경만 기록합니다. Studio에서 파일을 직접 쓰지 마세요.
- 씬을 옮기거나 저장해도 남아야 하는 것은 `World::memory`에 적고 `Game::enter`에서 다시 입힙니다. 월드 상태를 저장 파일에 직접 넣지 마세요.
- 화면에 영향을 주는 변경은 `shot`으로 찍어 눈으로 확인한 뒤 끝냅니다. 밝을 때와 어두울 때를 모두 보세요.
- 주석과 문서는 한국어로, "무엇"보다 "왜"를 적습니다.

## 씬을 고칠 때

`dotorama` MCP 도구가 있으면 파일을 직접 고치지 말고 `scene_edit`을 쓰세요. 저장 전에 검증합니다.
새 씬은 `scene_create`로 만듭니다. 순서: `overview` → `scene_edit` → `screenshot`(sharp로 배치 확인) → `play`(충돌과 이동 확인).
