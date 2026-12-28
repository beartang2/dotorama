use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context as _;
use dotorama_engine::render::Gpu;
use dotorama_engine::scene::{Edit, Entity, Environment, Mover, Scene};
use dotorama_engine::sim::Input;
use dotorama_engine::{Meter, Shot};
use egui::{Align, CentralPanel, Key, Layout, Modifiers, Panel, RichText, ScrollArea, Sense};

use crate::brush::{Stroke, footprint};
use crate::history::Direction;
use crate::lens::Lens;
use crate::session::Session;
use crate::toolbar::{Tool, Toolbar};
use crate::viewport::Viewport;
use crate::{inspector, recent, theme};

pub struct Ui {
    session: Option<Session>,
    failure: Option<String>,
    viewport: Viewport,
    /// 씬 그림이 차지한 크기(포인트)
    area: egui::Vec2,
    shot: Shot,
    selected: Option<String>,
    filter: String,
    draft: Option<Draft>,
    toolbar: Toolbar,
    grab: Option<Grab>,
    pub meter: Meter,
}

/// 드래그하는 동안의 값. 마우스를 놓으면 파일에 저장합니다.
enum Draft {
    Entity(Box<Entity>),
    Environment(Box<Environment>),
    Terrain(Stroke),
}

/// 끌고 있는 엔티티
struct Grab {
    id: String,
    /// 누른 곳에서 발까지. 머리를 잡고 끌어도 발이 갑자기 옮겨 오지 않게 합니다.
    offset: egui::Vec2,
}

/// 화면에서 이만큼(포인트) 가까우면 표시점을 누른 것으로 봅니다.
const NEAR: f32 = 12.0;

impl Ui {
    pub fn new(project: Option<PathBuf>) -> Self {
        let mut ui = Self {
            session: None,
            failure: None,
            viewport: Viewport::default(),
            area: egui::Vec2::new(960.0, 540.0),
            shot: Shot::default(),
            selected: None,
            filter: String::new(),
            draft: None,
            toolbar: Toolbar::default(),
            grab: None,
            meter: Meter::default(),
        };
        if let Some(path) = project {
            ui.open(path);
        }
        ui
    }

    fn open(&mut self, path: PathBuf) {
        match Session::open(path.clone()) {
            Ok(session) => {
                recent::remember(&path);
                self.session = Some(session);
                self.failure = None;
                self.selected = None;
                self.shot = Shot::default();
                self.viewport.forget();
            }
            Err(error) => self.failure = Some(format!("{error:#}")),
        }
    }

    /// 다른 씬으로 옮겨 왔으므로 앞 씬에서 고르고 만지던 것을 내려놓습니다.
    fn scene_changed(&mut self) {
        (self.selected, self.draft, self.grab) = (None, None, None);
        (self.shot.at, self.shot.distance) = (None, None);
    }

    fn choose_folder(&mut self) {
        let picked = rfd::FileDialog::new()
            .set_title("에셋 폴더 고르기 (scenes 폴더가 들어 있는 곳)")
            .pick_folder();
        let Some(path) = picked else { return };
        // 게임 폴더를 골라도 그 안의 assets를 찾아 줍니다.
        let inside = path.join("assets");
        self.open(if !path.join("scenes").is_dir() && inside.is_dir() { inside } else { path });
    }

    pub fn show(&mut self, root: &mut egui::Ui) {
        if self.session.is_none() {
            self.welcome(root);
            return;
        }
        self.shortcuts(root.ctx());
        self.top_bar(root);
        self.tool_bar(root);
        self.log_bar(root);
        self.entity_list(root);
        self.inspector(root);
        self.scene_view(root);
        self.commit_when_released(root.ctx());

        let playing = self.session.as_ref().is_some_and(|s| s.playing);
        // 멈춰 있어도 파일 변경은 계속 확인해야 합니다.
        let wait = if playing { Duration::ZERO } else { Duration::from_millis(150) };
        root.ctx().request_repaint_after(wait);
    }

