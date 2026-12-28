//! 도구들의 실제 동작. MCP와 명령줄이 함께 씁니다.

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use dotorama_engine::assets::{Image, Sheet, Tiles};
use dotorama_engine::audio::Clip;
use dotorama_engine::render::{Gpu, wgpu};
use dotorama_engine::scene::{AnimDef, Color, Edit, Scene, SheetDef, diff};
use dotorama_engine::sim::{ActorState, Input, STEP};
use dotorama_engine::{Project, Shot, Stage, View};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::sprite_text;

const DEFAULT_SIZE: [u32; 2] = [1280, 720];
const MAX_SIDE: u32 = 2560;
/// 한 번에 시뮬레이션할 수 있는 최대 시간(초)
const MAX_SECONDS: f32 = 120.0;

pub struct Workbench {
    project: Project,
    /// 처음 화면을 찍을 때 엽니다. 편집만 할 때는 그래픽 카드가 필요 없습니다.
    graphics: Option<(Gpu, View)>,
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
pub struct ShotRequest {
    /// 씬 이름 (확장자 없이)
    pub scene: String,
    /// 바라볼 [x, z]. 없으면 씬의 카메라
    #[serde(default)]
    pub at: Option<[f32; 2]>,
    /// 카메라 거리. 작을수록 가까이. 전체를 보려면 40 정도
    #[serde(default)]
    pub distance: Option<f32>,
    /// 내려다보는 각도 15~60
    #[serde(default)]
    pub pitch: Option<f32>,
    /// true면 피사계 심도를 꺼서 구석까지 선명하게 봅니다. 배치를 확인할 때 쓰세요.
    #[serde(default)]
    pub sharp: bool,
    /// true면 대화창과 말풍선을 숨깁니다.
    #[serde(default)]
    pub no_ui: bool,
    /// 찍기 전에 흘려보낼 시간(초). 기본 0.5
    #[serde(default)]
    pub seconds: Option<f32>,
    /// [너비, 높이]. 기본 1280×720
    #[serde(default)]
    pub size: Option<[u32; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
    UpLeft,
    UpRight,
    DownLeft,
    DownRight,
    Stay,
}

impl Direction {
    fn vector(self) -> [f32; 2] {
        const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
        match self {
            Self::Up => [0.0, -1.0],
            Self::Down => [0.0, 1.0],
            Self::Left => [-1.0, 0.0],
            Self::Right => [1.0, 0.0],
            Self::UpLeft => [-D, -D],
            Self::UpRight => [D, -D],
            Self::DownLeft => [-D, D],
            Self::DownRight => [D, D],
            Self::Stay => [0.0, 0.0],
        }
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct InputStep {
    pub direction: Direction,
    pub seconds: f32,
    #[serde(default)]
    pub run: bool,
    /// true면 이 입력을 시작할 때 행동 버튼을 한 번 누릅니다. 말을 걸거나 대사를 넘길 때 씁니다.
    #[serde(default)]
    pub action: bool,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct PlayRequest {
    /// 씬 이름
    pub scene: String,
    /// 플레이어 입력을 순서대로. 씬의 처음 상태에서 시작합니다.
    pub inputs: Vec<InputStep>,
    /// 처음부터 기억하고 있을 것. 예: {"cat_found": 1}. 대화의 cases를 확인할 때 씁니다.
    #[serde(default)]
    pub memory: BTreeMap<String, i32>,
    /// 있으면 끝난 순간을 찍습니다. scene과 seconds는 무시됩니다.
    #[serde(default)]
    pub shot: Option<ShotRequest>,
}

#[derive(Debug, Serialize)]
pub struct PlayReport {
    pub seconds: f32,
    /// 끝났을 때 있던 씬. 문으로 들어갔으면 시작한 씬과 다릅니다.
    pub scene: String,
    /// 입력 하나가 끝날 때마다의 플레이어 상태
    pub player_path: Vec<PathPoint>,
    /// 실행하는 동안 나온 대사
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<Said>,
    /// 끝났을 때 기억하고 있는 것 (만난 사람, 대사의 set)
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub memory: BTreeMap<String, i32>,
    /// 마지막 순간, 움직이는 엔티티 모두
    pub actors: Vec<ActorState>,
}

#[derive(Debug, Serialize)]
pub struct PathPoint {
    pub scene: String,
    #[serde(flatten)]
    pub state: ActorState,
}

/// 대화창에 나온 대사 하나
#[derive(Debug, PartialEq, Serialize)]
pub struct Said {
    pub id: String,
    pub text: String,
    /// 고를 수 있던 대답. up과 down으로 옮기고 action으로 고릅니다.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
}

pub struct PlayResult {
    pub report: PlayReport,
    pub image: Option<Image>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct SpriteWrite {
    /// 이름. `sprites/<이름>.png`와 `.json`이 만들어집니다.
    pub name: String,
    /// 글자 하나 → 색. 점(.)과 빈칸은 투명입니다.
    pub palette: BTreeMap<char, Color>,
    /// 프레임마다 글자 줄 목록. 모든 프레임의 크기가 같아야 합니다.
    pub frames: Vec<Vec<String>>,
    /// 애니메이션 이름 → 프레임 번호와 속도. 움직이는 캐릭터는 idle_down, walk_side 같은 이름을 쓰세요.
    pub anims: BTreeMap<String, AnimDef>,
    /// 스스로 빛나는 색
    #[serde(default)]
    pub glow: Vec<Color>,
    /// 1칸에 들어가는 픽셀 수. 기본 16
    #[serde(default)]
    pub pixels_per_unit: Option<f32>,
    /// 이미 있는 그림을 덮어쓸지 여부
    #[serde(default)]
    pub overwrite: bool,
}

impl Workbench {
    pub fn open(root: &str) -> Result<Self> {
        Ok(Self { project: Project::open(root)?, graphics: None })
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    fn graphics(&mut self) -> Result<&mut (Gpu, View)> {
        if self.graphics.is_none() {
            let gpu = pollster::block_on(Gpu::headless())?;
            let view = View::new(&gpu, wgpu::TextureFormat::Rgba8UnormSrgb);
            self.graphics = Some((gpu, view));
        }
        self.graphics.as_mut().context("그래픽 장치")
    }

    pub fn gpu_name(&mut self) -> Result<String> {
        Ok(self.graphics()?.0.describe())
    }

    /// 씬과 씬이 쓰는 그림이 모두 온전한지 봅니다.
    pub fn check(&self, scene: &str) -> Result<()> {
        let stage = Stage::load(&self.project, scene)?;
        self.project.check_doors(scene, &stage.scene)
    }

    /// 무엇이 있는지 한눈에: 씬, 타일, 스프라이트
    pub fn overview(&self) -> Result<Value> {
        let mut scenes = Vec::new();
        for name in self.project.scene_names()? {
            scenes.push(match self.project.load_scene(&name) {
                Ok(scene) => json!({
                    "scene": name,
                    "name": scene.name,
                    "size": [scene.terrain.width(), scene.terrain.depth()],
                    "entities": scene.entities.len(),
                    "doors": scene.entities.iter().filter_map(|e| {
                        let door = e.door.as_ref()?;
                        Some(format!("{} → {}/{}", e.id, door.scene, door.to))
                    }).collect::<Vec<_>>(),
                }),
                Err(error) => json!({"scene": name, "error": format!("{error:#}")}),
            });
        }
        let mut tilesets = serde_json::Map::new();
        for path in self.files("tiles", &["json"])? {
            let entry = match Tiles::load(&self.project.path(&path)?) {
                Ok(tiles) => json!(tiles.def.tiles.keys().collect::<Vec<_>>()),
                Err(error) => json!({"error": format!("{error:#}")}),
            };
            tilesets.insert(path, entry);
        }
        let mut sprites = serde_json::Map::new();
        for path in self.files("sprites", &["json"])? {
            let entry = match Sheet::load(&self.project.path(&path)?) {
                Ok(sheet) => json!({
                    "units": sheet.size_units(),
                    "anims": sheet.def.anims.keys().collect::<Vec<_>>(),
                }),
                Err(error) => json!({"error": format!("{error:#}")}),
            };
            sprites.insert(path, entry);
        }
        let mut sounds = serde_json::Map::new();
        for path in self.files("sounds", &["ogg", "wav"])? {
            let entry = match Clip::open(&self.project.path(&path)?) {
                Ok(clip) => {
                    json!({"seconds": (clip.length().as_secs_f64() * 100.0).round() / 100.0})
                }
                Err(error) => json!({"error": format!("{error:#}")}),
            };
            sounds.insert(path, entry);
        }
        Ok(json!({"scenes": scenes, "tilesets": tilesets, "sprites": sprites, "sounds": sounds}))
    }

    fn files(&self, folder: &str, kinds: &[&str]) -> Result<Vec<String>> {
        let dir = self.project.root().join(folder);
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut names: Vec<_> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.rsplit_once('.').is_some_and(|(_, kind)| kinds.contains(&kind)))
            .map(|n| format!("{folder}/{n}"))
            .collect();
        names.sort();
        Ok(names)
    }

    pub fn read_scene(&self, name: &str) -> Result<Scene> {
        self.project.load_scene(name)
    }

    /// 편집을 적용하고 저장합니다. 하나라도 잘못되면 파일은 바뀌지 않습니다.
    pub fn edit(&self, name: &str, edits: &[Edit]) -> Result<Vec<String>> {
        let before = self.project.load_scene(name)?;
        let mut after = before.clone();
        after.apply(edits)?;
        self.project.save_scene(name, &after)?;
        Ok(diff(&before, &after).iter().map(ToString::to_string).collect())
    }

    /// 새 씬을 만듭니다. 있는 씬을 실수로 덮어쓰지 않습니다.
    pub fn create(&self, name: &str, scene: &Scene) -> Result<()> {
        ensure!(good_file_name(name), "씬 이름은 영문, 숫자, 밑줄만 쓸 수 있습니다");
        ensure!(
            !self.project.scene_path(name)?.exists(),
            "`{name}` 씬이 이미 있습니다. scene_edit으로 고치세요"
        );
        self.project.save_scene(name, scene)
    }

    pub fn screenshot(&mut self, request: &ShotRequest) -> Result<Image> {
        let mut stage = Stage::load(&self.project, &request.scene)?;
        for _ in 0..steps(request.seconds.unwrap_or(0.5))? {
            stage.step(Input::default());
        }
        self.capture(&stage, request)
    }

    fn capture(&mut self, stage: &Stage, request: &ShotRequest) -> Result<Image> {
        let size = request.size.unwrap_or(DEFAULT_SIZE);
        ensure!(
            size.iter().all(|side| (64..=MAX_SIDE).contains(side)),
            "크기는 한 변 64~{MAX_SIDE}이어야 합니다"
        );
        let shot = Shot {
            at: request.at,
            distance: request.distance,
            pitch: request.pitch,
            sharp: request.sharp,
            no_ui: request.no_ui,
        };
        let (_, view) = self.graphics()?;
        view.forget();
        Ok(view.capture(stage, &shot, size))
    }

    /// 입력을 순서대로 넣어 실행합니다. 같은 입력이면 항상 같은 결과가 나옵니다.
    pub fn play(&mut self, request: &PlayRequest) -> Result<PlayResult> {
        let total: f32 = request.inputs.iter().map(|i| i.seconds).sum();
        steps(total)?;
        let mut stage = Stage::load(&self.project, &request.scene)?;
        for (name, value) in &request.memory {
            stage.world.memory.set(name, *value);
        }
        let mut player_path = Vec::new();
        let mut said: Vec<Said> = Vec::new();
        let mut line = None;
        for input in &request.inputs {
            let frame = Input {
                direction: input.direction.vector().into(),
                run: input.run,
                ..Default::default()
            };
            for step in 0..steps(input.seconds)? {
                stage.step(Input { action: input.action && step == 0, ..frame });
                // 새 대사로 넘어간 순간에만 적습니다.
                let now = stage.world.dialogue().map(|d| (d.speaker, d.progress().0));
                if now != line
                    && let Some(open) = stage.world.dialogue()
                {
                    let id = stage.scene.entities[open.speaker].id.clone();
                    said.push(Said { id, text: open.text().to_owned(), choices: Vec::new() });
                }
                line = now;
                let choices = stage.world.dialogue().and_then(|d| d.choosing());
                if let (Some((choices, _)), Some(last)) = (choices, said.last_mut())
                    && last.choices.is_empty()
                {
                    last.choices = choices.iter().map(|c| c.text.clone()).collect();
                }
            }
            // 문으로 들어가면 플레이어의 id도 달라질 수 있습니다.
            let player =
                stage.scene.entities.iter().find(|e| {
                    matches!(e.mover, Some(dotorama_engine::scene::Mover::Player { .. }))
                });
            let state =
                stage.world.actors().into_iter().find(|a| Some(&a.id) == player.map(|p| &p.id));
            player_path
                .extend(state.map(|state| PathPoint { scene: stage.name().to_owned(), state }));
        }
        let image = match &request.shot {
            Some(shot) => Some(self.capture(&stage, shot)?),
            None => None,
        };
        let report = PlayReport {
            seconds: total,
            scene: stage.name().to_owned(),
            player_path,
            said,
            memory: stage.world.memory.iter().map(|(k, v)| (k.to_owned(), v)).collect(),
            actors: stage.world.actors(),
        };
        Ok(PlayResult { report, image })
    }

    /// 스프라이트 한 프레임을 글자로 보여 줍니다.
    pub fn read_sprite(&self, sheet: &str, frame: u32) -> Result<Value> {
        let path = self.project.path(sheet)?;
        let loaded = Sheet::load(&path)?;
        let image = Image::load(&path.with_file_name(&loaded.def.image))?;
        let [w, h] = loaded.def.frame;
        let columns = image.width / w;
        ensure!(frame < columns * (image.height / h), "프레임 {frame}이 없습니다");
        let cell = image.crop(frame % columns * w, frame / columns * h, w, h);
        let (palette, rows) = sprite_text::to_rows(&cell)?;
        Ok(json!({"def": loaded.def, "frame": frame, "palette": palette, "rows": rows}))
    }

    /// 글자로 적은 도트 그림을 PNG와 시트 JSON으로 저장합니다.
    pub fn write_sprite(&self, request: &SpriteWrite) -> Result<String> {
        let name = &request.name;
        ensure!(good_file_name(name), "이름은 영문, 숫자, 밑줄만 쓸 수 있습니다");
        let sheet_path = format!("sprites/{name}.json");
        let path = self.project.path(&sheet_path)?;
        ensure!(
            request.overwrite || !path.exists(),
            "{sheet_path}가 이미 있습니다. 바꾸려면 overwrite를 true로 하세요"
        );
        let (image, frame) = sprite_text::from_frames(&request.palette, &request.frames)?;
        let def = SheetDef {
            image: format!("{name}.png"),
            frame,
            pixels_per_unit: request.pixels_per_unit.unwrap_or(16.0),
            glow: request.glow.clone(),
            anims: request.anims.clone(),
        };
        for (anim, spec) in &def.anims {
            ensure!(!spec.frames.is_empty(), "애니메이션 `{anim}`에 프레임이 없습니다");
            let count = request.frames.len() as u32;
            ensure!(
                spec.frames.iter().all(|f| *f < count),
                "애니메이션 `{anim}`: 프레임은 0~{}까지 있습니다",
                count - 1
            );
        }
        ensure!(!def.anims.is_empty(), "애니메이션이 하나 이상 필요합니다. 예: idle");
        image.save(&path.with_extension("png"))?;
        std::fs::write(&path, serde_json::to_string_pretty(&def)? + "\n")?;
        Sheet::load(&path)?;
        Ok(sheet_path)
    }
}

fn good_file_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn steps(seconds: f32) -> Result<u32> {
    ensure!((0.0..=MAX_SECONDS).contains(&seconds), "시간은 0~{MAX_SECONDS}초여야 합니다");
    Ok((seconds / STEP).round() as u32)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;

    /// 데모 에셋을 복사한 임시 프로젝트
    fn bench() -> (tempfile::TempDir, Workbench) {
        fn copy(from: &Path, to: &Path) {
            fs::create_dir_all(to).unwrap();
            for entry in fs::read_dir(from).unwrap() {
                let path = entry.unwrap().path();
                let target = to.join(path.file_name().unwrap());
                if path.is_dir() { copy(&path, &target) } else { drop(fs::copy(&path, &target)) }
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let demo = concat!(env!("CARGO_MANIFEST_DIR"), "/../../games/lantern/assets");
        copy(Path::new(demo), dir.path());
        let bench = Workbench::open(dir.path().to_str().unwrap()).unwrap();
        (dir, bench)
    }

    fn edits(value: Value) -> Vec<Edit> {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn edit_is_saved_and_reported() {
        let (_dir, bench) = bench();
        let changes = bench
            .edit(
                "village",
                &edits(json!([
                    {"op": "add", "entity": {"id": "new_lamp", "pos": [18.0, 20.0],
                        "sprite": {"sheet": "sprites/lamp.json"}, "light": {"color": "#ffc27d"}}},
                    {"op": "environment", "set": {"fog": {"density": 0.0}}}
                ])),
            )
            .unwrap();
        assert_eq!(changes, ["new_lamp 추가", "환경"]);
        let saved = bench.read_scene("village").unwrap();
        assert!(saved.entity("new_lamp").is_some());
        assert_eq!(saved.environment.fog.density, 0.0);
    }

    #[test]
    fn edit_with_a_missing_sprite_leaves_the_file_alone() {
        let (dir, bench) = bench();
        let file = dir.path().join("scenes/village.json");
        let before = fs::read_to_string(&file).unwrap();
        let bad = edits(json!([
            {"op": "add", "entity": {"id": "x", "pos": [1, 1], "sprite": {"sheet": "sprites/nope.json"}}}
        ]));
        assert!(format!("{:#}", bench.edit("village", &bad).unwrap_err()).contains("nope"));
        assert_eq!(fs::read_to_string(&file).unwrap(), before);
    }

    #[test]
    fn play_moves_the_player() {
        let (_dir, mut bench) = bench();
        let inputs =
            vec![InputStep { direction: Direction::Down, seconds: 1.0, run: false, action: false }];
        let request =
            PlayRequest { scene: "village".into(), inputs, memory: BTreeMap::new(), shot: None };
        let report = bench.play(&request).unwrap().report;
        let start = bench.read_scene("village").unwrap().entity("hero").unwrap().pos;
        let moved = report.player_path[0].state.pos[2] - start[1];
        assert!((2.5..3.5).contains(&moved), "{moved}");
    }

    #[test]
    fn play_reports_what_was_said() {
        let (_dir, mut bench) = bench();
        let step =
            |direction, seconds, action| InputStep { direction, seconds, run: false, action };
        let inputs = vec![step(Direction::Right, 0.3, false), step(Direction::Stay, 0.5, true)];
        let request =
            PlayRequest { scene: "village".into(), inputs, memory: BTreeMap::new(), shot: None };
        let said = bench.play(&request).unwrap().report.said;
        assert_eq!(said.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["sign"]);
    }

    /// 집에 들어가 고양이를 찾고 소녀에게 알려 주기까지, 데모의 이야기를 끝까지 해 봅니다.
    #[test]
    fn the_lost_cat_story_can_be_finished() {
        let (_dir, mut bench) = bench();
        let mut play = |scene: &str, memory: Value, script: &str| {
            let request = PlayRequest {
                scene: scene.into(),
                inputs: crate::script_steps(script).unwrap(),
                memory: serde_json::from_value(memory).unwrap(),
                shot: None,
            };
            bench.play(&request).unwrap().report
        };
        let report = play("house", json!({}), "up:1.1,right:0.2,act:0.1,act:0.1,act:0.1,act:0.1");
        assert_eq!(report.said[0].id, "cat", "{:?}", report.said);
        assert_eq!(report.said[1].choices, ["소녀가 기다려", "그냥 둔다"]);
        let report = play(
            "house",
            json!({}),
            "up:1.1,right:0.2,act:0.1,act:0.1,act:0.1,act:0.5,act:0.1,act:0.1,act:0.1",
        );
        assert_eq!(report.memory.get("cat_found"), Some(&1), "{report:?}");

        let report = play("house", json!({}), "down:0.2,stay:0.2,down:0.8,stay:1.0");
        assert_eq!(report.scene, "village", "{report:?}");
    }

    #[test]
    fn a_new_scene_never_overwrites_an_old_one() {
        let (_dir, bench) = bench();
        let mut room = bench.read_scene("house").unwrap();
        assert!(bench.create("village", &room).unwrap_err().to_string().contains("이미"));
        assert!(bench.create("../room", &room).is_err());
        room.entities.retain(|e| e.door.is_none());
        bench.create("room", &room).unwrap();
        assert_eq!(bench.read_scene("room").unwrap(), room);
    }

    #[test]
    fn a_door_to_nowhere_is_not_saved() {
        let (_dir, bench) = bench();
        let change = |to: &str| {
            bench.edit(
                "village",
                &edits(
                    json!([{"op": "update", "id": "house_a_door", "set": {"door": {"to": to}}}]),
                ),
            )
        };
        let message = format!("{:#}", change("attic").unwrap_err());
        assert!(message.contains("house_a_door.door") && message.contains("exit"), "{message}");
        assert!(change("exit").is_ok());
    }

    #[test]
    fn sprite_text_round_trip() {
        let (_dir, bench) = bench();
        let request: SpriteWrite = serde_json::from_value(json!({
            "name": "gem",
            "palette": {"o": "#223344", "g": "#66ddaa"},
            "frames": [[".o.", "ogo", ".o."], ["...", "ogo", "..."]],
            "anims": {"idle": {"frames": [0, 1], "fps": 2}},
            "glow": ["#66ddaa"]
        }))
        .unwrap();
        let path = bench.write_sprite(&request).unwrap();
        assert!(bench.write_sprite(&request).unwrap_err().to_string().contains("overwrite"));
        let read = bench.read_sprite(&path, 1).unwrap();
        let rows: Vec<String> = serde_json::from_value(read["rows"].clone()).unwrap();
        let palette: BTreeMap<char, Color> =
            serde_json::from_value(read["palette"].clone()).unwrap();
        let glyph = |x: usize, y: usize| rows[y].chars().nth(x).unwrap();
        assert_eq!(glyph(0, 0), '.');
        assert_eq!(palette[&glyph(1, 1)], Color::parse("#66ddaa").unwrap());
        assert_eq!(rows.len(), 3);
    }

    #[test]
    fn overview_lists_demo_content() {
        let (_dir, bench) = bench();
        let overview = bench.overview().unwrap();
        assert_eq!(overview["scenes"][0]["scene"], "house");
        assert_eq!(overview["scenes"][0]["doors"], json!(["exit → village/house_a_door"]));
        assert!(
            overview["sprites"]["sprites/hero.json"]["anims"].to_string().contains("walk_side")
        );
    }
}
