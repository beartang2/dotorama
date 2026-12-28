//! 도구 막대: 고르기, 바닥 칠하기, 높이 바꾸기

use std::collections::BTreeMap;

use dotorama_engine::assets::Tiles;
use egui::{Color32, ColorImage, Key, Modifiers, TextureHandle, TextureOptions, Ui};

use crate::brush::{MAX_SIZE, Paint};
use crate::palette::Palette;
use crate::session::Session;
use crate::theme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Select,
    Tile,
    Height,
    Place,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Shape {
    #[default]
    Raise,
    Lower,
    Flatten,
}

pub struct Toolbar {
    pub tool: Tool,
    pub size: i32,
    shape: Shape,
    tile: String,
    /// 타일 그림. 파일이 바뀌면 새로 만듭니다.
    icons: BTreeMap<String, TextureHandle>,
    /// 어떤 타일셋의 어떤 판으로 만든 그림인지
    icons_for: Option<(u64, String)>,
    pub palette: Palette,
}

impl Default for Toolbar {
    fn default() -> Self {
        Self {
            tool: Tool::default(),
            size: 1,
            shape: Shape::default(),
            tile: String::new(),
            icons: BTreeMap::new(),
            icons_for: None,
            palette: Palette::default(),
        }
    }
}

impl Toolbar {
    /// 지금 고른 붓. 고르기 도구면 `None`
    pub fn paint(&self) -> Option<Paint<'_>> {
        match (self.tool, self.shape) {
            (Tool::Select | Tool::Place, _) => None,
            (Tool::Tile, _) => Some(Paint::Tile(&self.tile)),
            (Tool::Height, Shape::Raise) => Some(Paint::Raise),
            (Tool::Height, Shape::Lower) => Some(Paint::Lower),
            (Tool::Height, Shape::Flatten) => Some(Paint::Flatten),
        }
    }

    pub fn show(&mut self, ui: &mut Ui, session: &Session) {
        let (tiles, version) = (&session.stage.assets.tiles, session.version());
        self.refresh(ui, tiles, (version, session.stage.scene.tileset.clone()));
        for (tool, name, hint) in [
            (Tool::Select, "고르기", "눌러서 고르고 끌어서 옮깁니다 (V)"),
            (Tool::Tile, "바닥", "바닥 타일을 칠합니다 (B)"),
            (Tool::Height, "높이", "땅을 높이거나 낮춥니다 (H)"),
            (Tool::Place, "놓기", "새 물체나 사람을 놓습니다 (N)"),
        ] {
            ui.selectable_value(&mut self.tool, tool, name).on_hover_text(hint);
        }
        if self.tool == Tool::Select {
            ui.separator();
            ui.weak("끌기: 옮기기   Shift: 반 칸씩   Esc: 취소");
            return;
        }
        ui.separator();
        if self.tool == Tool::Place {
            self.palette.refresh(ui, &session.project, version);
            self.palette.show(ui);
            return;
        }
        ui.label("붓");
        ui.add(egui::Slider::new(&mut self.size, 1..=MAX_SIZE).suffix("칸"))
            .on_hover_text("[ 와 ] 로 바꿀 수 있습니다");
        ui.separator();
        if self.tool == Tool::Height {
            for (shape, name, hint) in [
                (Shape::Raise, "높이기", "한 번 지나갈 때마다 반 칸"),
                (Shape::Lower, "낮추기", "한 번 지나갈 때마다 반 칸"),
                (Shape::Flatten, "평평하게", "처음 누른 칸의 높이에 맞춥니다"),
            ] {
                ui.selectable_value(&mut self.shape, shape, name).on_hover_text(hint);
            }
            return;
        }
        for (name, icon) in &self.icons {
            let image = egui::Image::new(icon).fit_to_exact_size(egui::vec2(22.0, 22.0));
            let chosen = self.tile == *name;
            if ui.add(egui::Button::image(image).selected(chosen)).on_hover_text(name).clicked() {
                self.tile = name.clone();
            }
        }
        ui.colored_label(theme::LAMP, &self.tile);
    }

    fn refresh(&mut self, ui: &Ui, tiles: &Tiles, version: (u64, String)) {
        if self.icons_for.as_ref() == Some(&version) {
            return;
        }
        self.icons_for = Some(version);
        self.icons.clear();
        for (name, def) in &tiles.def.tiles {
            let Some(layer) = def.top.first().and_then(|i| tiles.layers.get(*i as usize)) else {
                continue;
            };
            // 알파에는 빛나는 정도가 들어 있으므로 색만 씁니다.
            let pixels = layer.pixels.as_chunks::<4>().0;
            let pixels: Vec<_> =
                pixels.iter().map(|[r, g, b, _]| Color32::from_rgb(*r, *g, *b)).collect();
            let image = ColorImage::new([layer.width as usize, layer.height as usize], pixels);
            let icon = ui.ctx().load_texture(name, image, TextureOptions::NEAREST);
            self.icons.insert(name.clone(), icon);
        }
        if !self.icons.contains_key(&self.tile) {
            self.tile = self.icons.keys().next().cloned().unwrap_or_default();
        }
    }

    pub fn shortcuts(&mut self, input: &mut egui::InputState) {
        let mut pressed = |key| input.consume_key(Modifiers::NONE, key);
        for (key, tool) in [
            (Key::V, Tool::Select),
            (Key::B, Tool::Tile),
            (Key::H, Tool::Height),
            (Key::N, Tool::Place),
        ] {
            if pressed(key) {
                self.tool = tool;
            }
        }
        let step = i32::from(pressed(Key::CloseBracket)) - i32::from(pressed(Key::OpenBracket));
        self.size = (self.size + step).clamp(1, MAX_SIZE);
    }
}
