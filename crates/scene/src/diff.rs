use std::fmt;

use crate::Scene;

/// 두 씬 사이에서 바뀐 것 하나. Studio가 "방금 바뀐 것"을 보여 줄 때 씁니다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Added(String),
    Removed(String),
    Updated(String),
    /// 바뀐 칸 수
    Terrain(usize),
    Environment,
    Camera,
    Audio,
}

impl fmt::Display for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Added(id) => write!(f, "{id} 추가"),
            Self::Removed(id) => write!(f, "{id} 삭제"),
            Self::Updated(id) => write!(f, "{id} 수정"),
            Self::Terrain(cells) => write!(f, "지형 {cells}칸"),
            Self::Environment => write!(f, "환경"),
            Self::Camera => write!(f, "카메라"),
            Self::Audio => write!(f, "소리"),
        }
    }
}

pub fn diff(old: &Scene, new: &Scene) -> Vec<Change> {
    let mut out = Vec::new();
    for entity in &new.entities {
        match old.entity(&entity.id) {
            None => out.push(Change::Added(entity.id.clone())),
            Some(before) if before != entity => out.push(Change::Updated(entity.id.clone())),
            Some(_) => {}
        }
    }
    for entity in &old.entities {
        if new.entity(&entity.id).is_none() {
            out.push(Change::Removed(entity.id.clone()));
        }
    }
    let (a, b) = (&old.terrain, &new.terrain);
    let mut cells = 0;
    for z in 0..a.depth().max(b.depth()) as i32 {
        for x in 0..a.width().max(b.width()) as i32 {
            cells += usize::from(a.tile(x, z) != b.tile(x, z) || a.height(x, z) != b.height(x, z));
        }
    }
    if cells > 0 || old.tileset != new.tileset {
        out.push(Change::Terrain(cells));
    }
    if old.environment != new.environment {
        out.push(Change::Environment);
    }
    if old.camera != new.camera {
        out.push(Change::Camera);
    }
    if old.audio != new.audio {
        out.push(Change::Audio);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_scene;

    #[test]
    fn lists_what_changed() {
        let old = test_scene::small();
        assert_eq!(diff(&old, &old), []);
        let mut new = old.clone();
        new.entities[0].pos = [1.0, 1.0];
        new.entities[1].id = "lamp2".into();
        new.terrain.paint([0, 0, 1, 1], None, Some(3));
        new.camera.pitch = 40.0;
        new.audio.music = Some(crate::Track { file: "a.ogg".into(), volume: 0.5 });
        let text: Vec<_> = diff(&old, &new).iter().map(ToString::to_string).collect();
        assert_eq!(text, ["hero 수정", "lamp2 추가", "lamp 삭제", "지형 4칸", "카메라", "소리"]);
    }
}
