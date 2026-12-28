//! 데모 게임 "등불 마을".
//!
//! 걷고, 부딪히고, 순찰하는 것은 모두 엔진이 합니다. 여기에는 이 게임만의 규칙 하나,
//! "등불 옆에서 행동 버튼을 누르면 켜고 끈다"만 있습니다.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::collections::BTreeMap;

use dotorama_app::engine::Stage;
use dotorama_app::engine::scene::Light;
use dotorama_app::engine::sim::Input;
use dotorama_app::{App, Game};

/// 손이 닿는 거리(칸)
const REACH: f32 = 1.8;

#[derive(Default)]
struct Lantern {
    /// 끈 등불의 원래 빛
    off: BTreeMap<String, Light>,
}

impl Game for Lantern {
    fn update(&mut self, stage: &mut Stage, input: &mut Input) {
        // 말을 걸 상대가 있거나 대화 중이면 행동 버튼은 대화에 씁니다.
        let busy =
            stage.world.dialogue().is_some() || stage.world.talk_target(&stage.scene).is_some();
        if !input.action || busy {
            return;
        }
        let Some(hero) = stage.world.position("hero") else { return };
        let distance = |id: &str| stage.world.position(id).map_or(f32::MAX, |p| p.distance(hero));
        let nearest = stage
            .scene
            .entities
            .iter()
            .filter(|e| e.id.starts_with("lamp"))
            .map(|e| (distance(&e.id), e.id.clone()))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, id)) = nearest.filter(|(d, _)| *d < REACH) else { return };
        let Some(lamp) = stage.scene.entities.iter_mut().find(|e| e.id == id) else { return };
        let anim = match lamp.light.take() {
            Some(light) => {
                self.off.insert(id, light);
                "off"
            }
            None => {
                lamp.light = self.off.remove(&id);
                "idle"
            }
        };
        if let Some(sprite) = &mut lamp.sprite {
            sprite.anim = anim.into();
        }
        stage.play("sounds/lamp.ogg", hero);
    }
}

fn main() -> anyhow::Result<()> {
    App::new("등불 마을", "village")
        .dev_assets(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"))
        .game(Lantern::default())
        .run()
}

#[cfg(test)]
mod tests {
    use dotorama_app::engine::Project;

    use super::*;

    #[test]
    fn action_next_to_a_lamp_toggles_it() {
        let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
        let project = Project::open(assets).unwrap();
        let mut scene = project.load_scene("village").unwrap();
        let lamp = scene.entity("lamp_path").unwrap().pos;
        let hero = scene.entities.iter_mut().find(|e| e.id == "hero").unwrap();
        hero.pos = [lamp[0] + 0.8, lamp[1]];
        let mut stage = Stage::new(&project, scene).unwrap();
        let mut game = Lantern::default();
        let lit = |stage: &Stage| stage.scene.entity("lamp_path").unwrap().light.is_some();

        game.update(&mut stage, &mut Input::default());
        assert!(lit(&stage), "버튼을 안 누르면 그대로");
        game.update(&mut stage, &mut Input { action: true, ..Default::default() });
        assert!(!lit(&stage));
        game.update(&mut stage, &mut Input { action: true, ..Default::default() });
        assert!(lit(&stage));
    }
}
