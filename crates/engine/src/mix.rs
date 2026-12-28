//! 게임 상태 → 지금 들려야 하는 소리

use dotorama_audio::{Clip, Hit, Loop, Mix};
use dotorama_scene::Track;
use dotorama_sim::Event;
use glam::Vec3;

use crate::stage::Stage;

/// 발소리와 [`Stage::play`]가 들리는 거리(칸)
const EARSHOT: f32 = 9.0;
/// 발소리는 계속 나므로 다른 소리보다 작게 둡니다.
const STEP_GAIN: f32 = 0.7;
/// 이보다 작으면 재생하지 않습니다.
const SILENT: f32 = 0.003;
/// 같은 소리가 기계처럼 반복되지 않게 돌아가며 쓰는 높이
const VARY: [f32; 7] = [1.0, 0.94, 1.05, 0.98, 1.08, 0.92, 1.03];

/// 다음 [`Stage::mix`] 때 낼 효과음. 한 프레임에 여러 스텝이 지나갈 수 있어 모아 둡니다.
#[derive(Default)]
pub(crate) struct Cues {
    hits: Vec<Hit>,
    count: usize,
}

impl Cues {
    /// 아무도 소리를 가져가지 않아도(화면 없는 실행) 계속 쌓이지 않게 합니다.
    const LIMIT: usize = 24;

    pub fn push(&mut self, clip: &Clip, gain: f32, pan: f32, pitch: f32) {
        self.count += 1;
        if self.hits.len() < Self::LIMIT && gain > SILENT {
            let pitch = pitch * VARY[self.count % VARY.len()];
            self.hits.push(Hit { clip: clip.clone(), gain, pan, pitch });
        }
    }
}

impl Stage {
    /// 듣는 사람은 카메라가 보는 곳에 서 있습니다.
    fn ear(&self) -> Vec3 {
        self.world.camera.focus(1.0)
    }

    /// 한 번 나는 소리를 냅니다. `file`은 에셋 폴더 기준 경로입니다.
    pub fn play(&mut self, file: &str, at: Vec3) {
        let (gain, pan) = heard(self.ear(), at, EARSHOT);
        match self.assets.clip(file) {
            Ok(clip) => self.cues.push(&clip, gain, pan, 1.0),
            Err(e) => log::warn!("{e:#}"),
        }
    }

    /// 이번 스텝에 일어난 일을 효과음으로 바꿉니다.
    pub(crate) fn listen(&mut self) {
        for event in self.world.events() {
            match *event {
                Event::Footstep { position, .. } => {
                    let cell = (position.x.floor() as i32, position.z.floor() as i32);
                    let step = (self.scene.terrain.tile(cell.0, cell.1))
                        .and_then(|name| self.assets.tiles.def.tiles.get(name))
                        .and_then(|tile| tile.step.as_deref())
                        .and_then(|file| self.assets.known_clip(file));
                    if let Some(clip) = step {
                        let (gain, pan) = heard(self.world.camera.focus(1.0), position, EARSHOT);
                        self.cues.push(clip, STEP_GAIN * gain, pan, 1.0);
                    }
                }
                Event::Letter { speaker } => {
                    let Some(Track { file, volume }) = &self.scene.audio.text else { continue };
                    let talk = self.scene.entities.get(speaker).and_then(|e| e.talk.as_ref());
                    let voice = talk.map_or(1.0, |t| t.voice);
                    // 글자마다 내면 시끄러워서 하나 건너 하나만 냅니다.
                    self.letters += 1;
                    if self.letters % 2 == 1
                        && let Some(clip) = self.assets.known_clip(file)
                    {
                        self.cues.push(clip, *volume, 0.0, voice);
                    }
                }
                Event::TalkStart => self.letters = 0,
                Event::Cursor => {
                    let Some(Track { file, volume }) = &self.scene.audio.text else { continue };
                    if let Some(clip) = self.assets.known_clip(file) {
                        self.cues.push(clip, *volume, 0.0, 1.6);
                    }
                }
                Event::TalkEnd | Event::Door { .. } => {}
            }
        }
    }

    /// 지금 들려야 하는 소리. 쌓인 효과음은 한 번 꺼내면 비워집니다.
    pub fn mix(&mut self) -> Mix {
        let audio = &self.scene.audio;
        let mut loops: Vec<Loop> = Vec::new();
        let mut put = |file: &str, gain: f32, pan: f32| {
            let Some(clip) = self.assets.known_clip(file).filter(|_| gain > SILENT) else { return };
            // 같은 소리가 여러 곳에서 나면 한 번만 재생하고 크기와 방향을 합칩니다.
            match loops.iter_mut().find(|l| l.clip == *clip) {
                Some(same) => {
                    let total = same.gain.hypot(gain);
                    same.pan = (same.pan * same.gain + pan * gain) / (same.gain + gain);
                    same.gain = total;
                }
                None => loops.push(Loop { clip: clip.clone(), gain, pan }),
            }
        };
        for track in audio.music.iter().chain(&audio.ambience) {
            put(&track.file, track.volume, 0.0);
        }
        let ear = self.ear();
        for entity in &self.scene.entities {
            let Some(sound) = &entity.sound else { continue };
            let Some(at) = self.world.position(&entity.id) else { continue };
            let (gain, pan) = heard(ear, at, sound.radius);
            put(&sound.file, sound.volume * gain, pan);
        }
        Mix { loops, hits: std::mem::take(&mut self.cues.hits) }
    }
}

/// (크기, 좌우). 가까울수록 빠르게 커지고 `radius`에서 0이 됩니다.
fn heard(ear: Vec3, at: Vec3, radius: f32) -> (f32, f32) {
    let offset = at - ear;
    let near = (1.0 - offset.length() / radius).max(0.0);
    // 완전히 한쪽에서만 들리면 이어폰에서 어색하므로 0.7까지만 치우칩니다.
    (near * near, (offset.x / radius * 1.4).clamp(-0.7, 0.7))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closer_is_louder_and_sides_are_heard() {
        let at = |x| heard(Vec3::ZERO, Vec3::new(x, 0.0, 0.0), 8.0);
        assert_eq!(at(0.0), (1.0, 0.0));
        assert!(at(2.0).0 > at(4.0).0 && at(4.0).0 > 0.0);
        assert_eq!(at(8.0).0, 0.0);
        assert!(at(-3.0).1 < 0.0 && at(3.0).1 > 0.0 && at(100.0).1 <= 0.7);
    }
}
