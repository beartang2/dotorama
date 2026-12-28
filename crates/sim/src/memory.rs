use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 씬을 옮겨도, 저장했다 불러와도 남는 기억. 이름마다 숫자 하나이고 적지 않은 이름은 0입니다.
///
/// 참/거짓은 1과 0으로, 개수는 그대로 적습니다. 씬 파일의 `set`과 `when`이 쓰는 이름에는
/// `/`를 쓸 수 없으므로, 게임 코드는 `lamp_off/village/lamp_1`처럼 `/`를 넣어 겹치지 않게 합니다.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Memory(BTreeMap<String, i32>);

impl Memory {
    pub fn get(&self, name: &str) -> i32 {
        self.0.get(name).copied().unwrap_or(0)
    }

    pub fn has(&self, name: &str) -> bool {
        self.get(name) != 0
    }

    pub fn set(&mut self, name: &str, value: i32) {
        // 0은 적지 않은 것과 같으므로 지워 두면 저장 파일이 깨끗합니다.
        if value == 0 {
            self.0.remove(name);
        } else {
            self.0.insert(name.to_owned(), value);
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, i32)> {
        self.0.iter().map(|(name, value)| (name.as_str(), *value))
    }
}
