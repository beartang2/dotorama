//! 저장 파일. 운영체제가 앱마다 정해 둔 자리에 하나만 둡니다.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use dotorama_engine::{Project, Save, Stage};

pub struct Saves {
    path: PathBuf,
    /// 마지막으로 쓴 내용. 달라진 것이 없으면 다시 쓰지 않습니다.
    written: String,
}

impl Saves {
    /// - Mac, iPhone: `Library/Application Support/<id>/save.json`
    /// - Windows: `%APPDATA%\<id>\save.json`
    /// - Linux: `~/.local/share/<id>/save.json`
    pub fn new(id: &str) -> Option<Self> {
        let Some(folder) = dirs::data_dir() else {
            log::warn!("저장할 폴더를 찾을 수 없어 저장하지 않습니다");
            return None;
        };
        Some(Self::at(&folder.join(id)))
    }

    fn at(folder: &Path) -> Self {
        Self { path: folder.join("save.json"), written: String::new() }
    }

    /// 이어 할 것이 있으면 엽니다. 읽을 수 없는 파일은 지우지 않고 옆으로 치워 둡니다.
    pub fn resume(&mut self, project: &Project) -> Option<Stage> {
        let text = fs::read_to_string(&self.path).ok()?;
        match Save::from_json(&text).and_then(|save| Stage::resume(project, &save)) {
            Ok(stage) => {
                log::info!("이어 하기: {}", self.path.display());
                self.written = text;
                Some(stage)
            }
            Err(error) => {
                let aside = self.path.with_file_name("save.broken.json");
                log::warn!("이어 할 수 없어 처음부터 시작합니다. {error:#}");
                match fs::rename(&self.path, &aside) {
                    Ok(()) => log::warn!("읽지 못한 파일은 {}로 옮겼습니다", aside.display()),
                    Err(e) => log::warn!("읽지 못한 파일을 옮기지 못했습니다: {e}"),
                }
                None
            }
        }
    }

    pub fn store(&mut self, stage: &Stage) {
        let Some(text) = stage.save().map(|save| save.to_json()) else { return };
        if text == self.written {
            return;
        }
        match self.write(&text) {
            Ok(()) => self.written = text,
            Err(error) => log::warn!("저장하지 못했습니다. {error:#}"),
        }
    }

    /// 쓰다가 꺼져도 앞의 저장이 깨지지 않게 임시 파일을 거칩니다.
    fn write(&self, text: &str) -> Result<()> {
        let folder = self.path.parent().context("저장 폴더")?;
        fs::create_dir_all(folder)?;
        let temporary = self.path.with_extension("json.tmp");
        fs::write(&temporary, text)?;
        fs::rename(&temporary, &self.path).with_context(|| self.path.display().to_string())
    }

    pub fn clear(&mut self) {
        self.written.clear();
        if let Err(error) = fs::remove_file(&self.path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("저장 파일을 지우지 못했습니다: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> Project {
        Project::open(concat!(env!("CARGO_MANIFEST_DIR"), "/../../games/lantern/assets")).unwrap()
    }

    #[test]
    fn stores_and_resumes_where_the_player_stood() {
        let dir = tempfile::tempdir().unwrap();
        let project = project();
        let mut stage = Stage::load(&project, "village").unwrap();
        stage.world.place_player(
            &stage.scene,
            [12.5, 13.5].into(),
            dotorama_engine::sim::Facing::Left,
        );
        stage.world.memory.set("coins", 3);
        let folder = dir.path().join("새 폴더");
        Saves::at(&folder).store(&stage);

        let mut saves = Saves::at(&folder);
        let back = saves.resume(&project).unwrap();
        assert_eq!(back.save(), stage.save());
        assert_eq!(back.world.memory.get("coins"), 3);
        saves.clear();
        assert!(saves.resume(&project).is_none());
        saves.clear();
    }

    #[test]
    fn broken_saves_are_set_aside_not_deleted() {
        let dir = tempfile::tempdir().unwrap();
        for text in
            ["{", r#"{"version": 1, "scene": "gone", "pos": [1, 1], "facing": "up", "memory": {}}"#]
        {
            fs::write(dir.path().join("save.json"), text).unwrap();
            assert!(Saves::at(dir.path()).resume(&project()).is_none());
            assert_eq!(fs::read_to_string(dir.path().join("save.broken.json")).unwrap(), text);
            assert!(!dir.path().join("save.json").exists());
        }
    }
}
