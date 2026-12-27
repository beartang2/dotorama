//! 마지막으로 연 프로젝트를 기억합니다.

use std::path::{Path, PathBuf};

fn store() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".dotorama-studio"))
}

/// 마지막 프로젝트. 없으면 앱에 들어 있는 데모를 엽니다.
pub fn find() -> Option<PathBuf> {
    let saved =
        store().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| PathBuf::from(t.trim()));
    let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_owned()));
    let bundled = beside.map(|dir| [dir.join("assets"), dir.join("../Resources/assets")]);
    saved
        .into_iter()
        .chain(bundled.into_iter().flatten())
        .chain([PathBuf::from("games/lantern/assets")])
        .find(|p| p.join("scenes").is_dir())
}

pub fn remember(project: &Path) {
    let full = project.canonicalize().unwrap_or_else(|_| project.to_owned());
    if let Some(store) = store()
        && let Err(error) = std::fs::write(store, full.display().to_string())
    {
        log::warn!("마지막 프로젝트를 기억하지 못했습니다: {error}");
    }
}
