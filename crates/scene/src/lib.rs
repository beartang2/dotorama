//! 씬 문서: Dotorama에서 "파일이 진실"인 부분입니다.
//!
//! 이 크레이트는 형식([`Scene`], [`Tileset`], [`SheetDef`]), 검증([`Scene::validate`]),
//! 편집 명령([`Edit`])만 압니다. 파일을 읽거나 화면에 그리는 일은 하지 않습니다.

mod color;
mod diff;
mod edit;
mod sheet;
mod terrain;
mod tileset;
mod validate;

pub use color::Color;
pub use diff::{Change, diff};
pub use edit::{Edit, EditError};
pub use sheet::{AnimDef, SheetDef};
pub use terrain::{MAX_SIDE, Terrain, WATER_DROP};
pub use tileset::{TileDef, TileKind, Tileset};
pub use validate::Problem;

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// 씬 파일 하나.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    /// 사람이 읽는 이름
    pub name: String,
    /// 타일셋 JSON 경로 (에셋 폴더 기준)
    pub tileset: String,
    pub terrain: Terrain,
    #[serde(default)]
    pub environment: Environment,
    #[serde(default)]
    pub camera: Camera,
    #[serde(default, skip_serializing_if = "Audio::is_empty")]
    pub audio: Audio,
    #[serde(default)]
    pub entities: Vec<Entity>,
}

/// 씬에 놓인 물체 하나. 필요한 기능만 골라 붙입니다.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Entity {
    /// 씬 안에서 유일한 이름
    pub id: String,
    /// 지형 위 위치 [x, z]. 높이는 지형에서 자동으로 구합니다.
    pub pos: [f32; 2],
    /// 땅에서 띄우는 높이
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lift: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sprite: Option<Sprite>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<Light>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Body>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roof: Option<Roof>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emitter: Option<Emitter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mover: Option<Mover>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub talk: Option<Talk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<Sound>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub door: Option<Door>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Sprite {
    /// 스프라이트 시트 JSON 경로 (에셋 폴더 기준)
    pub sheet: String,
    /// 처음 재생할 애니메이션. 움직이는 엔티티는 `idle_down`, `walk_side`처럼 자동으로 바뀝니다.
    #[serde(default = "default_anim")]
    pub anim: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip: bool,
    /// 색 곱하기
    #[serde(default, skip_serializing_if = "Color::is_white")]
    pub tint: Color,
    /// 바람에 흔들리는 정도 (나무, 풀). 0이면 고정
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sway: f32,
}

/// 등불 같은 점 조명
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Light {
    pub color: Color,
    #[serde(default = "one")]
    pub intensity: f32,
    /// 빛이 닿는 거리 (칸)
    #[serde(default = "default_radius")]
    pub radius: f32,
    /// 엔티티 바닥에서 광원까지 높이
    #[serde(default = "one")]
    pub height: f32,
    /// 불꽃처럼 깜빡이는 정도 0~1
    #[serde(default, skip_serializing_if = "is_zero")]
    pub flicker: f32,
    /// 그림자를 만들지 여부. 스프라이트 그림자는 화면에서 가까운 4개까지만 그립니다.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub shadows: bool,
}

/// 충돌하는 원기둥 몸체
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Body {
    pub radius: f32,
    /// true면 밀리지 않습니다 (나무, 우물)
    #[serde(default, skip_serializing_if = "is_false")]
    pub fixed: bool,
}

/// 박공지붕. 엔티티 위치가 지붕 바닥의 왼쪽 뒤 모서리입니다.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Roof {
    /// [너비(x), 깊이(z)] 칸
    pub size: [f32; 2],
    /// 처마에서 용마루까지 높이
    pub height: f32,
    /// 지붕면에 쓸 타일 이름
    pub tile: String,
    /// 박공(삼각형 면)에 쓸 타일 이름
    pub gable: String,
    /// 처마가 벽 밖으로 나오는 길이
    #[serde(default = "default_overhang")]
    pub overhang: f32,
}

