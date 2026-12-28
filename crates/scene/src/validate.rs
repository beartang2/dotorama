use std::collections::BTreeSet;
use std::fmt;

use crate::{Choice, Door, MAX_SIDE, Mover, Scene, Talk};

/// 씬의 문제 하나. `at`은 JSON 안의 위치입니다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub at: String,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.at, self.message)
    }
}

impl Scene {
    /// 문제를 한 번에 모두 찾습니다. 빈 목록이면 실행할 수 있는 씬입니다.
    pub fn validate(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        let mut report = |at: String, message: String| out.push(Problem { at, message });

        let (w, d) = (self.terrain.width(), self.terrain.depth());
        if w == 0 || d == 0 {
            report("terrain.tiles".into(), "지형이 비어 있습니다".into());
        }
        if w > MAX_SIDE || d > MAX_SIDE {
            report(
                "terrain.tiles".into(),
                format!("한 변은 {MAX_SIDE}칸까지입니다 (지금 {w}×{d})"),
            );
        }
        for (name, rows) in [("tiles", &self.terrain.tiles), ("heights", &self.terrain.heights)] {
            if rows.len() != d {
                report(
                    format!("terrain.{name}"),
                    format!("줄 수가 tiles({d}줄)와 다릅니다: {}줄", rows.len()),
                );
            }
            for (z, row) in rows.iter().enumerate() {
                let len = row.chars().count();
                if len != w {
                    report(
                        format!("terrain.{name}[{z}]"),
                        format!("길이가 {w}여야 하는데 {len}입니다"),
                    );
                }
                for (x, glyph) in row.chars().enumerate() {
                    let known = match name {
                        "tiles" => self.terrain.legend.contains_key(&glyph),
                        _ => glyph.is_ascii_digit() || glyph.is_ascii_lowercase(),
                    };
                    if !known {
                        let hint = match name {
                            "tiles" => "legend에 없는 글자입니다",
                            _ => "높이는 0~9, a~z로 적습니다",
                        };
                        report(
                            format!("terrain.{name}[{z}] {x}번째"),
                            format!("`{glyph}`: {hint}"),
                        );
                    }
                }
            }
        }

        let mut seen = BTreeSet::new();
        for (i, entity) in self.entities.iter().enumerate() {
            let at = |field: &str| format!("entities[{i}] ({}){field}", entity.id);
            if entity.id.trim().is_empty() {
                report(at(".id"), "비어 있습니다".into());
            }
            if !seen.insert(entity.id.as_str()) {
                report(at(".id"), "같은 id가 이미 있습니다".into());
            }
            let on_map = |[x, z]: [f32; 2]| x >= 0.0 && z >= 0.0 && x <= w as f32 && z <= d as f32;
            if !on_map(entity.pos) {
                report(at(".pos"), format!("{:?}는 지도({w}×{d}) 밖입니다", entity.pos));
            }
            if entity.body.as_ref().is_some_and(|b| !(0.05..=2.0).contains(&b.radius)) {
                report(at(".body.radius"), "0.05~2.0이어야 합니다".into());
            }
            if let Some(light) = &entity.light {
                if light.radius <= 0.0 || light.radius > 64.0 {
                    report(at(".light.radius"), "0보다 크고 64 이하여야 합니다".into());
                }
                if light.intensity < 0.0 {
                    report(at(".light.intensity"), "음수일 수 없습니다".into());
                }
            }
            if let Some(talk) = &entity.talk {
                check_talk(talk, &mut |place, message| report(at(place), message.into()));
                if !(0.25..=4.0).contains(&talk.voice) {
                    report(at(".talk.voice"), "0.25~4.0이어야 합니다".into());
                }
                if !(0.3..=8.0).contains(&talk.reach) {
                    report(at(".talk.reach"), "0.3~8.0이어야 합니다".into());
                }
            }
            if let Some(door) = &entity.door {
                check_door(door, &mut |place, message| report(at(place), message.into()));
                if entity.mover.is_some() {
                    report(at(".door"), "움직이는 엔티티는 문이 될 수 없습니다".into());
                }
            }
            if let Some(sound) = &entity.sound {
                if !(0.0..=2.0).contains(&sound.volume) {
                    report(at(".sound.volume"), "0~2여야 합니다".into());
                }
                if !(0.5..=64.0).contains(&sound.radius) {
                    report(at(".sound.radius"), "0.5~64여야 합니다".into());
                }
            }
            match &entity.mover {
                Some(Mover::Patrol { points, .. }) if points.is_empty() => {
                    report(at(".mover.points"), "순찰 지점이 하나 이상 필요합니다".into());
                }
                Some(Mover::Patrol { points, .. }) if points.iter().any(|p| !on_map(*p)) => {
                    report(at(".mover.points"), "지도 밖 지점이 있습니다".into());
                }
                Some(_) if entity.body.is_none() => {
                    report(at(".mover"), "움직이려면 body가 필요합니다".into());
                }
                _ => {}
            }
        }

        let tracks = self.audio.music.iter().map(|t| ("music", t));
        let tracks = tracks.chain(self.audio.ambience.iter().map(|t| ("ambience", t)));
        for (name, track) in tracks.chain(self.audio.text.iter().map(|t| ("text", t))) {
            if !(0.0..=2.0).contains(&track.volume) {
                report(format!("audio.{name}.volume"), "0~2여야 합니다".into());
            }
        }

        if let Some(id) = &self.camera.follow
            && !seen.contains(id.as_str())
        {
            report("camera.follow".into(), format!("`{id}` 엔티티가 없습니다"));
        }
        if !(15.0..=60.0).contains(&self.camera.pitch) {
            report("camera.pitch".into(), "15~60도여야 합니다".into());
        }
        if !(5.0..=90.0).contains(&self.camera.fov) {
            report("camera.fov".into(), "5~90도여야 합니다".into());
        }
        if !(2.0..=200.0).contains(&self.camera.distance) {
            report("camera.distance".into(), "2~200이어야 합니다".into());
        }
        if !(1.0..=90.0).contains(&self.environment.sun.elevation) {
            report("environment.sun.elevation".into(), "1~90도여야 합니다".into());
        }
        out
    }
}