    fn welcome(&mut self, root: &mut egui::Ui) {
        CentralPanel::default().show(root, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.36);
                ui.heading(RichText::new("Dotorama Studio").size(28.0).color(theme::LAMP));
                ui.add_space(8.0);
                ui.label("게임의 에셋 폴더를 열면 씬이 바로 실행됩니다.");
                ui.add_space(14.0);
                if ui.button("폴더 열기…").clicked() {
                    self.choose_folder();
                }
                if let Some(failure) = &self.failure {
                    ui.add_space(12.0);
                    ui.colored_label(theme::BAD, failure);
                }
            });
        });
    }

    fn top_bar(&mut self, root: &mut egui::Ui) {
        let (mut choose, mut moved) = (false, false);
        Panel::top("top").show(root, |ui| {
            let Some(session) = &mut self.session else { return };
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                choose = ui.button("폴더 열기…").clicked();
                let mut wanted = session.scene().to_owned();
                egui::ComboBox::from_id_salt("scene").selected_text(&wanted).show_ui(ui, |ui| {
                    for name in &session.scenes {
                        ui.selectable_value(&mut wanted, name.clone(), name);
                    }
                });
                if wanted != session.scene() {
                    session.start(&wanted);
                    moved = true;
                }
                ui.separator();
                for (direction, name) in
                    [(Direction::Undo, "되돌리기"), (Direction::Redo, "다시 하기")]
                {
                    let step = session.history.peek(direction).map(|s| s.label.clone());
                    let button = ui.add_enabled(step.is_some(), egui::Button::new(name));
                    if button.on_hover_text(step.unwrap_or_default()).clicked() {
                        session.travel(direction);
                    }
                }
                ui.separator();
                let label = if session.playing { "일시정지" } else { "재생" };
                if ui.button(label).clicked() {
                    session.playing = !session.playing;
                }
                if ui.button("처음부터").clicked() {
                    let scene = session.scene().to_owned();
                    session.start(&scene);
                    self.viewport.forget();
                }
                ui.separator();
                let free = self.shot.at.is_some() || self.shot.distance.is_some();
                if ui.add_enabled(free, egui::Button::new("게임 카메라로")).clicked() {
                    (self.shot.at, self.shot.distance) = (None, None);
                }
                ui.checkbox(&mut self.shot.sharp, "전체 선명하게");
                let mut sound = !session.speaker.muted();
                if ui.checkbox(&mut sound, "소리").changed() {
                    session.speaker.set_muted(!sound);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let hint =
                        "방향키: 이동   스페이스: 말 걸기   휠: 확대   오른쪽 끌기: 둘러보기";
                    // 멈춰 있을 때는 일부러 드물게 그리므로 숫자가 성능을 뜻하지 않습니다.
                    if session.playing {
                        let (fps, worst) = self.meter.read();
                        ui.monospace(format!("{fps:.0} FPS"))
                            .on_hover_text(format!("최근 2초 동안 가장 느린 프레임 {worst:.1}ms"));
                        ui.separator();
                    }
                    ui.label(RichText::new(hint).color(theme::DIM).small());
                });
            });
            ui.add_space(3.0);
        });
        if moved {
            self.scene_changed();
            self.viewport.forget();
        }
        if choose {
            self.choose_folder();
        }
    }

    fn tool_bar(&mut self, root: &mut egui::Ui) {
        Panel::top("tools").show(root, |ui| {
            let Some(session) = &self.session else { return };
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                self.toolbar.show(ui, session);
            });
            ui.add_space(3.0);
        });
    }

    fn shortcuts(&mut self, context: &egui::Context) {
        if context.egui_wants_keyboard_input() {
            return;
        }
        let Some(session) = &mut self.session else { return };
        // 지금 Ctrl이 눌려 있는지가 아니라 키를 누른 순간의 상태를 봅니다.
        // 화면이 느릴 때 빠르게 눌러도 놓치지 않습니다. Shift가 붙은 것을 먼저 확인해야 합니다.
        let (redo, undo, copy, delete, cancel) = context.input_mut(|i| {
            let shifted = Modifiers::COMMAND | Modifiers::SHIFT;
            let mut pressed = |modifiers, key| i.consume_key(modifiers, key);
            let result = (
                pressed(shifted, Key::Z) || pressed(Modifiers::COMMAND, Key::Y),
                pressed(Modifiers::COMMAND, Key::Z),
                pressed(Modifiers::COMMAND, Key::D),
                pressed(Modifiers::NONE, Key::Delete) || pressed(Modifiers::NONE, Key::Backspace),
                pressed(Modifiers::NONE, Key::Escape),
            );
            self.toolbar.shortcuts(i);
            result
        });
        if cancel {
            if self.draft.take().is_some() {
                session.discard();
            } else {
                self.selected = None;
            }
            self.grab = None;
        }
        // 끌고 있는 동안에는 저장되지 않은 값이 있으므로 기다립니다.
        if self.draft.is_some() {
            return;
        }
        if undo {
            session.travel(Direction::Undo);
        } else if redo {
            session.travel(Direction::Redo);
        } else if copy {
            self.duplicate();
        } else if delete {
            self.delete();
        }
    }

    fn duplicate(&mut self) {
        let (Some(session), Some(id)) = (&mut self.session, &self.selected) else { return };
        let mut made = None;
        session.save(|scene| {
            let mut copy = scene.entity(id).context("고른 엔티티가 없습니다")?.clone();
            copy.id = free_id(scene, id);
            let right = (scene.terrain.width() as f32 - 0.1).max(0.0);
            let shift = if copy.pos[0] + 1.0 <= right { 1.0 } else { -1.0 };
            shift_entity(&mut copy, [shift, 0.0]);
            made = Some(copy.id.clone());
            scene.apply(&[Edit::Add { entity: Box::new(copy) }])?;
            Ok(())
        });
        if made.as_ref().is_some_and(|id| session.stage.scene.entity(id).is_some()) {
            self.selected = made;
        }
    }

    fn delete(&mut self) {
        let (Some(session), Some(id)) = (&mut self.session, self.selected.take()) else { return };
        session.save(|scene| Ok(scene.apply(&[Edit::Remove { id }])?));
    }

    fn log_bar(&mut self, root: &mut egui::Ui) {
        let Some(session) = &self.session else { return };
        Panel::bottom("log").resizable(true).default_size(92.0).show(root, |ui| {
            ui.add_space(4.0);
            if let Some(problem) = &session.problem {
                ui.colored_label(
                    theme::BAD,
                    "씬 파일에 문제가 있어 마지막으로 멀쩡했던 상태를 보여 줍니다.",
                );
                ScrollArea::vertical().id_salt("problem").max_height(70.0).show(ui, |ui| {
                    ui.monospace(problem);
                });
                ui.separator();
            }
            ScrollArea::vertical().id_salt("log").auto_shrink(false).show(ui, |ui| {
                for entry in &session.log {
                    let age = entry.at.elapsed().as_secs();
                    let when = match age {
                        0..3 => "방금".into(),
                        3..60 => format!("{age}초 전"),
                        _ => format!("{}분 전", age / 60),
                    };
                    let color = if age < 4 { theme::LAMP } else { theme::DIM };
                    ui.colored_label(color, format!("{when}  {}", entry.text));
                }
            });
        });
    }

    fn entity_list(&mut self, root: &mut egui::Ui) {
        let Some(session) = &self.session else { return };
        Panel::left("entities").default_size(190.0).show(root, |ui| {
            ui.add_space(6.0);
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("찾기"));
            ui.add_space(4.0);
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for entity in &session.stage.scene.entities {
                    if !entity.id.contains(self.filter.as_str()) {
                        continue;
                    }
                    let chosen = self.selected.as_deref() == Some(&entity.id);
                    let row = ui.selectable_label(chosen, &entity.id);
                    if row.clicked() {
                        self.selected = (!chosen).then(|| entity.id.clone());
                    }
                    if row.double_clicked() {
                        self.shot.at = Some(entity.pos);
                        self.selected = Some(entity.id.clone());
                    }
                }
            });
        });
    }

    fn inspector(&mut self, root: &mut egui::Ui) {
        let Some(session) = &mut self.session else { return };
        let (mut copy, mut delete) = (false, false);
        Panel::right("inspector").default_size(280.0).show(root, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.add_space(6.0);
                let chosen = self.selected.as_deref().and_then(|id| session.stage.scene.entity(id));
                if let Some(entity) = chosen {
                    let mut entity = entity.clone();
                    ui.heading(&entity.id);
                    ui.horizontal(|ui| {
                        copy = ui.button("복제").on_hover_text("Ctrl 또는 Cmd + D").clicked();
                        delete = ui.button("삭제").on_hover_text("Delete").clicked();
                    });
                    ui.add_space(4.0);
                    let mut changed = inspector::entity(ui, &mut entity);
                    ui.add_space(6.0);
                    changed |= inspector::talk(ui, &mut entity);
                    ui.add_space(6.0);
                    changed |= inspector::door(ui, &mut entity, &session.project, &session.scenes);
                    if changed {
                        let mut scene = session.stage.scene.clone();
                        if let Some(slot) = scene.entities.iter_mut().find(|e| e.id == entity.id) {
                            *slot = entity.clone();
                        }
                        session.stage.preview(scene);
                        self.draft = Some(Draft::Entity(Box::new(entity)));
                    }
                } else {
                    ui.heading("환경");
                    let mut env = session.stage.scene.environment.clone();
                    if inspector::environment(ui, &mut env) {
                        session.stage.scene.environment = env.clone();
                        self.draft = Some(Draft::Environment(Box::new(env)));
                    }
                }
            });
        });
        if copy {
            self.duplicate();
        } else if delete {
            self.delete();
        }
    }

    /// 드래그나 글자 입력이 끝나면 저장합니다.
    fn commit_when_released(&mut self, context: &egui::Context) {
        let busy = context.input(|i| i.pointer.any_down()) || context.egui_wants_keyboard_input();
        if busy {
            return;
        }
        self.grab = None;
        let (Some(draft), Some(session)) = (self.draft.take(), &mut self.session) else { return };
        session.save(|scene| {
            match draft {
                Draft::Entity(entity) => {
                    if let Some(slot) = scene.entities.iter_mut().find(|e| e.id == entity.id) {
                        *slot = *entity;
                    }
                }
                Draft::Environment(env) => scene.environment = *env,
                Draft::Terrain(stroke) => scene.apply(&stroke.edits)?,
            }
            Ok(())
        });
    }

    fn scene_view(&mut self, root: &mut egui::Ui) {
        let frame = egui::Frame::new().fill(egui::Color32::BLACK);
        CentralPanel::default().frame(frame).show(root, |ui| {
            self.area = ui.available_size();
            let (rect, response) = ui.allocate_exact_size(self.area, Sense::click_and_drag());
            if let Some(texture) = self.viewport.texture() {
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter().image(texture, rect, uv, egui::Color32::WHITE);
            }
            let input =
                if ui.ctx().egui_wants_keyboard_input() { Input::default() } else { keys(ui) };
            let Some(session) = &mut self.session else { return };
            if session.run(input) {
                self.scene_changed();
            }
            let Some(session) = &mut self.session else { return };
            // 끄는 중에는 파일을 다시 읽지 않아야 만지던 값이 튀지 않습니다.
            if self.draft.is_none() {
                session.watch();
            }
            self.move_camera(ui, &response);
            match self.toolbar.tool {
                Tool::Select => self.select_and_move(ui, &response),
                Tool::Place => self.place(ui, &response),
                Tool::Tile | Tool::Height => self.paint_terrain(ui, &response),
            }
        });
    }

    fn move_camera(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let Some(session) = &self.session else { return };
        let stage = &session.stage;
        let distance = self.shot.distance.unwrap_or(stage.scene.camera.distance);
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                let zoomed = distance * (1.0 - scroll * 0.002).clamp(0.8, 1.25);
                self.shot.distance = Some(zoomed.clamp(3.0, 80.0));
            }
        }
        if response.dragged_by(egui::PointerButton::Secondary) {
            let start = self.shot.at.unwrap_or_else(|| {
                let focus = stage.world.camera.focus(1.0);
                [focus.x, focus.z]
            });
            let delta = response.drag_delta();
            // 멀리서 볼수록 같은 거리를 끌어도 더 많이 움직입니다.
            let scale = distance * 0.5 / response.rect.height();
            self.shot.at = Some([start[0] - delta.x * scale, start[1] - delta.y * scale * 1.7]);
        }
    }

    fn select_and_move(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let Some(session) = &mut self.session else { return };
        let lens = Lens { stage: &session.stage, shot: &self.shot, rect: response.rect };
        // 소리나 창문 불빛처럼 그림이 없는 엔티티는 점으로 보여 줍니다.
        let markers: Vec<_> = (session.stage.scene.entities.iter())
            .filter(|e| e.sprite.is_none() && e.roof.is_none())
            .filter_map(|e| Some((e.id.as_str(), lens.feet(&e.id)?)))
            .collect();
        let find = |at: egui::Pos2| {
            let marker = (markers.iter())
                .map(|(id, dot)| (dot.distance(at), *id))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .filter(|(distance, _)| *distance < NEAR);
            marker.map(|(_, id)| id).or_else(|| lens.entity(at))
        };

        let painter = ui.painter_at(response.rect);
        for (_, dot) in &markers {
            painter.circle(*dot, 3.5, theme::LAMP.gamma_multiply(0.6), (1.0, egui::Color32::BLACK));
        }
        let under = response.hover_pos().and_then(find);
        for (id, strong) in [(under, false), (self.selected.as_deref(), true)] {
            if let Some(id) = id {
                ring(&painter, &lens, id, strong);
            }
        }

        if response.clicked() {
            self.selected = under.map(str::to_owned);
        }
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(at) = ui.input(|i| i.pointer.press_origin())
            && let Some(id) = find(at)
            && let Some(feet) = lens.feet(id)
        {
            self.grab = Some(Grab { id: id.to_owned(), offset: feet - at });
            self.selected = Some(id.to_owned());
        }
        let (Some(grab), Some(pointer)) = (&self.grab, response.interact_pointer_pos()) else {
            return;
        };
        if !response.dragged_by(egui::PointerButton::Primary)
            || response.drag_delta().length() == 0.0
        {
            return;
        }
        let Some(ground) = lens.ground(pointer + grab.offset) else { return };
        let mut scene = session.stage.scene.clone();
        let goal = snap(ui, &scene, ground);
        let Some(entity) = scene.entities.iter_mut().find(|e| e.id == grab.id) else { return };
        shift_entity(entity, [goal[0] - entity.pos[0], goal[1] - entity.pos[1]]);
        // 더하고 빼면서 생긴 0.30000001 같은 꼬리가 파일에 남지 않게 합니다.
        entity.pos = goal;
        self.draft = Some(Draft::Entity(Box::new(entity.clone())));
        session.stage.preview(scene);
    }

    /// 고른 그림을 마우스 자리에 미리 보여 주고, 누르면 놓습니다.
    fn place(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let Some(session) = &mut self.session else { return };
        let Some((sheet, stamp)) = self.toolbar.palette.chosen() else { return };
        let lens = Lens { stage: &session.stage, shot: &self.shot, rect: response.rect };
        let Some(ground) = response.hover_pos().and_then(|at| lens.ground(at)) else { return };
        let pos = snap(ui, &session.stage.scene, ground);
        let feet = glam::vec3(pos[0], session.stage.world.ground.surface(pos.into()), pos[1]);
        // 옆으로 한 칸이 화면에서 얼마인지 재서 그림을 실제 크기로 보여 줍니다.
        let side = lens.screen(feet + glam::Vec3::X);
        if let (Some(bottom), Some(side)) = (lens.screen(feet), side) {
            let unit = (side.x - bottom.x).abs();
            let size = egui::vec2(stamp.units[0], stamp.units[1]) * unit;
            let rect = egui::Rect::from_min_size(
                egui::pos2(bottom.x - size.x * 0.5, bottom.y - size.y),
                size,
            );
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            let faint = egui::Color32::from_white_alpha(170);
            ui.painter_at(response.rect).image(stamp.icon.id(), rect, uv, faint);
        }
        if response.clicked() {
            let entity = stamp.entity(&session.stage.scene, sheet, pos);
            let id = entity.id.clone();
            let add = Edit::Add { entity: Box::new(entity) };
            session.save(|scene| Ok(scene.apply(&[add])?));
            self.selected = session.stage.scene.entity(&id).map(|e| e.id.clone());
        }
    }

    fn paint_terrain(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let (Some(session), Some(paint)) = (&mut self.session, self.toolbar.paint()) else {
            return;
        };
        let lens = Lens { stage: &session.stage, shot: &self.shot, rect: response.rect };
        let Some(ground) = response.hover_pos().and_then(|at| lens.ground(at)) else { return };
        let center = glam::vec2(ground.x, ground.z);
        let painter = ui.painter_at(response.rect);
        outline(&painter, &lens, footprint(center, self.toolbar.size));

        if !response.is_pointer_button_down_on() || !ui.input(|i| i.pointer.primary_down()) {
            return;
        }
        if !matches!(self.draft, Some(Draft::Terrain(_))) {
            // 취소한 뒤 아직 누르고 있으면 새로 시작하지 않습니다.
            if !ui.input(|i| i.pointer.primary_pressed()) {
                return;
            }
            self.draft = Some(Draft::Terrain(Stroke::default()));
        }
        let Some(Draft::Terrain(stroke)) = &mut self.draft else { return };
        let edits = stroke.drag(&session.stage.scene, paint, self.toolbar.size, center).to_vec();
        if edits.is_empty() {
            return;
        }
        let mut scene = session.stage.scene.clone();
        if scene.apply(&edits).is_ok() {
            session.stage.preview(scene);
        }
    }

    /// 앱 화면을 그리기 직전에 씬을 텍스처에 그립니다.
    pub fn draw_scene(&mut self, gpu: &Gpu, painter: &mut egui_wgpu::Renderer, scale: f32) {
        let Some(session) = &self.session else { return };
        let size = [self.area.x * scale, self.area.y * scale].map(|v| v.max(1.0) as u32);
        self.viewport.draw(gpu, painter, &session.stage, session.alpha(), &self.shot, size);
    }
}

