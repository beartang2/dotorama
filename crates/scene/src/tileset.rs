use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::Color;

/// 타일 이미지 한 장과 이름표
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Tileset {
    /// PNG 파일 이름 (이 JSON과 같은 폴더)
    pub image: String,
    /// 타일 한 칸의 픽셀 크기
    pub tile_size: u32,
    /// 스스로 빛나는 색. 불 켜진 창문처럼 어두워도 밝게 보이고 번집니다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub glow: Vec<Color>,
    pub tiles: BTreeMap<String, TileDef>,
}

/// 숫자는 이미지에서 왼쪽 위부터 센 타일 번호입니다.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TileDef {
    /// 윗면. 여러 개면 칸마다 섞어서 반복이 덜 보이게 합니다.
    pub top: Vec<u32>,
    /// 옆면
    pub side: Vec<u32>,
    /// 옆면 맨 윗줄 (풀이 흘러내린 흙벽 등). 없으면 `side`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_top: Option<Vec<u32>>,
    #[serde(default)]
    pub kind: TileKind,
    /// 밟을 때 나는 소리 파일 경로 (에셋 폴더 기준)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TileKind {
    #[default]
    Solid,
    /// 표면이 일렁이고 걸어 들어갈 수 없습니다.
    Water,
}
