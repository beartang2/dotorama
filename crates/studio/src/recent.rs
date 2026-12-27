//! 처음 열 프로젝트를 고르고, 마지막으로 연 것을 기억합니다.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
}

fn store() -> Option<PathBuf> {
    Some(home()?.join(".dotorama-studio"))
}

fn is_project(path: &Path) -> bool {
    path.join("scenes").is_dir()
}

/// 마지막 프로젝트. 없으면 앱에 들어 있는 데모의 복사본을 엽니다.
pub fn find() -> Option<PathBuf> {
    let saved = store().and_then(|p| fs::read_to_string(p).ok());
    if let Some(path) = saved.map(|t| PathBuf::from(t.trim())).filter(|p| is_project(p)) {
        return Some(path);
    }
    let dir = std::env::current_exe().ok()?.parent()?.to_owned();
    let bundled = [dir.join("assets"), dir.join("../Resources/assets")];
    let demo = bundled.into_iter().find(|p| is_project(p))?;
    match working_copy(&demo, &home()?) {
        Ok(copy) => Some(copy),
        Err(error) => {
            log::warn!("데모를 복사하지 못해 원본을 엽니다. 저장이 안 될 수 있습니다: {error}");
            Some(demo)
        }
    }
}

/// 앱 안의 파일을 고치면 맥에서 서명이 깨지고, 설치 폴더는 쓰기가 막혀 있기도 합니다.
/// 그래서 홈 폴더로 한 번 복사해 두고 그것을 엽니다. 이미 있으면 손댄 내용을 지키려고 그대로 씁니다.
fn working_copy(demo: &Path, home: &Path) -> io::Result<PathBuf> {
    let target = home.join("Dotorama/lantern-demo");
    if !is_project(&target) {
        copy_dir(demo, &target)?;
    }
    Ok(target)
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

pub fn remember(project: &Path) {
    let full = project.canonicalize().unwrap_or_else(|_| project.to_owned());
    if let Some(store) = store()
        && let Err(error) = fs::write(store, full.display().to_string())
    {
        log::warn!("마지막 프로젝트를 기억하지 못했습니다: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_copy_keeps_later_edits() {
        let home = tempfile::tempdir().unwrap();
        let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/lantern/assets");
        let copy = working_copy(&demo, home.path()).unwrap();
        let scene = copy.join("scenes/village.json");
        assert!(scene.is_file() && copy.join("sprites/hero.png").is_file());
        fs::write(&scene, "내가 고친 내용").unwrap();
        working_copy(&demo, home.path()).unwrap();
        assert_eq!(fs::read_to_string(&scene).unwrap(), "내가 고친 내용");
    }
}
