//! 놓기 도구의 그림 목록

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::SystemTime;

use dotorama_engine::Project;
use dotorama_engine::assets::Sheet;
use dotorama_engine::scene::{Body, Entity, Mover, Scene, Sprite};
use egui::{ColorImage, TextureHandle, TextureOptions, Ui};

use crate::ui::{free_id, shift_entity};

/// 놓을 수 있는 그림 하나
pub struct Stamp {
    pub icon: TextureHandle,
    /// 화면에 보일 크기(칸)
    pub units: [f32; 2],
    anim: String,
    /// 걷는 애니메이션이 있으면 캐릭터로 봅니다.
    walks: bool,
    modified: Option<SystemTime>,
}

#[derive(Default)]
pub struct Palette {
    /// 시트 경로 → 그림
    stamps: BTreeMap<String, Stamp>,
    chosen: String,
    seen: Option<u64>,
}

impl Palette {
    pub fn chosen(&self) -> Option<(&str, &Stamp)> {
        self.stamps.get_key_value(&self.chosen).map(|(sheet, stamp)| (sheet.as_str(), stamp))
    }

    /// `version`이 달라졌을 때만 폴더를 다시 훑고, 바뀐 그림만 새로 읽습니다.
    pub fn refresh(&mut self, ui: &Ui, project: &Project, version: u64) {
        if self.seen.replace(version) == Some(version) {
            return;
        }
        let files = fs::read_dir(project.root().join("sprites")).into_iter().flatten().flatten();
        let mut found = BTreeMap::new();
        for path in files.map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "json")) {
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
            let sheet = format!("sprites/{name}");
            let modified = modified(&path);
            let known = self.stamps.remove(&sheet).filter(|s| s.modified == modified);
            if let Some(stamp) = known.or_else(|| load(ui, &sheet, &path, modified)) {
                found.insert(sheet, stamp);
            }
        }
        self.stamps = found;
        if !self.stamps.contains_key(&self.chosen) {
            self.chosen = self.stamps.keys().next().cloned().unwrap_or_default();
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        egui::ScrollArea::horizontal().show(ui, |ui| {
            for (sheet, stamp) in &self.stamps {
                let [w, h] = stamp.units;
                let size = egui::vec2(w, h) * (26.0 / w.max(h));
                let image = egui::Image::new(&stamp.icon).fit_to_exact_size(size);
                let button = egui::Button::image(image)
                    .selected(self.chosen == *sheet)
                    .min_size(egui::vec2(32.0, 32.0));
                if ui.add(button).on_hover_text(short(sheet)).clicked() {
                    self.chosen = sheet.clone();
                }
            }
        });
    }
}

/// 그림과 시트 중 나중에 고친 시각
fn modified(sheet: &Path) -> Option<SystemTime> {
    let time = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
    time(sheet).max(time(&sheet.with_extension("png")))
}

fn load(ui: &Ui, name: &str, path: &Path, modified: Option<SystemTime>) -> Option<Stamp> {
    // 깨진 그림은 목록에서 빠질 뿐입니다. 이유는 씬에서 쓸 때 알려 줍니다.
    let sheet = Sheet::load(path).ok()?;
    let anims = &sheet.def.anims;
    let anim = ["idle", "idle_down"].into_iter().find(|a| anims.contains_key(*a));
    let anim = anim.map(str::to_owned).or_else(|| anims.keys().next().cloned())?;
    let [w, h] = sheet.def.frame;
    let frame = *anims[&anim].frames.first()?;
    let columns = (sheet.color.width / w).max(1);
    let cell = sheet.color.crop(frame % columns * w, frame / columns * h, w, h);
    let image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &cell.pixels);
    Some(Stamp {
        icon: ui.ctx().load_texture(name, image, TextureOptions::NEAREST),
        units: sheet.size_units(),
        walks: anims.keys().any(|a| a.starts_with("walk")),
        anim,
        modified,
    })
}

pub fn short(sheet: &str) -> &str {
    sheet.trim_start_matches("sprites/").trim_end_matches(".json")
}

impl Stamp {
    /// 씬에 같은 그림이 있으면 빛과 충돌까지 그대로 따라 하고, 없으면 그림에 맞는 기본값을 씁니다.
    pub fn entity(&self, scene: &Scene, sheet: &str, pos: [f32; 2]) -> Entity {
        let same = scene.entities.iter().find(|e| {
            let player = matches!(e.mover, Some(Mover::Player { .. }));
            !player && e.sprite.as_ref().is_some_and(|s| s.sheet == sheet)
        });
        let mut entity = same.cloned().unwrap_or_else(|| Entity {
            id: String::new(),
            pos,
            lift: 0.0,
            sprite: Some(Sprite {
                sheet: sheet.to_owned(),
                anim: self.anim.clone(),
                flip: false,
                tint: Default::default(),
                sway: 0.0,
            }),
            light: None,
            body: self.walks.then_some(Body { radius: 0.3, fixed: false }),
            roof: None,
            emitter: None,
            mover: self.walks.then_some(Mover::Wander { range: 1.5, speed: 1.0 }),
            talk: None,
            sound: None,
            door: None,
        });
        // 대사와 문은 그 엔티티만의 것이라 따라 하지 않습니다.
        (entity.talk, entity.door) = (None, None);
        let [dx, dz] = [pos[0] - entity.pos[0], pos[1] - entity.pos[1]];
        shift_entity(&mut entity, [dx, dz]);
        entity.pos = pos;
        // 처음 놓는 그림이면 번호 없이 이름을 그대로 씁니다.
        let name = short(sheet);
        entity.id = if scene.entity(name).is_none() { name.into() } else { free_id(scene, name) };
        entity
    }
}
