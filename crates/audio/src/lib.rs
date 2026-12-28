//! 소리를 냅니다. 무엇을 얼마나 크게 낼지는 엔진이 [`Mix`]로 정하고 여기서는 그대로 따릅니다.
//!
//! 소리 장치가 없으면 조용히 아무것도 하지 않습니다. CI와 화면 없는 서버에서도 게임이 돌아야 하기 때문입니다.

mod clip;
mod speaker;

pub use clip::Clip;
pub use speaker::Speaker;

/// 계속 반복되는 소리 하나
#[derive(Clone, Debug, PartialEq)]
pub struct Loop {
    pub clip: Clip,
    /// 0이면 무음, 1이면 파일 그대로
    pub gain: f32,
    /// -1 왼쪽 ~ 1 오른쪽
    pub pan: f32,
}

/// 한 번 나고 끝나는 소리
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub clip: Clip,
    pub gain: f32,
    pub pan: f32,
    /// 재생 속도. 2면 한 옥타브 높고 절반 길이
    pub pitch: f32,
}

/// 지금 들려야 하는 소리 전체
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mix {
    /// 목록에서 빠진 반복음은 서서히 사라집니다.
    pub loops: Vec<Loop>,
    pub hits: Vec<Hit>,
}
