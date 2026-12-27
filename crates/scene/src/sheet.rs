use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::Color;

/// 스프라이트 시트 설명. 프레임은 이미지에서 왼쪽 위부터 셉니다.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SheetDef {
    /// PNG 파일 이름 (이 JSON과 같은 폴더)
    pub image: String,
    /// 한 프레임의 [너비, 높이] 픽셀
    pub frame: [u32; 2],
    /// 1칸에 들어가는 픽셀 수
    #[serde(default = "sixteen")]
    pub pixels_per_unit: f32,
    /// 스스로 빛나는 색. 이 색 픽셀은 어두워도 밝게 보이고 번집니다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub glow: Vec<Color>,
    pub anims: BTreeMap<String, AnimDef>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnimDef {
    pub frames: Vec<u32>,
    #[serde(default = "eight")]
    pub fps: f32,
}

impl AnimDef {
    /// 재생 시간(초)에 보여 줄 프레임 번호. 끝나면 처음으로 돌아갑니다.
    pub fn frame_at(&self, seconds: f32) -> u32 {
        if self.frames.is_empty() {
            return 0;
        }
        let step = (seconds.max(0.0) * self.fps) as usize;
        self.frames[step % self.frames.len()]
    }
}

fn sixteen() -> f32 {
    16.0
}
fn eight() -> f32 {
    8.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animation_loops() {
        let anim = AnimDef { frames: vec![4, 5, 6], fps: 10.0 };
        assert_eq!(anim.frame_at(0.0), 4);
        assert_eq!(anim.frame_at(0.25), 6);
        assert_eq!(anim.frame_at(0.31), 4);
    }
}