/// 불티, 반딧불, 연기 같은 입자
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Emitter {
    pub kind: EmitterKind,
    pub color: Color,
    /// 동시에 떠 있는 개수
    pub count: u16,
    /// 퍼지는 범위 [x, y, z]
    pub area: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EmitterKind {
    /// 위로 올라가며 사라지는 불티
    Ember,
    /// 떠다니며 깜빡이는 반딧불
    Firefly,
    /// 천천히 올라가며 커지는 연기
    Smoke,
}

/// 무엇이 이 엔티티를 움직이는지
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Mover {
    /// 플레이어 입력
    Player {
        #[serde(default = "default_speed")]
        speed: f32,
    },
    /// 정해진 지점을 차례로 돌기
    Patrol {
        points: Vec<[f32; 2]>,
        #[serde(default = "one")]
        speed: f32,
        /// 지점마다 쉬는 시간(초)
        #[serde(default = "one")]
        wait: f32,
    },
    /// 시작 위치 근처를 어슬렁거리기
    Wander {
        range: f32,
        #[serde(default = "one")]
        speed: f32,
    },
}

/// 가까이에서 행동 버튼을 누르면 나오는 대화
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Talk {
    /// 대화창에 나오는 이름. 표지판처럼 이름이 없으면 비워 둡니다.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// 한 항목이 대화창 한 번. 줄은 자동으로 바뀌고, 직접 바꾸려면 \n을 씁니다.
    pub lines: Vec<String>,
    /// 두 번째 말을 걸 때부터 쓸 대화. 없으면 `lines`를 반복합니다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub again: Vec<String>,
    /// `lines`의 마지막 대사 뒤에 플레이어가 고를 대답 (2~4개). `again`에는 나오지 않습니다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Choice>,
    /// 대화가 끝나면 기억할 값. 예: {"cat_found": 1}. 씬을 옮기거나 저장해도 남습니다.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub set: BTreeMap<String, i32>,
    /// 기억에 따라 대신 쓰는 대화. 위에서부터 처음 맞는 것 하나를 씁니다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cases: Vec<Case>,
    /// 말을 걸 수 있는 거리(칸)
    #[serde(default = "default_reach", skip_serializing_if = "is_default_reach")]
    pub reach: f32,
    /// 글자가 나올 때 나는 소리의 높낮이. 1이 보통, 클수록 높은 목소리
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub voice: f32,
}

/// 플레이어가 고를 수 있는 대답 하나
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    /// 고르는 창에 나오는 짧은 글. 한 줄에 들어가야 합니다.
    pub text: String,
    /// 고르면 상대가 하는 말. 비우면 바로 끝납니다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
    /// 고르면 기억할 값
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub set: BTreeMap<String, i32>,
    /// true면 다음에 말을 걸 때 `again`으로 넘어가지 않고 처음부터 다시 묻습니다.
    #[serde(default, skip_serializing_if = "is_false")]
    pub ask_again: bool,
}

/// `when`이 0이 아닌 값으로 기억되어 있으면 원래 대화 대신 쓰는 대화
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Case {
    /// 기억 이름. 다른 대화의 `set`이나 게임 코드가 적은 것
    pub when: String,
    pub lines: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Choice>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub set: BTreeMap<String, i32>,
}

/// 다른 씬으로 가는 문. 플레이어가 영역 안에서 `enter` 방향으로 걸으면 넘어갑니다.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Door {
    /// 갈 씬 이름 (scenes 폴더의 파일 이름에서 .json을 뺀 것)
    pub scene: String,
    /// 그 씬에서 도착할 엔티티 id. 보통 맞은편 문입니다.
    pub to: String,
    /// 들어가는 방향. 이쪽으로 걸을 때만 열리므로 문 앞을 지나가기만 하면 열리지 않습니다.
    /// 이 문으로 나올 때는 반대쪽을 보고 섭니다.
    pub enter: Heading,
    /// 문이 반응하는 영역 [너비, 깊이]. 엔티티 위치가 가운데입니다.
    #[serde(default = "default_door")]
    pub size: [f32; 2],
    /// 지나갈 때 나는 소리 파일
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
}

/// 화면에서 본 네 방향
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Heading {
    Down,
    Up,
    Left,
    Right,
}

