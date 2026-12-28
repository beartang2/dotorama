//! 조립 층: 파일을 읽고([`Project`]), 실행하고([`Stage`]), 그립니다([`View`]).
//!
//! 게임, Studio, Claude 도구는 모두 이 세 가지만 씁니다.

mod clock;
mod extract;
mod meter;
mod mix;
mod overlay;
mod pick;
mod project;
mod save;
mod stage;
mod terrain_mesh;
mod view;

pub use clock::Clock;
pub use extract::Shot;
pub use meter::Meter;
pub use overlay::{Hud, Spot};
pub use project::{Assets, Project};
pub use save::Save;
pub use stage::{Game, Stage};
pub use view::{Target, View};

pub use dotorama_assets as assets;
pub use dotorama_audio as audio;
pub use dotorama_render as render;
pub use dotorama_scene as scene;
pub use dotorama_sim as sim;
pub use dotorama_ui as ui;
pub use glam;
