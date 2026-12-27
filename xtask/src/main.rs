//! 저장소 관리 작업.
//!
//! - `cargo xtask arch`: 크레이트 의존 방향을 검사하고 docs/ARCHITECTURE.md의 그림을 갱신
//! - `cargo xtask arch --check`: 갱신하지 않고 검사만 (CI용)
//! - `cargo xtask bundle <대상>`: 나눠 줄 수 있는 묶음을 dist/에 만들기

mod bundle;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

const BEGIN: &str = "<!-- arch:begin -->";
const END: &str = "<!-- arch:end -->";

#[derive(Deserialize)]
struct Rules {
    layers: toml::Table,
    allow: BTreeMap<String, Vec<String>>,
}

type Graph = BTreeMap<String, BTreeSet<String>>;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["arch"] => arch(false),
        ["arch", "--check"] => arch(true),
        ["bundle", target] => bundle::run(root(), target),
        _ => bail!(
            "사용법:\n  cargo xtask arch [--check]\n  cargo xtask bundle mac|windows|linux|ios-sim|ios"
        ),
    }
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask는 저장소 바로 아래에 있습니다")
}

fn arch(check_only: bool) -> Result<()> {
    let root = root();
    let rules: Rules = toml::from_str(&std::fs::read_to_string(root.join("architecture.toml"))?)?;
    let graph = actual_graph(root)?;
    verify(&graph, &rules)?;

    let path = root.join("docs/ARCHITECTURE.md");
    let doc = std::fs::read_to_string(&path)?;
    let (head, rest) = doc.split_once(BEGIN).context("arch:begin 표시가 없습니다")?;
    let (_, tail) = rest.split_once(END).context("arch:end 표시가 없습니다")?;
    let updated = format!("{head}{BEGIN}\n{}{END}{tail}", mermaid(&graph, &rules));

    if updated == doc {
        println!("구조 검사 통과: 크레이트 {}개, 규칙 위반 없음", graph.len());
    } else if check_only {
        bail!("구조 그림이 코드와 다릅니다. `cargo xtask arch`를 실행하고 커밋하세요.");
    } else {
        std::fs::write(&path, updated)?;
        println!("구조 그림을 갱신했습니다.");
    }
    Ok(())
}

/// `cargo metadata`에서 저장소 안 크레이트끼리의 의존만 뽑습니다.
fn actual_graph(root: &Path) -> Result<Graph> {
    let out = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(root)
        .output()?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr));
    }
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    let packages = meta["packages"].as_array().context("packages")?;
    let names: BTreeSet<&str> =
        packages.iter().filter_map(|p| p["name"].as_str()).filter(|n| *n != "xtask").collect();
    let mut graph = Graph::new();
    for package in packages {
        let name = package["name"].as_str().unwrap_or_default();
        if !names.contains(name) {
            continue;
        }
        let deps = package["dependencies"].as_array().into_iter().flatten();
        graph.insert(
            name.to_owned(),
            deps.filter(|d| d["kind"].is_null())
                .filter_map(|d| d["name"].as_str())
                .filter(|d| names.contains(d))
                .map(str::to_owned)
                .collect(),
        );
    }
    Ok(graph)
}

fn verify(graph: &Graph, rules: &Rules) -> Result<()> {
    let mut problems = Vec::new();
    for (name, deps) in graph {
        let Some(allowed) = rules.allow.get(name) else {
            problems.push(format!("{name}: architecture.toml에 등록되지 않았습니다"));
            continue;
        };
        for dep in deps.iter().filter(|d| !allowed.contains(d)) {
            problems.push(format!("{name} → {dep}: 허용되지 않은 의존입니다"));
        }
    }
    if !problems.is_empty() {
        bail!("구조 규칙 위반\n  {}", problems.join("\n  "));
    }
    Ok(())
}

fn mermaid(graph: &Graph, rules: &Rules) -> String {
    let short = |name: &str| name.trim_start_matches("dotorama-").to_owned();
    let mut out = String::from("```mermaid\nflowchart TB\n");
    let layers: Vec<_> = rules.layers.iter().collect();
    for (i, (label, members)) in layers.iter().enumerate().rev() {
        let _ = writeln!(out, "  subgraph L{i}[\"{label}\"]");
        for member in members.as_array().into_iter().flatten().filter_map(|m| m.as_str()) {
            let _ = writeln!(out, "    {}", short(member));
        }
        out.push_str("  end\n");
    }
    for (name, deps) in graph {
        for dep in deps {
            let _ = writeln!(out, "  {} --> {}", short(name), short(dep));
        }
    }
    out.push_str("```\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upward_dependency_is_rejected() {
        let rules = Rules {
            layers: toml::Table::new(),
            allow: BTreeMap::from([
                ("render".into(), vec![]),
                ("engine".into(), vec!["render".into()]),
            ]),
        };
        let good = Graph::from([
            ("engine".into(), BTreeSet::from(["render".into()])),
            ("render".into(), BTreeSet::new()),
        ]);
        assert!(verify(&good, &rules).is_ok());
        let bad = Graph::from([("render".into(), BTreeSet::from(["engine".into()]))]);
        assert!(verify(&bad, &rules).unwrap_err().to_string().contains("render → engine"));
    }
}