/// 0.1칸 단위로 맞추고 지도 안으로 넣습니다. Shift를 누르면 반 칸 단위입니다.
fn snap(ui: &egui::Ui, scene: &Scene, ground: glam::Vec3) -> [f32; 2] {
    let grid = if ui.input(|i| i.modifiers.shift) { 2.0 } else { 10.0 };
    let limit = [scene.terrain.width(), scene.terrain.depth()].map(|v| v as f32 - 0.1);
    [0, 1].map(|i| (([ground.x, ground.z][i] * grid).round() / grid).clamp(0.0, limit[i]))
}

/// 순찰 경로처럼 위치와 함께 움직여야 하는 것까지 옮깁니다.
pub fn shift_entity(entity: &mut Entity, by: [f32; 2]) {
    let shift = |p: &mut [f32; 2]| {
        *p = [0, 1].map(|i| ((p[i] + by[i]) * 100.0).round() / 100.0);
    };
    shift(&mut entity.pos);
    if let Some(Mover::Patrol { points, .. }) = &mut entity.mover {
        points.iter_mut().for_each(shift);
    }
}

/// `lamp_3`을 복제하면 비어 있는 다음 번호를 씁니다.
pub fn free_id(scene: &Scene, id: &str) -> String {
    let numbered = id.rsplit_once('_').filter(|(_, tail)| tail.parse::<u32>().is_ok());
    let base = numbered.map_or(id, |(head, _)| head);
    (2..).map(|n| format!("{base}_{n}")).find(|id| scene.entity(id).is_none()).expect("끝없는 번호")
}

