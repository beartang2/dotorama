# Claude와 함께 쓰기

## 준비

### Claude Code (저장소를 받은 경우)

```bash
cargo build --release -p dotorama-mcp   # 처음 한 번. 안 해 두면 첫 연결이 오래 걸립니다
claude                                  # 저장소 폴더에서 실행하면 .mcp.json이 자동으로 잡힙니다
```

### 맥 앱만 받은 경우 (Rust 설치 불필요)

도구 서버가 Studio 앱 안에 들어 있습니다. 자기 프로젝트의 에셋 폴더를 가리키게 등록하세요.

```bash
claude mcp add dotorama -- \
  "/Applications/Dotorama Studio.app/Contents/MacOS/dotorama-mcp" serve ~/내게임/assets
```

## 같이 작업하는 모습

1. Studio에서 같은 에셋 폴더를 열어 둡니다.
2. Claude에게 말합니다. "광장 오른쪽에 등불을 하나 더 놓고, 해 질 녘 분위기로 바꿔 줘"
3. Claude가 `scene_edit`으로 저장하면 Studio 화면이 바로 바뀌고, 아래 기록에 무엇이 바뀌었는지 나옵니다.
4. 마음에 안 드는 것은 Studio에서 직접 고칩니다. 놓는 순간 저장되므로 Claude도 바뀐 값을 봅니다.

되돌리기는 Claude가 고친 것에도 통합니다. Studio에서 Cmd+Z(Windows, Linux는 Ctrl+Z)를 누르세요. 앱을 닫은 뒤에는 Git으로 되돌립니다. 씬은 텍스트 파일 하나입니다.

## Studio 조작

| 하고 싶은 것 | 방법 |
|---|---|
| 고르고 옮기기 | `V`, 눌러서 고르고 끌기. Shift를 누르면 반 칸씩, Esc로 취소 |
| 복제, 삭제 | Cmd+D, Delete |
| 바닥 칠하기 | `B`, 타일을 고르고 칠하기 |
| 높이 바꾸기 | `H`, 높이기, 낮추기, 평평하게 |
| 붓 크기 | `[`, `]` |
| 되돌리기, 다시 하기 | Cmd+Z, Shift+Cmd+Z |
| 둘러보기, 확대 | 오른쪽 버튼으로 끌기, 휠 |

창문 불빛이나 물소리처럼 그림이 없는 엔티티는 주황색 점으로 보입니다.

## 도구

| 도구 | 하는 일 |
|---|---|
| `overview` | 씬, 타일, 스프라이트, 애니메이션, 소리 목록 |
| `scene_read` | 씬 또는 엔티티 하나 읽기 |
| `scene_edit` | 추가, 수정, 삭제, 환경, 카메라, 지형 칠하기. 하나라도 틀리면 전부 취소 |
| `scene_schema` | 씬 형식 전체 |
| `screenshot` | 원하는 위치와 거리에서 찍기 |
| `play` | 입력을 넣어 실행하고 위치와 나온 대사를 확인 |
| `sprite_read` | 도트 그림을 글자 격자로 읽기 |
| `sprite_write` | 글자 격자로 도트 그림 만들기 |

## 대사와 소리

엔티티에 `talk`를 적으면 말을 걸 수 있고, `sound`를 적으면 그 자리에서 소리가 납니다.

```json
{
  "id": "girl",
  "talk": {
    "name": "소녀",
    "lines": ["어, 처음 보는 얼굴이네!"],
    "again": ["고양이 못 봤어?"],
    "voice": 1.5
  }
}
```

- `again`은 두 번째부터 하는 말, `voice`는 글자 소리의 높이입니다.
- 씬의 `audio`에 음악(`music`), 배경 소리(`ambience`), 글자 소리(`text`)를 적습니다.
- 타일셋의 타일에 `step`을 적으면 그 바닥을 걸을 때 발소리가 납니다.
- 파일은 `sounds` 폴더에 ogg(Vorbis)나 wav로 넣습니다.

Claude는 소리를 들을 수 없습니다. 어떤 소리가 언제 나는지는 확인할 수 있지만, 크기와 어울림은 Studio에서 직접 들어 보고 알려 주세요.

## 도트 그림을 글자로

Claude는 이런 식으로 그림을 직접 만들고 고칩니다.

```json
{
  "name": "gem",
  "palette": {"o": "#223344", "g": "#66ddaa", "w": "#e8fff4"},
  "frames": [["..oo..", ".owgo.", "oggggo", ".oggo.", "..oo.."]],
  "anims": {"idle": {"frames": [0]}},
  "glow": ["#66ddaa"]
}
```

움직이는 캐릭터는 `idle_down`, `idle_up`, `idle_side`, `walk_down`, `walk_up`, `walk_side`를 만들어 두면 방향에 맞춰 자동으로 바뀝니다. `side`는 오른쪽을 보게 그리면 왼쪽은 뒤집어 씁니다. 없는 이름은 `walk`, `idle` 순서로 대신합니다.
