use std::collections::BTreeMap;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use dotorama_assets::{Sheet, Tiles};
use dotorama_audio::Clip;
use dotorama_scene::{Mover, Scene, TileKind};

use crate::stage::arrival;

/// 게임 하나의 에셋 폴더.
///
/// ```text
/// assets/
///   scenes/village.json
///   tiles/village.json, village.png
///   sprites/hero.json, hero.png
///   sounds/music.ogg
/// ```
#[derive(Clone, Debug)]
pub struct Project {
    root: PathBuf,
}

impl Project {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        ensure!(
            root.join("scenes").is_dir(),
            "{}에 scenes 폴더가 없습니다. 에셋 폴더 경로가 맞는지 확인하세요",
            root.display()
        );
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// 에셋 경로. 폴더 밖을 가리키는 경로는 거부합니다.
    pub fn path(&self, relative: &str) -> Result<PathBuf> {
        let path = Path::new(relative);
        let inside = path.components().all(|c| matches!(c, Component::Normal(_)));
        ensure!(inside && !relative.is_empty(), "`{relative}`는 에셋 폴더 안의 경로가 아닙니다");
        Ok(self.root.join(path))
    }

    pub fn scene_names(&self) -> Result<Vec<String>> {
        let mut names: Vec<_> = fs::read_dir(self.root.join("scenes"))?
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                let json = path.extension()? == "json";
                json.then(|| path.file_stem()?.to_str().map(str::to_owned)).flatten()
            })
            .collect();
        names.sort();
        Ok(names)
    }

    pub fn scene_path(&self, name: &str) -> Result<PathBuf> {
        self.path(&format!("scenes/{name}.json"))
    }

    /// 읽고 검증합니다. 문제가 있으면 위치와 이유를 모두 알려 줍니다.
    pub fn load_scene(&self, name: &str) -> Result<Scene> {
        let path = self.scene_path(name)?;
        let text = fs::read_to_string(&path).with_context(|| {
            let names = self.scene_names().unwrap_or_default().join(", ");
            format!("씬 `{name}`을 읽을 수 없습니다. 있는 씬: {names}")
        })?;
        let scene =
            Scene::from_json(&text).with_context(|| format!("{} 형식 오류", path.display()))?;
        check(&scene)?;
        Ok(scene)
    }

    /// 검증한 뒤 저장합니다. 쓰다가 멈춰도 원래 파일이 깨지지 않게 임시 파일을 거칩니다.
    pub fn save_scene(&self, name: &str, scene: &Scene) -> Result<()> {
        check(scene)?;
        Assets::load(self, scene)?;
        self.check_doors(name, scene)?;
        let path = self.scene_path(name)?;
        let temporary = path.with_extension("json.tmp");
        fs::write(&temporary, scene.to_json())?;
        fs::rename(&temporary, &path)?;
        Ok(())
    }

    /// 문마다 갈 씬과 도착할 자리가 있는지 봅니다.
    ///
    /// 두 씬이 서로를 가리키므로 읽을 때마다 확인하면 하나가 깨졌을 때 둘 다 열 수 없습니다.
    /// 그래서 저장할 때와 `check` 명령에서만 확인합니다.
    pub fn check_doors(&self, name: &str, scene: &Scene) -> Result<()> {
        for entity in &scene.entities {
            let Some(door) = &entity.door else { continue };
            let found = if door.scene == name {
                arrival(scene, &door.to)
            } else {
                self.load_scene(&door.scene).and_then(|target| arrival(&target, &door.to))
            };
            found.with_context(|| format!("{}.door: `{}` 씬", entity.id, door.scene))?;
        }
        Ok(())
    }

    /// 에셋 폴더의 상태를 나타내는 값. 파일이 바뀌면 달라집니다.
    pub fn fingerprint(&self) -> u64 {
        fn visit(dir: &Path, hasher: &mut DefaultHasher) {
            let Ok(entries) = fs::read_dir(dir) else { return };
            let mut paths: Vec<_> = entries.filter_map(|e| Some(e.ok()?.path())).collect();
            paths.sort();
            for path in paths {
                if path.is_dir() {
                    visit(&path, hasher);
                } else if path.extension().is_some_and(|e| ASSET_KINDS.iter().any(|k| e == *k))
                    && let Ok(meta) = path.metadata()
                {
                    path.hash(hasher);
                    meta.len().hash(hasher);
                    meta.modified().ok().hash(hasher);
                }
            }
        }
        let mut hasher = DefaultHasher::new();
        visit(&self.root, &mut hasher);
        hasher.finish()
    }
}

/// 바뀌면 다시 읽을 파일들
const ASSET_KINDS: [&str; 4] = ["json", "png", "ogg", "wav"];

fn check(scene: &Scene) -> Result<()> {
    let problems = scene.validate();
    if !problems.is_empty() {
        let list: Vec<_> = problems.iter().map(|p| format!("- {p}")).collect();
        bail!("씬에 문제가 {}개 있습니다.\n{}", problems.len(), list.join("\n"));
    }
    Ok(())
}