/// 엔티티 발밑의 고리와 이름
fn ring(painter: &egui::Painter, lens: &Lens<'_>, id: &str, strong: bool) {
    let Some(center) = lens.stage.world.position(id) else { return };
    let radius =
        lens.stage.scene.entity(id).and_then(|e| e.body.as_ref()).map_or(0.4, |b| b.radius + 0.12);
    let points = (0..32).filter_map(|i| {
        let (sin, cos) = (i as f32 / 32.0 * std::f32::consts::TAU).sin_cos();
        lens.screen(center + glam::vec3(cos, 0.0, sin) * radius)
    });
    let color = if strong { theme::LAMP } else { theme::DIM };
    painter
        .add(egui::Shape::closed_line(points.collect(), (if strong { 2.0 } else { 1.0 }, color)));
    if let Some(at) = lens.screen(center) {
        let font = egui::FontId::proportional(12.0);
        let galley = painter.layout_no_wrap(id.to_owned(), font, color);
        let at = at + egui::vec2(-galley.size().x * 0.5, 14.0);
        let back = egui::Rect::from_min_size(at, galley.size()).expand2(egui::vec2(4.0, 1.0));
        painter.rect_filled(back, 3.0, egui::Color32::from_black_alpha(150));
        painter.galley(at, galley, color);
    }
}

