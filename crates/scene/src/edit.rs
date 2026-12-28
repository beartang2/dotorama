use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Entity, Problem, Scene};

/// 씬 편집 명령. 여러 개를 묶어 [`Scene::apply`]로 한 번에 적용합니다.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    /// 엔티티 추가
    Add { entity: Box<Entity> },
    /// 엔티티 일부 수정. 적은 필드만 바뀌고, null을 적으면 그 필드를 지웁니다.
    Update { id: String, set: Map<String, Value> },
    /// 엔티티 삭제
    Remove { id: String },
    /// 환경 일부 수정. 예: {"sun": {"elevation": 12}}
    Environment { set: Map<String, Value> },
    /// 카메라 일부 수정
    Camera { set: Map<String, Value> },
    /// 음악과 배경 소리 일부 수정. 예: {"music": {"file": "audio/village.ogg", "volume": 0.6}}
    Audio { set: Map<String, Value> },
    /// 지형 직사각형 칠하기. rect는 [x0, z0, x1, z1]이고 양 끝을 포함합니다.
    Paint {
        rect: [i32; 4],
        /// 타일 이름. 없으면 타일은 그대로
        #[serde(default)]
        tile: Option<String>,
        /// 반 칸 단위 높이 0~35. 없으면 높이는 그대로
        #[serde(default)]
        height: Option<u8>,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum EditError {
    #[error("{index}번째 명령: {message}")]
    Command { index: usize, message: String },
    #[error("적용하면 씬이 깨집니다.\n{}", list(.0))]
    Invalid(Vec<Problem>),
}

fn list(problems: &[Problem]) -> String {
    problems.iter().map(|p| format!("- {p}")).collect::<Vec<_>>().join("\n")
}

impl Scene {
    /// 명령을 순서대로 적용합니다. 하나라도 실패하면 씬은 전혀 바뀌지 않습니다.
    pub fn apply(&mut self, edits: &[Edit]) -> Result<(), EditError> {
        let mut next = self.clone();
        for (index, edit) in edits.iter().enumerate() {
            next.apply_one(edit).map_err(|message| EditError::Command { index, message })?;
        }
        let problems = next.validate();
        if !problems.is_empty() {
            return Err(EditError::Invalid(problems));
        }
        *self = next;
        Ok(())
    }

    fn apply_one(&mut self, edit: &Edit) -> Result<(), String> {
        match edit {
            Edit::Add { entity } => {
                if self.entity(&entity.id).is_some() {
                    return Err(format!("`{}`는 이미 있습니다. update를 쓰세요", entity.id));
                }
                self.entities.push((**entity).clone());
            }
            Edit::Update { id, set } => {
                let i = self.index_of(id)?;
                self.entities[i] = merged(&self.entities[i], set)?;
            }
            Edit::Remove { id } => {
                let i = self.index_of(id)?;
                self.entities.remove(i);
            }
            Edit::Environment { set } => self.environment = merged(&self.environment, set)?,
            Edit::Camera { set } => self.camera = merged(&self.camera, set)?,
            Edit::Audio { set } => self.audio = merged(&self.audio, set)?,
            Edit::Paint { rect, tile, height } => {
                let [x0, z0, x1, z1] = *rect;
                if x0 > x1 || z0 > z1 {
                    return Err("rect는 [x0, z0, x1, z1] 순서이고 x0≤x1, z0≤z1이어야 합니다".into());
                }
                if height.is_some_and(|h| h > 35) {
                    return Err("height는 0~35입니다".into());
                }
                let glyph = tile.as_deref().map(|name| self.glyph_for(name)).transpose()?;
                self.terrain.paint(*rect, glyph, *height);
            }
        }
        Ok(())
    }

    fn index_of(&self, id: &str) -> Result<usize, String> {
        self.entities.iter().position(|e| e.id == id).ok_or_else(|| {
            let ids: Vec<_> = self.entities.iter().map(|e| e.id.as_str()).collect();
            format!("`{id}` 엔티티가 없습니다. 있는 id: {}", ids.join(", "))
        })
    }

    /// 타일 이름에 해당하는 글자를 찾고, 처음 쓰는 타일이면 빈 글자를 배정합니다.
    fn glyph_for(&mut self, tile: &str) -> Result<char, String> {
        if let Some((glyph, _)) = self.terrain.legend.iter().find(|(_, name)| *name == tile) {
            return Ok(*glyph);
        }
        let glyph = tile
            .chars()
            .chain('a'..='z')
            .chain('A'..='Z')
            .find(|c| c.is_ascii_alphabetic() && !self.terrain.legend.contains_key(c))
            .ok_or("쓸 수 있는 글자가 남지 않았습니다")?;
        self.terrain.legend.insert(glyph, tile.to_owned());
        Ok(glyph)
    }
}

/// JSON Merge Patch(RFC 7396)로 일부 필드만 바꿉니다.
fn merged<T: Serialize + for<'de> Deserialize<'de>>(
    current: &T,
    set: &Map<String, Value>,
) -> Result<T, String> {
    let mut value = serde_json::to_value(current).map_err(|e| e.to_string())?;
    merge(&mut value, &Value::Object(set.clone()));
    serde_json::from_value(value).map_err(|e| e.to_string())
}

fn merge(target: &mut Value, patch: &Value) {
    let Value::Object(patch) = patch else {
        *target = patch.clone();
        return;
    };
    // `mover`처럼 종류가 있는 값은 종류가 바뀌면 이전 종류의 필드가 남지 않게 새로 씁니다.
    let kind_changes = patch.get("kind").is_some_and(|k| target.get("kind") != Some(k));
    if !target.is_object() || kind_changes {
        *target = Value::Object(Map::new());
    }
    let object = target.as_object_mut().expect("바로 위에서 객체로 만들었습니다");
    for (key, value) in patch {
        if value.is_null() {
            object.shift_remove(key);
        } else {
            merge(object.entry(key.clone()).or_insert(Value::Null), value);
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::{Mover, test_scene};

    fn edits(value: Value) -> Vec<Edit> {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn partial_update_keeps_other_fields() {
        let mut scene = test_scene::small();
        scene
            .apply(&edits(json!([
                {"op": "update", "id": "lamp", "set": {"light": {"intensity": 3.0}}},
                {"op": "environment", "set": {"sun": {"elevation": 12}}},
                {"op": "update", "id": "hero", "set": {"mover": null}}
            ])))
            .unwrap();
        let light = scene.entity("lamp").unwrap().light.as_ref().unwrap();
        assert_eq!((light.intensity, light.color.to_string()), (3.0, "#ffcc88".into()));
        assert_eq!(scene.environment.sun.elevation, 12.0);
        assert_eq!(scene.environment.sun.azimuth, 50.0);
        assert_eq!(scene.entity("hero").unwrap().mover, None);
    }

    #[test]
    fn changing_mover_kind_drops_old_fields() {
        let mut scene = test_scene::small();
        let set = json!({"mover": {"kind": "wander", "range": 1.0}});
        scene.apply(&edits(json!([{"op": "update", "id": "hero", "set": set}]))).unwrap();
        let mover = scene.entity("hero").unwrap().mover.clone();
        assert_eq!(mover, Some(Mover::Wander { range: 1.0, speed: 1.0 }));
    }

    #[test]
    fn failed_batch_changes_nothing() {
        let mut scene = test_scene::small();
        let before = scene.clone();
        let err = scene
            .apply(&edits(json!([
                {"op": "remove", "id": "lamp"},
                {"op": "remove", "id": "없는것"}
            ])))
            .unwrap_err();
        assert!(err.to_string().contains("있는 id: hero"));
        assert_eq!(scene, before);

        let err = scene.apply(&edits(json!([{"op": "remove", "id": "hero"}]))).unwrap_err();
        assert!(err.to_string().contains("camera.follow"), "{err}");
        assert_eq!(scene, before);
    }

    #[test]
    fn painting_a_new_tile_extends_the_legend() {
        let mut scene = test_scene::small();
        scene
            .apply(&edits(json!([
                {"op": "paint", "rect": [0, 0, 1, 0], "tile": "sand", "height": 1}
            ])))
            .unwrap();
        assert_eq!(scene.terrain.tile(0, 0), Some("sand"));
        assert_eq!(scene.terrain.height(1, 0), Some(0.5));
        assert_eq!(scene.terrain.tile(2, 1), Some("stone"), "s는 stone이 그대로 씁니다");
    }
}
