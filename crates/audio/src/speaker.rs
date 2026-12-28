use std::collections::HashMap;
use std::time::Duration;

use kira::backend::{Backend, DefaultBackend};
use kira::sound::FromFileError;
use kira::sound::static_sound::StaticSoundData;
use kira::sound::streaming::{StreamingSoundData, StreamingSoundHandle};
use kira::{AudioManager, AudioManagerSettings, Decibels, Tween};

use crate::{Clip, Loop, Mix};

/// 걸어 다니는 동안 음량이 계단처럼 튀지 않게 하는 시간
const GLIDE: Duration = Duration::from_millis(120);
const FADE_IN: Duration = Duration::from_millis(900);
const FADE_OUT: Duration = Duration::from_millis(600);
/// 이보다 작은 음량 변화는 들리지 않으므로 보내지 않습니다.
const AUDIBLE: f32 = 0.004;

/// 소리 장치
pub struct Speaker<B: Backend = DefaultBackend> {
    manager: Option<AudioManager<B>>,
    /// 읽지 못한 파일은 `None`으로 남겨 매 프레임 다시 시도하지 않습니다.
    /// 파일을 고치면 [`Clip`]이 달라지므로 그때 새로 읽습니다.
    loops: HashMap<Clip, Option<Playing>>,
    /// 짧은 소리는 다 풀어 두고 다시 씁니다.
    hits: HashMap<Clip, Option<StaticSoundData>>,
    muted: bool,
}

struct Playing {
    handle: StreamingSoundHandle<FromFileError>,
    gain: f32,
    pan: f32,
}

impl Playing {
    fn start<B: Backend>(manager: &mut AudioManager<B>, wanted: &Loop) -> Option<Self> {
        let Loop { clip, gain, pan } = wanted;
        let failed = |e: &dyn std::fmt::Display| log::warn!("{}: {e}", clip.path().display());
        // 음악은 길어서 다 풀면 메모리를 많이 쓰므로 조금씩 읽으며 재생합니다.
        let sound = StreamingSoundData::from_file(clip.path())
            .inspect_err(|e| failed(e))
            .ok()?
            .loop_region(0.0..)
            .volume(decibels(*gain))
            .panning(*pan)
            .fade_in_tween(tween(FADE_IN));
        let handle = manager.play(sound).inspect_err(|e| failed(e)).ok()?;
        Some(Self { handle, gain: *gain, pan: *pan })
    }
}

impl Default for Speaker {
    fn default() -> Self {
        let manager = AudioManager::new(AudioManagerSettings::default())
            .inspect_err(|e| log::warn!("소리 장치를 열 수 없어 소리 없이 실행합니다: {e}"))
            .ok();
        Self::with(manager)
    }
}

impl<B: Backend> Speaker<B> {
    fn with(manager: Option<AudioManager<B>>) -> Self {
        Self { manager, loops: HashMap::new(), hits: HashMap::new(), muted: false }
    }

    /// 매 프레임 부릅니다. 반복음은 목록에 맞춰 켜고 끄고, 효과음은 바로 냅니다.
    pub fn play(&mut self, mix: &Mix) {
        let Some(manager) = &mut self.manager else { return };
        self.loops.retain(|clip, playing| {
            let wanted = mix.loops.iter().any(|l| l.clip == *clip);
            if !wanted && let Some(playing) = playing {
                playing.handle.stop(tween(FADE_OUT));
            }
            wanted
        });
        for wanted in &mix.loops {
            let (gain, pan) = (wanted.gain, wanted.pan);
            let Some(known) = self.loops.get_mut(&wanted.clip) else {
                self.loops.insert(wanted.clip.clone(), Playing::start(manager, wanted));
                continue;
            };
            let Some(playing) = known else { continue };
            if (playing.gain - gain).abs() > AUDIBLE {
                playing.gain = gain;
                playing.handle.set_volume(decibels(gain), tween(GLIDE));
            }
            if (playing.pan - pan).abs() > AUDIBLE {
                playing.pan = pan;
                playing.handle.set_panning(pan, tween(GLIDE));
            }
        }
        for hit in &mix.hits {
            let sound = self.hits.entry(hit.clip.clone()).or_insert_with(|| {
                StaticSoundData::from_file(hit.clip.path())
                    .inspect_err(|e| log::warn!("{}: {e}", hit.clip.path().display()))
                    .ok()
            });
            let Some(sound) = sound else { continue };
            let sound = sound
                .volume(decibels(hit.gain))
                .panning(hit.pan)
                .playback_rate(f64::from(hit.pitch));
            // 동시에 낼 수 있는 수를 넘으면 그 소리만 빠집니다.
            if let Err(e) = manager.play(sound) {
                log::debug!("효과음 생략: {e}");
            }
        }
    }