/// 붓이 덮는 칸들의 윗면
fn outline(painter: &egui::Painter, lens: &Lens<'_>, [x0, z0, x1, z1]: [i32; 4]) {
    let terrain = &lens.stage.scene.terrain;
    for (x, z) in (z0..=z1).flat_map(|z| (x0..=x1).map(move |x| (x, z))) {
        let Some(y) = terrain.height(x, z) else { continue };
        let corners = [[0, 0], [1, 0], [1, 1], [0, 1]]
            .map(|[dx, dz]| lens.screen(glam::vec3((x + dx) as f32, y, (z + dz) as f32)));
        if let [Some(a), Some(b), Some(c), Some(d)] = corners {
            let fill = theme::LAMP.gamma_multiply(0.18);
            let line = (1.0, theme::LAMP.gamma_multiply(0.8));
            painter.add(egui::Shape::convex_polygon(vec![a, b, c, d], fill, line));
        }
    }
}

fn keys(ui: &egui::Ui) -> Input {
    ui.input(|i| {
        // Cmd+D 같은 단축키가 걷기로 새지 않게 합니다.
        if i.modifiers.command {
            return Input::default();
        }
        let axis = |plus: [Key; 2], minus: [Key; 2]| {
            let down = |keys: [Key; 2]| f32::from(u8::from(keys.iter().any(|k| i.key_down(*k))));
            down(plus) - down(minus)
        };
        let x = axis([Key::ArrowRight, Key::D], [Key::ArrowLeft, Key::A]);
        let z = axis([Key::ArrowDown, Key::S], [Key::ArrowUp, Key::W]);
        Input {
            pick: None,
            direction: [x, z].into(),
            run: i.modifiers.shift,
            action: i.key_pressed(Key::Space),
        }
    })
}

#[cfg(test)]
mod tests {
    use dotorama_engine::Project;

    use super::*;

    #[test]
    fn copies_get_the_next_free_number_and_patrols_move_together() {
        let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../../games/lantern/assets");
        let scene = Project::open(assets).unwrap().load_scene("village").unwrap();
        assert_eq!(free_id(&scene, "tree_1"), "tree_12");
        assert_eq!(free_id(&scene, "campfire"), "campfire_2");
        assert_eq!(free_id(&scene, "lamp_path"), "lamp_path_2");

        let mut farmer = scene.entity("farmer").unwrap().clone();
        let before = farmer.clone();
        shift_entity(&mut farmer, [1.0, -0.5]);
        let points = |e: &Entity| match &e.mover {
            Some(Mover::Patrol { points, .. }) => points[0],
            _ => panic!("농부는 순찰합니다"),
        };
        assert!((points(&farmer)[0] - points(&before)[0] - 1.0).abs() < 0.01);
        assert!((farmer.pos[1] - before.pos[1] + 0.5).abs() < 0.01);
    }
}