fn check_talk(talk: &Talk, report: &mut impl FnMut(&str, &str)) {
    let blank = |lines: &[String]| lines.iter().any(|line| line.trim().is_empty());
    let scripts = std::iter::once((".talk", &talk.lines, &talk.choices, &talk.set))
        .chain(talk.cases.iter().map(|c| (".talk.cases", &c.lines, &c.choices, &c.set)));
    for (place, lines, choices, set) in scripts {
        if lines.is_empty() {
            report(&format!("{place}.lines"), "대사가 하나 이상 필요합니다");
        }
        if blank(lines) || choices.iter().any(|c| blank(&c.lines)) {
            report(place, "빈 대사가 있습니다. 지우거나 내용을 적으세요");
        }
        if !choices.is_empty() && !(2..=4).contains(&choices.len()) {
            report(&format!("{place}.choices"), "대답은 2~4개여야 합니다");
        }
        if choices.iter().any(|c| c.text.trim().is_empty() || c.text.chars().count() > MAX_CHOICE) {
            report(&format!("{place}.choices.text"), "1~24글자여야 한 줄에 들어갑니다");
        }
        let names = |c: &Choice| c.set.keys().cloned().collect::<Vec<_>>();
        if set.keys().cloned().chain(choices.iter().flat_map(names)).any(|n| !good_name(&n)) {
            report(&format!("{place}.set"), BAD_NAME);
        }
    }
    if blank(&talk.again) {
        report(".talk.again", "빈 대사가 있습니다. 지우거나 내용을 적으세요");
    }
    if talk.cases.iter().any(|c| !good_name(&c.when)) {
        report(".talk.cases.when", BAD_NAME);
    }
}

