//! 데모 게임 "등불 마을".
//!
//! 걷고, 부딪히고, 순찰하는 것은 모두 엔진이 합니다. 여기에는 이 게임만의 규칙 하나,
//! "등불 옆에서 행동 버튼을 누르면 켜고 끈다"만 있습니다. 끈 등불은 기억에 적어 두므로
//! 집에 들어갔다 나오거나 다음에 다시 켜도 꺼져 있습니다.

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
    /// 지금 씬에서 끈 등불의 원래 빛
    off: BTreeMap<String, Light>,
}

/// 씬마다 같은 id가 있을 수 있으므로 씬 이름까지 적습니다.
fn memory_name(stage: &Stage, lamp: &str) -> String {
    format!("lamp_off/{}/{lamp}", stage.name())
}

impl Lantern {
    /// 켜져 있으면 끄고, 꺼져 있으면 켭니다.
    fn toggle(&mut self, stage: &mut Stage, id: &str) {
        let name = memory_name(stage, id);
        let Some(lamp) = stage.scene.entities.iter_mut().find(|e| e.id == id) else { return };
        let anim = match lamp.light.take() {
            Some(light) => {
                self.off.insert(id.to_owned(), light);
                "off"
            }
            None => {
                lamp.light = self.off.remove(id);
                "idle"
            }
        };
        if let Some(sprite) = &mut lamp.sprite {
            sprite.anim = anim.into();
        }
        stage.world.memory.set(&name, i32::from(anim == "off"));
    }
}

impl Game for Lantern {
    fn enter(&mut self, stage: &mut Stage) {
        self.off.clear();
        let lamps = stage.scene.entities.iter().filter(|e| e.light.is_some());
        let off: Vec<_> = lamps
            .filter(|e| stage.world.memory.has(&memory_name(stage, &e.id)))
            .map(|e| e.id.clone())
            .collect();
        for id in off {
            self.toggle(stage, &id);
        }
    }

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
        self.toggle(stage, &id);
        stage.play("sounds/lamp.ogg", hero);
    }
}

fn main() -> anyhow::Result<()> {
    App::new("등불 마을", "village")
        .dev_assets(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"))
        .game(Lantern::default())
        .saves("dotorama-lantern-village")
        .run()
}

#[cfg(test)]
mod tests {
    use dotorama_app::engine::Project;
    use dotorama_app::engine::sim::Facing;

    use super::*;

    const PRESS: Input = Input {
        direction: dotorama_app::engine::glam::Vec2::ZERO,
        run: false,
        action: true,
        pick: None,
    };

    fn lit(stage: &Stage) -> bool {
        stage.scene.entity("lamp_path").unwrap().light.is_some()
    }

    #[test]
    fn lamps_stay_off_after_leaving_and_loading() {
        let project = Project::open(concat!(env!("CARGO_MANIFEST_DIR"), "/assets")).unwrap();
        let mut stage = Stage::load(&project, "village").unwrap();
        let lamp = stage.scene.entity("lamp_path").unwrap().pos;
        stage.world.place_player(&stage.scene, [lamp[0] + 0.8, lamp[1]].into(), Facing::Left);
        let mut game = Lantern::default();
        stage.play_step(&mut game, Input::default());
        assert!(lit(&stage), "버튼을 안 누르면 그대로");
        stage.play_step(&mut game, PRESS);
        assert!(!lit(&stage));

        // 저장한 것을 새로 켠 게임에서 이어 합니다.
        let save = stage.save().unwrap();
        let mut stage = Stage::resume(&project, &save).unwrap();
        let mut game = Lantern::default();
        stage.play_step(&mut game, Input::default());
        assert!(!lit(&stage), "꺼 둔 것을 기억함");
        stage.play_step(&mut game, PRESS);
        assert!(lit(&stage), "원래 빛으로 돌아옴");
        assert_eq!(stage.scene, project.load_scene("village").unwrap());
    }

    #[test]
    fn the_house_can_be_entered_and_left() {
        let project = Project::open(concat!(env!("CARGO_MANIFEST_DIR"), "/assets")).unwrap();
        let mut stage = Stage::load(&project, "village").unwrap();
        let door = stage.scene.entity("house_a_door").unwrap().pos;
        stage.world.place_player(&stage.scene, [door[0], door[1] + 1.0].into(), Facing::Up);
        stage.world.memory.set("coins", 2);
        let mut game = Lantern::default();
        let mut walk = |stage: &mut Stage, z: f32| {
            for _ in 0..90 {
                let input = Input { direction: [0.0, z].into(), ..Default::default() };
                stage.play_step(&mut game, input);
            }
        };
        walk(&mut stage, -1.0);
        assert_eq!(stage.name(), "house");
        assert_eq!(stage.world.memory.get("coins"), 2, "기억은 따라옴");
        walk(&mut stage, 1.0);
        assert_eq!(stage.name(), "village");
        let (at, _) = stage.world.player_stance(&stage.scene).unwrap();
        assert!(at.distance(door.into()) < 3.0, "들어간 문 앞으로 나옴: {at}");
    }
}
