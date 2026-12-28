use anyhow::{Context, Result, ensure};
use dotorama_sim::{Facing, Memory};
use glam::Vec2;
use serde::{Deserialize, Serialize};

/// 형식을 바꾸면 올립니다. 옛 파일을 잘못 읽는 것보다 읽지 않는 편이 안전합니다.
const VERSION: u32 = 1;

/// 이어 하는 데 필요한 것 전부: 어디에 서 있었고 무엇을 기억하는지.
///
/// 주민의 위치 같은 것은 적지 않습니다. 씬은 파일에 적힌 처음 상태로 열리고,
/// 달라진 점은 게임이 기억을 보고 다시 입힙니다.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Save {
    version: u32,
    pub scene: String,
    pub pos: [f32; 2],
    pub facing: Facing,
    pub memory: Memory,
}

impl Save {
    pub(crate) fn new(scene: &str, at: Vec2, facing: Facing, memory: &Memory) -> Self {
        Self {
            version: VERSION,
            scene: scene.to_owned(),
            pos: at.to_array(),
            facing,
            memory: memory.clone(),
        }
    }

    pub fn from_json(text: &str) -> Result<Self> {
        let save: Self = serde_json::from_str(text).context("저장 파일이 깨졌습니다")?;
        ensure!(save.version == VERSION, "다른 버전({})에서 저장한 파일입니다", save.version);
        Ok(save)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("저장 값은 항상 JSON으로 바뀝니다") + "\n"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_unknown_versions() {
        let mut memory = Memory::default();
        memory.set("met/village/girl", 1);
        let save = Save::new("village", Vec2::new(3.5, 4.25), Facing::Left, &memory);
        assert_eq!(Save::from_json(&save.to_json()).unwrap(), save);
        let newer = save.to_json().replace("\"version\": 1", "\"version\": 99");
        assert!(Save::from_json(&newer).unwrap_err().to_string().contains("99"));
        assert!(Save::from_json("{").is_err());
    }
}
