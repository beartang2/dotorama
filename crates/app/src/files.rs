use std::path::PathBuf;

use anyhow::{Context, Result};
use dotorama_engine::Project;

/// 실행 방식마다 다른 에셋 위치를 차례로 찾습니다.
pub fn find_assets(dev: Option<&str>) -> Result<Project> {
    let mut places: Vec<PathBuf> = Vec::new();
    places.extend(std::env::var_os("DOTORAMA_ASSETS").map(PathBuf::from));
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_owned())) {
        // Windows, Linux, iOS: 실행 파일 옆. macOS 앱: Contents/MacOS 옆의 Resources
        places.push(dir.join("assets"));
        places.push(dir.join("../Resources/assets"));
    }
    places.extend(dev.map(PathBuf::from));
    let found = places.iter().find(|p| p.join("scenes").is_dir()).with_context(|| {
        let list: Vec<_> = places.iter().map(|p| format!("- {}", p.display())).collect();
        format!("에셋 폴더를 찾을 수 없습니다. 찾아본 곳:\n{}", list.join("\n"))
    })?;
    Project::open(found)
}