fn check_door(door: &Door, report: &mut impl FnMut(&str, &str)) {
    if door.scene.is_empty() || door.scene.contains(['/', '\\', '.']) {
        report(".door.scene", "scenes 폴더의 파일 이름만 확장자 없이 적으세요. 예: house");
    }
    if door.to.is_empty() {
        report(".door.to", "도착할 엔티티 id를 적으세요");
    }
    // 이보다 얇으면 달리는 한 걸음에 지나쳐 버릴 수 있습니다.
    if door.size.iter().any(|side| !(0.3..=16.0).contains(side)) {
        report(".door.size", "두 변 모두 0.3~16이어야 합니다");
    }
}

const MAX_CHOICE: usize = 24;
const BAD_NAME: &str = "기억 이름은 비울 수 없고 `/`를 쓸 수 없습니다. `/`는 엔진이 씁니다";

fn good_name(name: &str) -> bool {
    !name.trim().is_empty() && !name.contains('/')
}

#[cfg(test)]
mod tests {
    use crate::test_scene;

    #[test]
    fn good_scene_has_no_problems() {
        assert_eq!(test_scene::small().validate(), []);
    }

    #[test]
    fn reports_every_problem_with_its_place() {
        let mut scene = test_scene::small();
        scene.terrain.tiles[1] = "gg?".into();
        scene.entities[1].id = "hero".into();
        scene.entities[1].pos = [99.0, 0.0];
        scene.camera.follow = Some("ghost".into());
        let text: Vec<_> = scene.validate().iter().map(ToString::to_string).collect();
        let all = text.join("\n");
        for part in ["terrain.tiles[1]", "`?`", "같은 id", "지도(4×3) 밖", "`ghost`"] {
            assert!(all.contains(part), "{part} 없음:\n{all}");
        }
    }

    #[test]
    fn talk_and_sound_limits_are_checked() {
        let mut scene = test_scene::small();
        let lamp = &mut scene.entities[1];
        lamp.talk.as_mut().unwrap().lines = vec![" ".into()];
        lamp.talk.as_mut().unwrap().voice = 9.0;
        lamp.sound.as_mut().unwrap().radius = 0.0;
        scene.audio.music = Some(crate::Track { file: "a.ogg".into(), volume: -1.0 });
        let text = scene.validate().iter().map(ToString::to_string).collect::<Vec<_>>().join("\n");
        for part in ["빈 대사", ".talk.voice", ".sound.radius", "audio.music.volume"] {
            assert!(text.contains(part), "{part} 없음:\n{text}");
        }
    }

    #[test]
    fn doors_choices_and_memory_names_are_checked() {
        let mut scene = test_scene::small();
        let lamp = &mut scene.entities[1];
        lamp.door = serde_json::from_str(
            r#"{"scene": "../house", "to": "", "enter": "up", "size": [1.0, 0.1]}"#,
        )
        .unwrap();
        *lamp.talk.as_mut().unwrap() = serde_json::from_str(
            r#"{"lines": ["켤까?"], "choices": [{"text": "네"}], "set": {"a/b": 1},
                "cases": [{"when": "", "lines": []}]}"#,
        )
        .unwrap();
        let text = scene.validate().iter().map(ToString::to_string).collect::<Vec<_>>().join("\n");
        for part in [
            ".door.scene",
            ".door.to",
            ".door.size",
            ".talk.choices",
            ".talk.set",
            ".talk.cases.lines",
            ".talk.cases.when",
        ] {
            assert!(text.contains(part), "{part} 없음:\n{text}");
        }
    }

    #[test]
    fn mover_without_body_is_reported() {
        let mut scene = test_scene::small();
        scene.entities[0].body = None;
        assert!(scene.validate()[0].message.contains("body"));
    }
}
