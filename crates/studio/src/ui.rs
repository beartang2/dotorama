use std::path::PathBuf;
use std::time::Duration;

use dotorama_engine::render::Gpu;
use dotorama_engine::scene::{Entity, Environment};
use dotorama_engine::sim::Input;
use dotorama_engine::{Meter, Shot};
use egui::{Align, CentralPanel, Key, Layout, Panel, RichText, ScrollArea, Sense};

use crate::session::Session;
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
    pub meter: Meter,
}

/// 드래그하는 동안의 값. 마우스를 놓으면 파일에 저장합니다.
enum Draft {
    Entity(Box<Entity>),
    Environment(Box<Environment>),
}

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
        self.top_bar(root);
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
        let mut choose = false;
        Panel::top("top").show(root, |ui| {
            let Some(session) = &mut self.session else { return };
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                choose = ui.button("폴더 열기…").clicked();
                let mut wanted = session.scene.clone();
                egui::ComboBox::from_id_salt("scene").selected_text(&wanted).show_ui(ui, |ui| {
                    for name in &session.scenes {
                        ui.selectable_value(&mut wanted, name.clone(), name);
                    }
                });
                if wanted != session.scene {
                    session.start(&wanted);
                    self.selected = None;
                    self.viewport.forget();
                }
                ui.separator();
                let label = if session.playing { "일시정지" } else { "재생" };
                if ui.button(label).clicked() {
                    session.playing = !session.playing;
                }
                if ui.button("처음부터").clicked() {
                    let scene = session.scene.clone();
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
        if choose {
            self.choose_folder();
        }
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
        Panel::right("inspector").default_size(280.0).show(root, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.add_space(6.0);
                let chosen = self.selected.as_deref().and_then(|id| session.stage.scene.entity(id));
                if let Some(entity) = chosen {
                    let mut entity = entity.clone();
                    ui.heading(&entity.id);
                    if inspector::entity(ui, &mut entity) {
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
    }

    /// 드래그나 글자 입력이 끝나면 저장합니다.
    fn commit_when_released(&mut self, context: &egui::Context) {
        let busy = context.input(|i| i.pointer.any_down()) || context.egui_wants_keyboard_input();
        if busy {
            return;
        }
        let (Some(draft), Some(session)) = (self.draft.take(), &mut self.session) else { return };
        session.save(|scene| match draft {
            Draft::Entity(entity) => {
                if let Some(slot) = scene.entities.iter_mut().find(|e| e.id == entity.id) {
                    *slot = *entity;
                }
            }
            Draft::Environment(env) => scene.environment = *env,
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
            // 드래그 중에는 파일을 다시 읽지 않아야 만지던 값이 튀지 않습니다.
            if self.draft.is_none() {
                session.update(input);
            }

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
                let scale = distance * 0.5 / rect.height();
                self.shot.at = Some([start[0] - delta.x * scale, start[1] - delta.y * scale * 1.7]);
            }
            if response.clicked()
                && let Some(at) = response.interact_pointer_pos()
            {
                let point = (at - rect.min) / rect.size();
                let hit = stage.pick(point.into(), rect.aspect_ratio(), &self.shot);
                self.selected = hit.map(str::to_owned);
            }
        });
    }

    /// 앱 화면을 그리기 직전에 씬을 텍스처에 그립니다.
    pub fn draw_scene(&mut self, gpu: &Gpu, painter: &mut egui_wgpu::Renderer, scale: f32) {
        let Some(session) = &self.session else { return };
        let size = [self.area.x * scale, self.area.y * scale].map(|v| v.max(1.0) as u32);
        self.viewport.draw(gpu, painter, &session.stage, session.alpha(), &self.shot, size);
    }
}

fn keys(ui: &egui::Ui) -> Input {
    ui.input(|i| {
        let axis = |plus: [Key; 2], minus: [Key; 2]| {
            let down = |keys: [Key; 2]| f32::from(u8::from(keys.iter().any(|k| i.key_down(*k))));
            down(plus) - down(minus)
        };
        let x = axis([Key::ArrowRight, Key::D], [Key::ArrowLeft, Key::A]);
        let z = axis([Key::ArrowDown, Key::S], [Key::ArrowUp, Key::W]);
        Input {
            direction: [x, z].into(),
            run: i.modifiers.shift,
            action: i.key_pressed(Key::Space),
        }
    })
}
