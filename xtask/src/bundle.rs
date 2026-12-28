//! 플랫폼별 배포 묶음. 결과는 모두 `dist/`에 생깁니다.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const GAME_ASSETS: &str = "games/lantern/assets";
const FONT_LICENSE: &str = "crates/ui/fonts/Galmuri-OFL.md";
const ID: &str = "io.github.beartang2";

pub fn run(root: &Path, target: &str) -> Result<()> {
    let dist = root.join("dist");
    fs::create_dir_all(&dist)?;
    let bundler = Bundler { root, dist };
    match target {
        "mac" => bundler.mac(),
        "windows" => bundler.folder("windows", ".exe"),
        "linux" => bundler.folder("linux", ""),
        "ios-sim" => bundler.ios("aarch64-apple-ios-sim", "ios-simulator"),
        "ios" => bundler.ios("aarch64-apple-ios", "ios-device-unsigned"),
        _ => bail!("모르는 대상 `{target}`. mac, windows, linux, ios-sim, ios 중 하나를 쓰세요"),
    }
}

struct Bundler<'a> {
    root: &'a Path,
    dist: PathBuf,
}

impl Bundler<'_> {
    /// 릴리스 빌드 후 실행 파일이 있는 폴더를 돌려줍니다.
    fn build(&self, target: Option<&str>, packages: &[&str]) -> Result<PathBuf> {
        let mut cargo = Command::new(env!("CARGO"));
        cargo.current_dir(self.root).args(["build", "--release"]);
        for package in packages {
            cargo.args(["-p", package]);
        }
        if let Some(target) = target {
            cargo.args(["--target", target]);
        }
        call(&mut cargo)?;
        let base = std::env::var_os("CARGO_TARGET_DIR")
            .map_or_else(|| self.root.join("target"), PathBuf::from);
        Ok(target.map_or(base.clone(), |t| base.join(t)).join("release"))
    }

    fn fresh(&self, name: &str) -> Result<PathBuf> {
        let dir = self.dist.join(name);
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    /// 게임 에셋과, 함께 나눠 줘야 하는 글꼴 라이선스
    fn resources(&self, to: &Path) -> Result<()> {
        copy_dir(&self.root.join(GAME_ASSETS), &to.join("assets"))?;
        let licenses = to.join("licenses");
        fs::create_dir_all(&licenses)?;
        fs::copy(self.root.join(FONT_LICENSE), licenses.join("Galmuri-OFL.md"))?;
        Ok(())
    }

    /// Windows와 Linux: 실행 파일 옆에 assets 폴더
    fn folder(&self, platform: &str, suffix: &str) -> Result<()> {
        let from = self.build(None, &["lantern", "dotorama-studio", "dotorama-mcp"])?;
        let out = self.fresh(&format!("dotorama-{VERSION}-{platform}"))?;
        for name in ["lantern", "dotorama-studio", "dotorama-mcp"] {
            let file = format!("{name}{suffix}");
            fs::copy(from.join(&file), out.join(&file)).with_context(|| file.clone())?;
        }
        self.resources(&out)?;
        println!("{}", out.display());
        Ok(())
    }

    /// Apple Silicon과 Intel에서 모두 도는 앱 두 개
    fn mac(&self) -> Result<()> {
        let packages = ["lantern", "dotorama-studio", "dotorama-mcp"];
        let arm = self.build(Some("aarch64-apple-darwin"), &packages)?;
        let intel = self.build(Some("x86_64-apple-darwin"), &packages)?;
        let out = self.fresh(&format!("dotorama-{VERSION}-mac"))?;
        let apps = [
            MacApp {
                name: "Dotorama Studio",
                id: "dotorama.studio",
                binaries: &["dotorama-studio", "dotorama-mcp"],
                icon: "crates/studio/icon.png",
            },
            MacApp {
                name: "Lantern Village",
                id: "lantern",
                binaries: &["lantern"],
                icon: "games/lantern/icon.png",
            },
        ];
        for app in apps {
            let contents = out.join(format!("{}.app/Contents", app.name));
            let (bin, resources) = (contents.join("MacOS"), contents.join("Resources"));
            fs::create_dir_all(&bin)?;
            for name in app.binaries {
                call(Command::new("lipo").args(["-create", "-output"]).args([
                    bin.join(name),
                    arm.join(name),
                    intel.join(name),
                ]))?;
            }
            self.resources(&resources)?;
            self.icns(&self.root.join(app.icon), &resources.join("icon.icns"))?;
            fs::write(contents.join("Info.plist"), app.plist())?;
            // 개발자 인증서가 없으므로 임시 서명만 합니다. Apple Silicon은 이것이라도 있어야 실행됩니다.
            for name in app.binaries.iter().skip(1) {
                call(
                    Command::new("codesign").args(["--force", "--sign", "-"]).arg(bin.join(name)),
                )?;
            }
            let bundle = out.join(format!("{}.app", app.name));
            call(Command::new("codesign").args(["--force", "--sign", "-"]).arg(&bundle))?;
        }
        println!("{}", out.display());
        Ok(())
    }

    fn icns(&self, png: &Path, output: &Path) -> Result<()> {
        let set = self.fresh("icon.iconset")?;
        for size in [16, 32, 128, 256, 512] {
            for (scale, suffix) in [(1, ""), (2, "@2x")] {
                let pixels = (size * scale).to_string();
                let file = set.join(format!("icon_{size}x{size}{suffix}.png"));
                call(
                    Command::new("sips")
                        .args(["-z", &pixels, &pixels])
                        .arg(png)
                        .arg("--out")
                        .arg(file),
                )?;
            }
        }
        call(Command::new("iconutil").args(["-c", "icns", "-o"]).arg(output).arg(&set))?;
        fs::remove_dir_all(set)?;
        Ok(())
    }

    fn ios(&self, target: &str, label: &str) -> Result<()> {
        let from = self.build(Some(target), &["lantern"])?;
        let out = self.fresh(&format!("lantern-{VERSION}-{label}"))?;
        let app = out.join("Lantern.app");
        fs::create_dir_all(&app)?;
        fs::copy(from.join("lantern"), app.join("lantern"))?;
        self.resources(&app)?;
        for (file, pixels) in [("Icon60@2x.png", "120"), ("Icon60@3x.png", "180")] {
            call(
                Command::new("sips")
                    .args(["-z", pixels, pixels])
                    .arg(self.root.join("games/lantern/icon.png"))
                    .arg("--out")
                    .arg(app.join(file)),
            )?;
        }
        let platform = if target.ends_with("-sim") { "iPhoneSimulator" } else { "iPhoneOS" };
        fs::write(app.join("Info.plist"), ios_plist(platform))?;
        println!("{}", app.display());
        Ok(())
    }
}