/// 씬 하나가 쓰는 그림과 소리
pub struct Assets {
    pub tiles: Tiles,
    pub sheets: Vec<Sheet>,
    index: BTreeMap<String, usize>,
    clips: BTreeMap<String, Clip>,
    project: Project,
}

impl Assets {
    /// 씬이 가리키는 파일을 모두 읽고, 이름이 실제로 있는지 확인합니다.
    pub fn load(project: &Project, scene: &Scene) -> Result<Self> {
        let tiles = Tiles::load(&project.path(&scene.tileset)?)?;
        let known = || tiles.def.tiles.keys().cloned().collect::<Vec<_>>().join(", ");
        for (glyph, name) in &scene.terrain.legend {
            ensure!(
                tiles.def.tiles.contains_key(name),
                "terrain.legend `{glyph}`: 타일 `{name}`이 없습니다. 있는 타일: {}",
                known()
            );
        }
        let mut sheets = Vec::new();
        let mut index = BTreeMap::new();
        for entity in &scene.entities {
            if let Some(roof) = &entity.roof {
                for name in [&roof.tile, &roof.gable] {
                    ensure!(
                        tiles.def.tiles.contains_key(name),
                        "{}.roof: 타일 `{name}`이 없습니다. 있는 타일: {}",
                        entity.id,
                        known()
                    );
                }
            }
            let Some(sprite) = &entity.sprite else { continue };
            if !index.contains_key(&sprite.sheet) {
                let sheet = Sheet::load(&project.path(&sprite.sheet)?)
                    .with_context(|| format!("{}.sprite.sheet", entity.id))?;
                index.insert(sprite.sheet.clone(), sheets.len());
                sheets.push(sheet);
            }
            let sheet = &sheets[index[&sprite.sheet]];
            let moves = matches!(
                entity.mover,
                Some(Mover::Player { .. } | Mover::Patrol { .. } | Mover::Wander { .. })
            );
            if !moves && !sheet.def.anims.contains_key(&sprite.anim) {
                let names: Vec<_> = sheet.def.anims.keys().cloned().collect();
                bail!(
                    "{}.sprite.anim: `{}`가 {}에 없습니다. 있는 애니메이션: {}",
                    entity.id,
                    sprite.anim,
                    sprite.sheet,
                    names.join(", ")
                );
            }
        }
        let mut assets =
            Self { tiles, sheets, index, clips: BTreeMap::new(), project: project.clone() };
        for (place, file) in sound_files(scene, &assets.tiles) {
            assets.clip(&file).context(place)?;
        }
        Ok(assets)
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    /// 소리 파일을 찾습니다. 처음 쓰는 파일이면 열어서 확인합니다.
    pub fn clip(&mut self, file: &str) -> Result<Clip> {
        if let Some(clip) = self.clips.get(file) {
            return Ok(clip.clone());
        }
        let clip = Clip::open(&self.project.path(file)?)?;
        self.clips.insert(file.to_owned(), clip.clone());
        Ok(clip)
    }

    /// 이미 확인한 소리만 찾습니다.
    pub fn known_clip(&self, file: &str) -> Option<&Clip> {
        self.clips.get(file)
    }

    pub fn sheet(&self, path: &str) -> Option<(usize, &Sheet)> {
        let i = *self.index.get(path)?;
        Some((i, &self.sheets[i]))
    }

    pub fn is_water(&self, tile: &str) -> bool {
        self.tiles.def.tiles.get(tile).is_some_and(|t| t.kind == TileKind::Water)
    }
}

/// 씬이 가리키는 소리 파일 (적힌 자리, 파일)
fn sound_files(scene: &Scene, tiles: &Tiles) -> Vec<(String, String)> {
    let audio = &scene.audio;
    let scene_wide = audio
        .music
        .iter()
        .map(|t| ("audio.music".to_owned(), t))
        .chain(audio.ambience.iter().enumerate().map(|(i, t)| (format!("audio.ambience[{i}]"), t)))
        .chain(audio.text.iter().map(|t| ("audio.text".to_owned(), t)))
        .map(|(place, track)| (place, track.file.clone()));
    let placed = scene
        .entities
        .iter()
        .filter_map(|e| Some((format!("{}.sound", e.id), e.sound.as_ref()?.file.clone())));
    let doors = scene
        .entities
        .iter()
        .filter_map(|e| Some((format!("{}.door.sound", e.id), e.door.as_ref()?.sound.clone()?)));
    let steps = scene.terrain.legend.values().filter_map(|name| {
        Some((format!("타일 `{name}`.step"), tiles.def.tiles.get(name)?.step.clone()?))
    });
    scene_wide.chain(placed).chain(doors).chain(steps).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_cannot_leave_the_project() {
        let project = Project { root: "/assets".into() };
        assert_eq!(project.path("tiles/a.json").unwrap(), Path::new("/assets/tiles/a.json"));
        for bad in ["../secret", "/etc/passwd", "a/../../b", "", "./x"] {
            assert!(project.path(bad).is_err(), "{bad}");
        }
        assert!(project.scene_path("../../x").is_err());
    }
}
