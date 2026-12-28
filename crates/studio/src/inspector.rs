//! 오른쪽 패널: 고른 엔티티와 환경의 값

use std::collections::BTreeMap;

use dotorama_engine::Project;
use dotorama_engine::scene::{
    Choice, Color, Door, Entity, Environment, Heading, Light, Mover, Talk,
};
use egui::{ComboBox, DragValue, Slider, TextEdit, Ui};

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

/// 대사 편집. 값이 바뀌었으면 true
pub fn talk(ui: &mut Ui, entity: &mut Entity) -> bool {
    let before = entity.talk.clone();
    let mut talks = entity.talk.is_some();
    if ui.checkbox(&mut talks, "대사").changed() {
        entity.talk = talks.then(|| Talk {
            name: String::new(),
            lines: vec!["새 대사".into()],
            again: Vec::new(),
            choices: Vec::new(),
            set: Default::default(),
            cases: Vec::new(),
            reach: 1.5,
            voice: 1.0,
        });
    }
    let Some(talk) = &mut entity.talk else { return entity.talk != before };
    grid(ui, "talk", |ui| {
        ui.label("이름");
        ui.add(TextEdit::singleline(&mut talk.name).hint_text("없으면 비워 두기"));
        ui.end_row();
        slider(ui, "거리", &mut talk.reach, 0.3..=4.0);
        slider(ui, "목소리 높이", &mut talk.voice, 0.25..=3.0);
    });
    lines(ui, "처음 하는 말", &mut talk.lines, 1);
    answers(ui, &mut talk.choices);
    lines(ui, "두 번째부터", &mut talk.again, 0);
    for case in &mut talk.cases {
        lines(ui, &format!("`{}`를 기억할 때", case.when), &mut case.lines, 1);
        answers(ui, &mut case.choices);
        remembers(ui, &case.set);
    }
    remembers(ui, &talk.set);
    entity.talk != before
}

/// 대사 목록. `least`개보다 적게 지울 수는 없습니다.
fn lines(ui: &mut Ui, title: &str, lines: &mut Vec<String>, least: usize) {
    ui.add_space(4.0);
    ui.weak(title);
    let mut remove = None;
    let removable = lines.len() > least;
    // 줄마다 다시 재면 단추가 넘친 만큼 패널이 점점 넓어집니다.
    let width = ui.available_width() - 46.0;
    for (i, line) in lines.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.add(TextEdit::multiline(line).desired_rows(1).desired_width(width));
            if ui.add_enabled(removable, egui::Button::new("×").small()).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        lines.remove(i);
    }
    if ui.small_button("+ 대사").clicked() {
        lines.push("새 대사".into());
    }
}

fn answers(ui: &mut Ui, choices: &mut Vec<Choice>) {
    let mut remove = None;
    for (i, choice) in choices.iter_mut().enumerate() {
        ui.add_space(4.0);
        ui.push_id(i, |ui| {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("대답");
                    ui.add(TextEdit::singleline(&mut choice.text).desired_width(150.0));
                    if ui.small_button("×").clicked() {
                        remove = Some(i);
                    }
                });
                lines(ui, "고르면 하는 말", &mut choice.lines, 0);
                ui.checkbox(&mut choice.ask_again, "다음에 다시 묻기");
                remembers(ui, &choice.set);
            });
        });
    }
    if let Some(i) = remove {
        choices.remove(i);
        // 하나만 남으면 고를 것이 없습니다.
        if choices.len() == 1 {
            choices.clear();
        }
    }
    let first = choices.is_empty();
    if choices.len() < 4
        && ui.small_button(if first { "+ 대답 고르기" } else { "+ 대답" }).clicked()
    {
        let mut add = |text: &str| {
            let set = Default::default();
            choices.push(Choice { text: text.into(), lines: Vec::new(), set, ask_again: false });
        };
        if first {
            add("네");
            add("아니요");
        } else {
            add("글쎄요");
        }
    }
}

/// 기억 이름은 여러 씬이 함께 쓰므로 여기서 고치지 않고 보여 주기만 합니다.
fn remembers(ui: &mut Ui, set: &BTreeMap<String, i32>) {
    if !set.is_empty() {
        let list: Vec<_> = set.iter().map(|(name, value)| format!("{name} = {value}")).collect();
        ui.weak(format!("기억하기: {}", list.join(", ")));
    }
}

/// 문 편집. 값이 바뀌었으면 true
pub fn door(ui: &mut Ui, entity: &mut Entity, project: &Project, scenes: &[String]) -> bool {
    let before = entity.door.clone();
    let mut opens = entity.door.is_some();
    if ui.checkbox(&mut opens, "문").on_hover_text("다른 씬으로 넘어갑니다").changed() {
        let scene = scenes.first().cloned().unwrap_or_default();
        entity.door = opens.then(|| Door {
            to: places(project, &scene).into_iter().next().unwrap_or_default(),
            scene,
            enter: Heading::Up,
            size: [1.0, 0.7],
            sound: None,
        });
    }
    let Some(door) = &mut entity.door else { return entity.door != before };
    grid(ui, "door", |ui| {
        ui.label("갈 씬");
        let old = door.scene.clone();
        ComboBox::from_id_salt("door scene").selected_text(&old).show_ui(ui, |ui| {
            for name in scenes {
                ui.selectable_value(&mut door.scene, name.clone(), name);
            }
        });
        if door.scene != old {
            door.to = places(project, &door.scene).into_iter().next().unwrap_or_default();
        }
        ui.end_row();
        ui.label("도착할 곳");
        let selected = door.to.clone();
        ComboBox::from_id_salt("door to").selected_text(selected).show_ui(ui, |ui| {
            for id in places(project, &door.scene) {
                ui.selectable_value(&mut door.to, id.clone(), id);
            }
        });
        ui.end_row();
        ui.label("들어가는 방향");
        ui.horizontal(|ui| {
            for (heading, name) in [
                (Heading::Up, "위"),
                (Heading::Down, "아래"),
                (Heading::Left, "왼쪽"),
                (Heading::Right, "오른쪽"),
            ] {
                ui.selectable_value(&mut door.enter, heading, name);
            }
        });
        ui.end_row();
        slider(ui, "너비", &mut door.size[0], 0.3..=4.0);
        slider(ui, "깊이", &mut door.size[1], 0.3..=4.0);
    });
    entity.door != before
}

/// 그 씬에서 도착할 수 있는 엔티티. 문을 앞에 둡니다.
fn places(project: &Project, scene: &str) -> Vec<String> {
    let Ok(scene) = project.load_scene(scene) else { return Vec::new() };
    let mut list: Vec<_> =
        scene.entities.iter().map(|e| (e.door.is_none(), e.id.clone())).collect();
    list.sort();
    list.into_iter().map(|(_, id)| id).collect()
}