struct MacApp<'a> {
    name: &'a str,
    id: &'a str,
    /// 첫 번째가 앱의 실행 파일
    binaries: &'a [&'a str],
    icon: &'a str,
}

impl MacApp<'_> {
    fn plist(&self) -> String {
        plist(&[
            ("CFBundleName", text(self.name)),
            ("CFBundleDisplayName", text(self.name)),
            ("CFBundleIdentifier", text(&format!("{ID}.{}", self.id))),
            ("CFBundleExecutable", text(self.binaries[0])),
            ("CFBundleIconFile", text("icon")),
            ("CFBundlePackageType", text("APPL")),
            ("CFBundleShortVersionString", text(VERSION)),
            ("CFBundleVersion", text(VERSION)),
            // 소리 라이브러리(cpal 0.18)가 요구하는 가장 낮은 버전
            ("LSMinimumSystemVersion", text("14.2")),
            ("NSHighResolutionCapable", "<true/>".into()),
        ])
    }
}

fn ios_plist(platform: &str) -> String {
    let landscape = "<array><string>UIInterfaceOrientationLandscapeLeft</string>\
                     <string>UIInterfaceOrientationLandscapeRight</string></array>";
    plist(&[
        ("CFBundleName", text("Lantern")),
        ("CFBundleDisplayName", text("등불 마을")),
        ("CFBundleIdentifier", text(&format!("{ID}.lantern"))),
        ("CFBundleExecutable", text("lantern")),
        ("CFBundlePackageType", text("APPL")),
        ("CFBundleShortVersionString", text(VERSION)),
        ("CFBundleVersion", text(VERSION)),
        ("CFBundleIconFiles", "<array><string>Icon60</string></array>".into()),
        ("CFBundleSupportedPlatforms", format!("<array><string>{platform}</string></array>")),
        ("MinimumOSVersion", text("15.0")),
        ("LSRequiresIPhoneOS", "<true/>".into()),
        ("UIRequiresFullScreen", "<true/>".into()),
        ("UIStatusBarHidden", "<true/>".into()),
        ("UIDeviceFamily", "<array><integer>1</integer><integer>2</integer></array>".into()),
        ("UILaunchScreen", "<dict/>".into()),
        ("UIRequiredDeviceCapabilities", "<array><string>metal</string></array>".into()),
        ("UISupportedInterfaceOrientations", landscape.into()),
        ("UISupportedInterfaceOrientations~ipad", landscape.into()),
    ])
}

fn text(value: &str) -> String {
    let escaped = value.replace('&', "&amp;").replace('<', "&lt;");
    format!("<string>{escaped}</string>")
}

fn plist(entries: &[(&str, String)]) -> String {
    let body: String =
        entries.iter().map(|(key, value)| format!("  <key>{key}</key>{value}\n")).collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n{body}</dict>\n</plist>\n"
    )
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from).with_context(|| from.display().to_string())? {
        let path = entry?.path();
        let target = to.join(path.file_name().context("파일 이름")?);
        if path.is_dir() {
            copy_dir(&path, &target)?;
        } else {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

fn call(command: &mut Command) -> Result<()> {
    let status = command.status().with_context(|| format!("실행할 수 없습니다: {command:?}"))?;
    ensure!(status.success(), "실패했습니다: {command:?}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plist_escapes_special_characters() {
        let out = plist(&[("Name", text("A & <B>"))]);
        assert!(out.contains("<key>Name</key><string>A &amp; &lt;B></string>"));
    }
}