impl Heading {
    pub fn opposite(self) -> Self {
        match self {
            Self::Down => Self::Up,
            Self::Up => Self::Down,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    /// 땅 위의 방향 [x, z]
    pub fn vector(self) -> glam::Vec2 {
        match self {
            Self::Down => glam::Vec2::Y,
            Self::Up => glam::Vec2::NEG_Y,
            Self::Left => glam::Vec2::NEG_X,
            Self::Right => glam::Vec2::X,
        }
    }
}

/// 엔티티 자리에서 계속 나는 소리 (모닥불, 폭포)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Sound {
    /// 소리 파일 경로 (에셋 폴더 기준, ogg 또는 wav)
    pub file: String,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub volume: f32,
    /// 들리는 거리(칸). 멀어질수록 작아지다가 여기서 사라집니다.
    #[serde(default = "default_radius")]
    pub radius: f32,
}

/// 씬 전체에 깔리는 소리
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Audio {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub music: Option<Track>,
    /// 음악과 함께 반복되는 배경 소리 (풀벌레, 바람)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ambience: Vec<Track>,
    /// 대화 글자가 나올 때 나는 짧은 소리
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<Track>,
}

impl Audio {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Track {
    /// 소리 파일 경로 (에셋 폴더 기준, ogg 또는 wav)
    pub file: String,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub volume: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Camera {
    /// 따라갈 엔티티 id. 없으면 `at`을 봅니다.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub follow: Option<String>,
    /// 고정 카메라가 바라볼 [x, z]
    pub at: [f32; 2],
    /// 바라보는 점까지의 거리
    pub distance: f32,
    /// 내려다보는 각도. 15~60도
    pub pitch: f32,
    /// 세로 시야각. 작을수록 미니어처처럼 보입니다.
    pub fov: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self { follow: None, at: [0.0, 0.0], distance: 18.0, pitch: 32.0, fov: 28.0 }
    }
}

/// 하늘, 해, 안개와 화면 효과
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Environment {
    pub sun: Sun,
    pub ambient: Ambient,
    pub fog: Fog,
    pub post: Post,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Sun {
    /// 방위각(도). 0은 화면 뒤쪽, 90은 오른쪽에서 비춥니다.
    pub azimuth: f32,
    /// 고도(도). 90은 머리 위
    pub elevation: f32,
    pub color: Color,
    pub intensity: f32,
}

impl Default for Sun {
    fn default() -> Self {
        Self { azimuth: 50.0, elevation: 45.0, color: Color::rgb(255, 238, 214), intensity: 2.2 }
    }
}

/// 간접광. 위를 보는 면은 `sky`, 아래를 보는 면은 `ground` 색을 받습니다.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Ambient {
    pub sky: Color,
    pub ground: Color,
    pub intensity: f32,
}

impl Default for Ambient {
    fn default() -> Self {
        Self { sky: Color::rgb(150, 180, 220), ground: Color::rgb(110, 95, 80), intensity: 0.6 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Fog {
    pub color: Color,
    /// 짙기. 0이면 없음
    pub density: f32,
    /// 안개가 시작되는 카메라 거리
    pub start: f32,
}

impl Default for Fog {
    fn default() -> Self {
        Self { color: Color::rgb(170, 190, 215), density: 0.02, start: 16.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Post {
    /// 피사계 심도 세기. 0이면 끔
    pub blur: f32,
    /// 초점 앞뒤로 선명하게 유지할 거리(칸)
    pub focus_range: f32,
    pub bloom: f32,
    pub exposure: f32,
    pub saturation: f32,
    pub vignette: f32,
}

impl Default for Post {
    fn default() -> Self {
        Self {
            blur: 1.0,
            focus_range: 2.5,
            bloom: 0.35,
            exposure: 1.0,
            saturation: 1.05,
            vignette: 0.35,
        }
    }
}

impl Scene {
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// 사람이 읽기 좋게 저장합니다. 짧은 숫자 배열은 한 줄로 붙입니다.
    pub fn to_json(&self) -> String {
        let pretty = serde_json::to_string_pretty(self).expect("씬은 항상 JSON으로 바뀝니다");
        compact_number_arrays(&pretty) + "\n"
    }

    pub fn entity(&self, id: &str) -> Option<&Entity> {
        self.entities.iter().find(|e| e.id == id)
    }

    /// 편집기와 Claude가 형식을 확인할 때 쓰는 JSON 스키마
    pub fn schema() -> serde_json::Value {
        serde_json::to_value(schemars::schema_for!(Scene)).expect("스키마 변환")
    }
}

/// `[\n 1,\n 2\n ]`처럼 숫자만 든 배열을 `[1, 2]`로 접습니다.
///
/// JSON 문자열 안에는 줄바꿈이 그대로 올 수 없으므로 `[` 바로 뒤가 줄바꿈인 것만 배열입니다.
fn compact_number_arrays(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("[\n") {
        let (before, tail) = rest.split_at(start);
        out.push_str(before);
        let end = tail.find(']').map(|e| e + 1).unwrap_or(tail.len());
        let body = &tail[1..end.saturating_sub(1).max(1)];
        let numeric = !body.trim().is_empty()
            && body.chars().all(|c| c.is_ascii_digit() || " \n,.-eE+".contains(c));
        if numeric {
            let items: Vec<_> = body.split(',').map(str::trim).collect();
            out.push('[');
            out.push_str(&items.join(", "));
            out.push(']');
            rest = &tail[end..];
        } else {
            out.push('[');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

fn default_anim() -> String {
    "idle".into()
}
fn default_radius() -> f32 {
    6.0
}
fn default_speed() -> f32 {
    3.2
}
fn default_overhang() -> f32 {
    0.35
}
fn default_door() -> [f32; 2] {
    [1.0, 0.7]
}
fn default_reach() -> f32 {
    1.5
}
fn is_default_reach(v: &f32) -> bool {
    *v == default_reach()
}
fn one() -> f32 {
    1.0
}
fn is_one(v: &f32) -> bool {
    *v == 1.0
}
fn yes() -> bool {
    true
}
fn is_true(v: &bool) -> bool {
    *v
}
fn is_false(v: &bool) -> bool {
    !*v
}
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

#[cfg(test)]
pub(crate) mod test_scene {
    use super::*;

    pub fn small() -> Scene {
        Scene::from_json(
            r##"{
              "name": "test",
              "tileset": "tiles.json",
              "terrain": {
                "legend": {"g": "grass", "w": "water", "s": "stone"},
                "tiles":   ["gggg", "ggss", "gwww"],
                "heights": ["0000", "0024", "0000"]
              },
              "camera": {"follow": "hero"},
              "entities": [
                {"id": "hero", "pos": [0.5, 0.5], "sprite": {"sheet": "hero.json"},
                 "body": {"radius": 0.3}, "mover": {"kind": "player"}},
                {"id": "lamp", "pos": [2.5, 0.5], "light": {"color": "#ffcc88"},
                 "talk": {"lines": ["따뜻하다."]}, "sound": {"file": "audio/fire.ogg"}}
              ]
            }"##,
        )
        .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip_keeps_everything() {
        let scene = test_scene::small();
        assert_eq!(Scene::from_json(&scene.to_json()).unwrap(), scene);
    }

    #[test]
    fn saved_positions_stay_on_one_line() {
        let text = test_scene::small().to_json();
        assert!(text.contains(r#""pos": [0.5, 0.5]"#), "{text}");
        assert!(text.contains("\"gggg\""));
    }

    #[test]
    fn bracket_inside_a_string_is_untouched() {
        let mut scene = test_scene::small();
        scene.name = "숲 [ 1 , 2 ]과 [abc".into();
        let back = Scene::from_json(&scene.to_json()).unwrap();
        assert_eq!(back.entities, scene.entities);
        assert_eq!(back.name, scene.name);
    }

    #[test]
    fn typo_in_field_name_is_an_error() {
        let text = test_scene::small().to_json().replace("\"radius\": 0.3", "\"raduis\": 0.3");
        assert!(Scene::from_json(&text).unwrap_err().to_string().contains("raduis"));
    }
}
