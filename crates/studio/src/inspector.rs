//! 오른쪽 패널: 고른 엔티티와 환경의 값

use dotorama_engine::scene::{Color, Entity, Environment, Light, Mover};
use egui::{DragValue, Slider, Ui};

/// 값이 바뀌었으면 true
pub fn entity(ui: &mut Ui, entity: &mut Entity) -> bool {
    let before = entity.clone();
    grid(ui, "entity", |ui| {
        ui.label("위치 x, z");
        ui.horizontal(|ui| {
            for value in &mut entity.pos {
                ui.add(DragValue::new(value).speed(0.05).max_decimals(2));
            }
        });
        ui.end_row();
        ui.label("띄우기");
        ui.add(DragValue::new(&mut entity.lift).speed(0.02).range(0.0..=20.0).max_decimals(2));
        ui.end_row();
        if let Some(sprite) = &mut entity.sprite {
            ui.label("그림");
            ui.label(sprite.sheet.trim_start_matches("sprites/").trim_end_matches(".json"));
            ui.end_row();
            slider(ui, "흔들림", &mut sprite.sway, 0.0..=0.2);
            ui.label("좌우 뒤집기");
            ui.checkbox(&mut sprite.flip, "");
            ui.end_row();
        }
        if let Some(mover) = &mut entity.mover {
            ui.label("움직임");
            let (name, speed) = match mover {
                Mover::Player { speed } => ("플레이어", speed),
                Mover::Patrol { speed, .. } => ("순찰", speed),
                Mover::Wander { speed, .. } => ("어슬렁", speed),
            };
            ui.label(name);
            ui.end_row();
            slider(ui, "속도", speed, 0.0..=8.0);
        }
    });

    ui.add_space(6.0);
    let mut lit = entity.light.is_some();
    if ui.checkbox(&mut lit, "빛").changed() {
        entity.light = lit.then(|| Light {
            color: Color::rgb(255, 194, 125),
            intensity: 5.0,
            radius: 6.0,
            height: 1.0,
            flicker: 0.2,
            shadows: true,
        });
    }
    if let Some(light) = &mut entity.light {
        grid(ui, "light", |ui| {
            color(ui, "색", &mut light.color);
            slider(ui, "세기", &mut light.intensity, 0.0..=20.0);
            slider(ui, "거리", &mut light.radius, 0.5..=20.0);
            slider(ui, "높이", &mut light.height, 0.0..=6.0);
            slider(ui, "깜빡임", &mut light.flicker, 0.0..=1.0);
            ui.label("그림자");
            ui.checkbox(&mut light.shadows, "");
            ui.end_row();
        });
    }
    *entity != before
}

/// 값이 바뀌었으면 true
pub fn environment(ui: &mut Ui, env: &mut Environment) -> bool {
    let before = env.clone();
    section(ui, "해와 달", |ui| {
        slider(ui, "방향", &mut env.sun.azimuth, -180.0..=180.0);
        slider(ui, "고도", &mut env.sun.elevation, 1.0..=90.0);
        color(ui, "색", &mut env.sun.color);
        slider(ui, "세기", &mut env.sun.intensity, 0.0..=6.0);
    });
    section(ui, "주변 빛", |ui| {
        color(ui, "하늘", &mut env.ambient.sky);
        color(ui, "땅", &mut env.ambient.ground);
        slider(ui, "세기", &mut env.ambient.intensity, 0.0..=2.0);
    });
    section(ui, "안개", |ui| {
        color(ui, "색", &mut env.fog.color);
        slider(ui, "짙기", &mut env.fog.density, 0.0..=0.15);
        slider(ui, "시작 거리", &mut env.fog.start, 0.0..=60.0);
    });
    section(ui, "화면 효과", |ui| {
        slider(ui, "미니어처 흐림", &mut env.post.blur, 0.0..=2.0);
        slider(ui, "선명한 범위", &mut env.post.focus_range, 0.0..=12.0);
        slider(ui, "번짐", &mut env.post.bloom, 0.0..=0.6);
        slider(ui, "노출", &mut env.post.exposure, 0.2..=3.0);
        slider(ui, "채도", &mut env.post.saturation, 0.0..=2.0);
        slider(ui, "비네트", &mut env.post.vignette, 0.0..=1.0);
    });
    *env != before
}

fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    egui::CollapsingHeader::new(title).default_open(true).show(ui, |ui| grid(ui, title, add));
}

fn grid(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::Grid::new(id).num_columns(2).spacing([10.0, 6.0]).min_col_width(74.0).show(ui, add);
}

fn slider(ui: &mut Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    ui.label(label);
    ui.add(Slider::new(value, range).max_decimals(3));
    ui.end_row();
}

fn color(ui: &mut Ui, label: &str, value: &mut Color) {
    ui.label(label);
    ui.horizontal(|ui| {
        ui.color_edit_button_srgb(&mut value.0);
        ui.monospace(value.to_string());
    });
    ui.end_row();
}
