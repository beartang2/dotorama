//! MCP 규약에 맞춰 [`Workbench`]를 도구로 내놓습니다.

use std::sync::{Arc, Mutex};

use anyhow::Result;
use base64::Engine as _;
use dotorama_engine::assets::Image;
use dotorama_engine::scene::{Edit, Scene};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::workbench::{PlayRequest, ShotRequest, SpriteWrite, Workbench};

/// 서버를 열고, 연결이 끊길 때까지 기다립니다.
pub fn run(bench: Workbench) -> Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).build()?;
    runtime.block_on(async {
        let server = Server { bench: Arc::new(Mutex::new(bench)) };
        server.serve(rmcp::transport::stdio()).await?.waiting().await?;
        Ok(())
    })
}

#[derive(Clone)]
struct Server {
    bench: Arc<Mutex<Workbench>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct SceneName {
    /// 씬 이름 (확장자 없이)
    scene: String,
    /// 이 엔티티만 봅니다. 없으면 씬 전체
    #[serde(default)]
    entity: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct EditRequest {
    /// 씬 이름
    scene: String,
    /// 순서대로 적용할 명령. 하나라도 실패하면 전부 취소됩니다.
    edits: Vec<Edit>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct CreateRequest {
    /// 새 씬 이름. 영문 소문자, 숫자, 밑줄
    name: String,
    /// 씬 전체. 비슷한 씬을 scene_read로 읽어 고쳐 쓰면 쉽습니다.
    scene: Scene,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct SpriteRead {
    /// 예: sprites/hero.json
    sheet: String,
    #[serde(default)]
    frame: u32,
}

impl Server {
    /// 오래 걸리는 일을 따로 돌리고, 실패하면 Claude가 읽고 고칠 수 있는 글로 돌려줍니다.
    async fn work<F>(&self, job: F) -> CallToolResult
    where
        F: FnOnce(&mut Workbench) -> Result<Vec<ContentBlock>> + Send + 'static,
    {
        let bench = self.bench.clone();
        let done = tokio::task::spawn_blocking(move || {
            // 앞선 작업이 중간에 죽었어도 파일이 진실이므로 계속 쓸 수 있습니다.
            let mut bench = bench.lock().unwrap_or_else(|e| e.into_inner());
            job(&mut bench)
        })
        .await;
        match done {
            Ok(Ok(content)) => CallToolResult::success(content),
            Ok(Err(error)) => CallToolResult::error(vec![ContentBlock::text(format!("{error:#}"))]),
            Err(error) => {
                CallToolResult::error(vec![ContentBlock::text(format!("엔진 내부 오류: {error}"))])
            }
        }
    }
}

fn text(value: impl Into<String>) -> ContentBlock {
    ContentBlock::text(value)
}

fn json(value: &impl serde::Serialize) -> Result<ContentBlock> {
    Ok(text(serde_json::to_string_pretty(value)?))
}

fn picture(image: &Image) -> Result<ContentBlock> {
    let data = base64::engine::general_purpose::STANDARD.encode(image.to_png()?);
    Ok(ContentBlock::image(data, "image/png"))
}

#[tool_router]
impl Server {
    #[tool(
        description = "프로젝트에 무엇이 있는지 봅니다: 씬, 타일 이름, 스프라이트와 애니메이션, 소리. \
                          다른 도구를 쓰기 전에 먼저 부르세요."
    )]
    async fn overview(&self) -> CallToolResult {
        self.work(|bench| Ok(vec![json(&bench.overview()?)?])).await
    }

    #[tool(description = "씬 파일을 읽습니다. entity를 주면 그것만 봅니다.")]
    async fn scene_read(&self, Parameters(request): Parameters<SceneName>) -> CallToolResult {
        self.work(move |bench| {
            let scene = bench.read_scene(&request.scene)?;
            match &request.entity {
                None => Ok(vec![text(scene.to_json())]),
                Some(id) => {
                    let entity = scene
                        .entity(id)
                        .ok_or_else(|| anyhow::anyhow!("`{id}` 엔티티가 없습니다"))?;
                    Ok(vec![json(entity)?])
                }
            }
        })
        .await
    }

    #[tool(description = "씬을 고치고 저장합니다. Studio를 켜 두면 바로 반영됩니다. \
                          결과는 screenshot으로 확인하세요.")]
    async fn scene_edit(&self, Parameters(request): Parameters<EditRequest>) -> CallToolResult {
        self.work(move |bench| {
            let changes = bench.edit(&request.scene, &request.edits)?;
            Ok(vec![text(if changes.is_empty() {
                "바뀐 것이 없습니다".to_owned()
            } else {
                format!("저장했습니다: {}", changes.join(", "))
            })])
        })
        .await
    }

    #[tool(
        description = "새 씬 파일을 만듭니다. 이미 있는 씬은 scene_edit으로 고치세요. 두 씬을 문으로 이으려면 \
                          새 씬을 문 없이 만들고, 원래 씬에 문을 단 뒤, 새 씬에 돌아오는 문을 답니다."
    )]
    async fn scene_create(&self, Parameters(request): Parameters<CreateRequest>) -> CallToolResult {
        self.work(move |bench| {
            bench.create(&request.name, &request.scene)?;
            Ok(vec![text(format!("`{}` 씬을 만들었습니다.", request.name))])
        })
        .await
    }

