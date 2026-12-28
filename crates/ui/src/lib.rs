//! 화면 위에 겹쳐 그리는 것: 도트 글자, 대화창, 말풍선, 성능 표시.
//!
//! 결과는 [`Quad`] 목록과 글자 그림판([`Atlas`])뿐이고, 그래픽 카드는 모릅니다.
//! 좌표는 "가상 픽셀"입니다. 화면 크기에 맞는 정수 배로 키우므로 글자 도트가 뭉개지지 않습니다.

mod atlas;
mod canvas;
mod font;
mod widgets;

pub use atlas::{ATLAS_SIDE, Atlas};
pub use canvas::{Canvas, Quad, Rgba};
pub use font::{Font, Glyph, Line};
pub use widgets::{Answers, Menu, Speech, curtain, dialogue, menu, menu_button, prompt, stats};