    pub fn muted(&self) -> bool {
        self.muted
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        if let Some(manager) = &mut self.manager {
            let volume = if muted { Decibels::SILENCE } else { Decibels::IDENTITY };
            manager.main_track().set_volume(volume, tween(GLIDE));
        }
    }
}

fn tween(duration: Duration) -> Tween {
    Tween { duration, ..Default::default() }
}

fn decibels(gain: f32) -> Decibels {
    Decibels((20.0 * gain.max(0.0).log10()).max(Decibels::SILENCE.0))
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;
    use std::path::Path;

    use kira::backend::mock::{MockBackend, MockBackendSettings};

    use super::*;
    use crate::Hit;

    const RATE: u32 = 48_000;

    /// 440Hz 0.5초짜리 16비트 wav
    fn tone(path: &Path) {
        let samples: Vec<u8> = (0..RATE / 2)
            .map(|i| (i as f32 / RATE as f32 * 440.0 * TAU).sin() * 20_000.0)
            .flat_map(|v| (v as i16).to_le_bytes())
            .collect();
        let size = samples.len() as u32;
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + size).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend([1u16, 1].map(u16::to_le_bytes).concat());
        wav.extend([RATE, RATE * 2].map(u32::to_le_bytes).concat());
        wav.extend([2u16, 16].map(u16::to_le_bytes).concat());
        wav.extend(b"data");
        wav.extend(size.to_le_bytes());
        wav.extend(samples);
        std::fs::write(path, wav).unwrap();
    }

    fn speaker() -> Speaker<MockBackend> {
        let settings = AudioManagerSettings {
            backend_settings: MockBackendSettings { sample_rate: RATE },
            ..Default::default()
        };
        Speaker::with(Some(AudioManager::new(settings).unwrap()))
    }

    fn run(speaker: &mut Speaker<MockBackend>, seconds: f32) {
        let backend = speaker.manager.as_mut().unwrap().backend_mut();
        for _ in 0..(seconds * RATE as f32 / 128.0) as u32 {
            backend.on_start_processing();
            backend.process();
        }
    }

    #[test]
    fn loops_follow_the_mix() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        tone(&path);
        let clip = Clip::open(&path).unwrap();
        assert!((clip.length().as_secs_f32() - 0.5).abs() < 0.001);

        let mut speaker = speaker();
        let mut mix =
            Mix { loops: vec![Loop { clip: clip.clone(), gain: 0.5, pan: 0.0 }], hits: vec![] };
        speaker.play(&mix);
        std::thread::sleep(Duration::from_millis(50));
        run(&mut speaker, 0.2);
        assert!(speaker.loops[&clip].as_ref().unwrap().handle.position() > 0.0);

        mix.loops[0].gain = 0.2;
        speaker.play(&mix);
        assert_eq!(speaker.loops[&clip].as_ref().unwrap().gain, 0.2);
        assert_eq!(speaker.loops.len(), 1);
        speaker.play(&Mix::default());
        assert!(speaker.loops.is_empty());
    }

    #[test]
    fn broken_files_are_silent_not_fatal() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        tone(&path);
        let clip = Clip::open(&path).unwrap();
        std::fs::write(&path, b"broken").unwrap();
        assert!(Clip::open(&path).is_err());
        let mut speaker = speaker();
        let hit = Hit { clip: clip.clone(), gain: 1.0, pan: 0.0, pitch: 1.0 };
        speaker.play(&Mix {
            loops: vec![Loop { clip: clip.clone(), gain: 1.0, pan: 0.0 }],
            hits: vec![hit],
        });
        assert!(speaker.loops[&clip].is_none());
    }

    #[test]
    fn no_device_does_nothing() {
        let mut speaker = Speaker::<MockBackend>::with(None);
        speaker.set_muted(true);
        speaker.play(&Mix::default());
        assert!(speaker.muted());
    }

    #[test]
    fn gain_to_decibels() {
        assert_eq!(decibels(1.0).0, 0.0);
        assert!((decibels(0.5).0 + 6.02).abs() < 0.01);
        assert_eq!(decibels(0.0), Decibels::SILENCE);
    }
}