    #[tool(description = "씬 파일의 JSON 스키마. 어떤 필드가 있는지 정확히 알아야 할 때 씁니다.")]
    async fn scene_schema(&self) -> CallToolResult {
        self.work(|_| Ok(vec![json(&Scene::schema())?])).await
    }

    #[tool(description = "씬을 그려서 이미지로 돌려줍니다. 배치를 볼 때는 sharp를 켜고, \
                          전체를 볼 때는 distance를 40쯤으로 하세요.")]
    async fn screenshot(&self, Parameters(request): Parameters<ShotRequest>) -> CallToolResult {
        self.work(move |bench| Ok(vec![picture(&bench.screenshot(&request)?)?])).await
    }

    #[tool(
        description = "씬을 처음부터 실행하며 플레이어를 움직이고, 끝난 뒤의 위치를 알려 줍니다. \
                          충돌, 계단, 순찰, 대화, 문을 확인할 때 씁니다. 나온 대사와 고를 수 있던 대답, 기억한 값도 알려 줍니다. \
                          같은 입력이면 결과도 같습니다."
    )]
    async fn play(&self, Parameters(request): Parameters<PlayRequest>) -> CallToolResult {
        self.work(move |bench| {
            let result = bench.play(&request)?;
            let mut content = vec![json(&result.report)?];
            if let Some(image) = &result.image {
                content.push(picture(image)?);
            }
            Ok(content)
        })
        .await
    }

    #[tool(description = "스프라이트 한 프레임을 글자 격자와 팔레트로 읽습니다.")]
    async fn sprite_read(&self, Parameters(request): Parameters<SpriteRead>) -> CallToolResult {
        self.work(move |bench| Ok(vec![json(&bench.read_sprite(&request.sheet, request.frame)?)?]))
            .await
    }

    #[tool(description = "글자 격자로 적은 도트 그림을 PNG 스프라이트로 저장합니다. \
                          발밑이 맨 아랫줄에 닿게 그리세요.")]
    async fn sprite_write(&self, Parameters(request): Parameters<SpriteWrite>) -> CallToolResult {
        self.work(move |bench| {
            let path = bench.write_sprite(&request)?;
            Ok(vec![text(format!("{path}를 저장했습니다. 씬에서 sprite.sheet로 쓸 수 있습니다."))])
        })
        .await
    }
}

#[tool_handler(
    name = "dotorama",
    instructions = "Dotorama는 도트 2.5D 게임 엔진입니다. overview로 있는 것을 확인하고, \
                    scene_edit으로 고친 뒤, screenshot으로 눈으로 확인하세요. \
                    좌표는 [x, z]이고 x는 오른쪽, z는 화면 앞쪽으로 커집니다. 1칸은 16픽셀입니다. \
                    높이는 지형에서 자동으로 정해집니다. 지형 높이는 반 칸 단위이고, \
                    캐릭터는 반 칸(1)까지만 올라갑니다."
)]
impl ServerHandler for Server {}
