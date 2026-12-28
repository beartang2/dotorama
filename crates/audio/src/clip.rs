use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, ensure};
use kira::sound::streaming::StreamingSoundData;

/// 재생할 수 있다고 확인된 소리 파일.
///
/// 고친 시각까지 비교하므로 실행 중에 파일을 바꾸면 다른 소리로 취급되어 새로 읽힙니다.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Clip {
    path: PathBuf,
    modified: Option<SystemTime>,
    length: Duration,
}

impl Clip {
    /// 머리 부분만 읽어 형식과 길이를 확인합니다. 소리를 다 풀지 않으므로 빠릅니다.
    pub fn open(path: &Path) -> Result<Self> {
        let modified = path
            .metadata()
            .with_context(|| format!("소리 파일이 없습니다: {}", path.display()))?
            .modified()
            .ok();
        let sound = StreamingSoundData::from_file(path).with_context(|| {
            format!("{}: 읽을 수 없는 소리입니다. ogg(Vorbis)나 wav로 저장하세요", path.display())
        })?;
        let length = sound.duration();
        ensure!(!length.is_zero(), "{}: 길이가 0인 소리입니다", path.display());
        Ok(Self { path: path.to_owned(), modified, length })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn length(&self) -> Duration {
        self.length
    }
}
