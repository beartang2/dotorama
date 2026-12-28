//! Claude가 Dotorama를 다루는 창구.
//!
//! 인자 없이 `serve`로 실행하면 표준 입출력으로 말하는 MCP 서버가 되고,
//! `shot`, `play`, `check`는 같은 기능을 터미널에서 바로 쓰는 명령입니다.

mod server;
mod sprite_text;
mod workbench;

use std::path::Path;

use anyhow::{Context, Result, bail};
use workbench::{InputStep, PlayRequest, ShotRequest, Workbench};

const USAGE: &str = "사용법:
  dotorama-mcp serve <에셋 폴더>                    MCP 서버 (Claude가 실행)
  dotorama-mcp shot  <에셋 폴더> <씬> <저장.png> [옵션]
      --at x,z  --distance n  --pitch 도  --size 1280x720  --seconds 초  --sharp  --no-ui
  dotorama-mcp play  <에셋 폴더> <씬> <right:2,run-up:1,act:0.5,...> [저장.png] [shot 옵션]
  dotorama-mcp check <에셋 폴더>                    모든 씬 검사
  dotorama-mcp schema                               씬 형식(JSON 스키마)";

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["serve", root] => server::run(Workbench::open(root)?),
        ["shot", root, scene, out, ref options @ ..] => {
            let mut bench = Workbench::open(root)?;
            let request = shot_options(scene, options)?;
            let image = bench.screenshot(&request)?;
            image.save(Path::new(out))?;
            println!("{out} ({}×{}, {})", image.width, image.height, bench.gpu_name()?);
            Ok(())
        }
        ["play", root, scene, script, ref rest @ ..] => {
            let (out, shot) = match rest {
                [out, options @ ..] => (Some(*out), Some(shot_options(scene, options)?)),
                [] => (None, None),
            };
            let request = PlayRequest {
                scene: scene.into(),
                inputs: script_steps(script)?,
                memory: Default::default(),
                shot,
            };
            let result = Workbench::open(root)?.play(&request)?;
            println!("{}", serde_json::to_string_pretty(&result.report)?);
            if let (Some(out), Some(image)) = (out, result.image) {
                image.save(Path::new(out))?;
            }
            Ok(())
        }
        ["check", root] => {
            let bench = Workbench::open(root)?;
            let names = bench.project().scene_names()?;
            let failed: Vec<_> = names
                .iter()
                .filter_map(|name| bench.check(name).err().map(|e| format!("{name}: {e:#}")))
                .collect();
            if !failed.is_empty() {
                bail!("{}", failed.join("\n"));
            }
            println!("씬 {}개 모두 정상", names.len());
            Ok(())
        }
        ["schema"] => {
            let schema = dotorama_engine::scene::Scene::schema();
            println!("{}", serde_json::to_string_pretty(&schema)?);
            Ok(())
        }
        _ => bail!("{USAGE}"),
    }
}

fn shot_options(scene: &str, options: &[&str]) -> Result<ShotRequest> {
    let mut request = ShotRequest { scene: scene.into(), ..Default::default() };
    let mut rest = options.iter();
    while let Some(option) = rest.next() {
        match *option {
            "--sharp" => request.sharp = true,
            "--no-ui" => request.no_ui = true,
            _ => {}
        }
        if matches!(*option, "--sharp" | "--no-ui") {
            continue;
        }
        let value = *rest.next().with_context(|| format!("{option} 뒤에 값이 필요합니다"))?;
        match *option {
            "--at" => request.at = Some(pair(value, ',')?),
            "--size" => request.size = Some(pair(value, 'x')?),
            "--distance" => request.distance = Some(value.parse()?),
            "--pitch" => request.pitch = Some(value.parse()?),
            "--seconds" => request.seconds = Some(value.parse()?),
            _ => bail!("모르는 옵션 {option}\n{USAGE}"),
        }
    }
    Ok(request)
}

fn pair<T: std::str::FromStr>(text: &str, separator: char) -> Result<[T; 2]>
where
    T::Err: std::error::Error + Send + Sync + 'static,
{
    let (a, b) =
        text.split_once(separator).with_context(|| format!("`{text}`: 값 두 개가 필요합니다"))?;
    Ok([a.trim().parse()?, b.trim().parse()?])
}

/// `right:2,run-up:1,act:0.5` → 오른쪽으로 2초 걷고, 위로 1초 달리고, 행동 버튼을 누른 뒤 0.5초 기다리기
fn script_steps(text: &str) -> Result<Vec<InputStep>> {
    text.split(',')
        .map(|part| {
            let (name, seconds) = part.split_once(':').context("`방향:초` 형식으로 적으세요")?;
            let (run, name) = match name.trim().strip_prefix("run-") {
                Some(rest) => (true, rest),
                None => (false, name.trim()),
            };
            let action = name == "act";
            let name = if action { "stay" } else { name };
            let direction = serde_json::from_value(serde_json::Value::String(name.into()))
                .with_context(|| format!("모르는 방향 `{name}`"))?;
            Ok(InputStep { direction, seconds: seconds.trim().parse()?, run, action })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workbench::Direction;

    #[test]
    fn input_script_is_parsed() {
        let steps = script_steps("right:2, run-up:0.5, act:1").unwrap();
        assert_eq!((steps[2].direction, steps[2].action), (Direction::Stay, true));
        assert_eq!(steps[0].direction, Direction::Right);
        assert_eq!(
            (steps[1].direction, steps[1].run, steps[1].seconds),
            (Direction::Up, true, 0.5)
        );
        assert!(script_steps("옆으로:1").is_err());
    }
}
