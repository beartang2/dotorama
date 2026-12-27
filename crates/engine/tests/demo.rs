//! 데모 에셋으로 조립 층 전체를 확인합니다.

use dotorama_engine::render::{Gpu, wgpu};
use dotorama_engine::{Project, Shot, Stage, View};

fn demo() -> (Project, Stage) {
    let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../../games/lantern/assets");
    let project = Project::open(assets).unwrap();
    let stage = Stage::load(&project, "village").unwrap();
    (project, stage)
}

#[test]
fn clicking_the_middle_of_the_screen_finds_the_followed_hero() {
    let (_, stage) = demo();
    assert_eq!(stage.pick([0.5, 0.5], 16.0 / 9.0, &Shot::default()), Some("hero"));
    let lamp = stage.scene.entity("lamp_hill").unwrap().pos;
    let shot = Shot { at: Some(lamp), distance: Some(8.0), ..Default::default() };
    assert_eq!(stage.pick([0.5, 0.5], 1.0, &shot), Some("lamp_hill"));
}

/// 진짜로 그려 보고, 화면이 비어 있지 않은지와 등불이 주변을 밝히는지 확인합니다.
/// 그래픽 장치가 없는 환경에서는 건너뜁니다. CI에서는 `DOTORAMA_REQUIRE_GPU=1`로 반드시 돌립니다.
#[test]
fn lanterns_light_up_the_village() {
    let gpu = match pollster::block_on(Gpu::headless()) {
        Ok(gpu) => gpu,
        Err(error) if std::env::var_os("DOTORAMA_REQUIRE_GPU").is_none() => {
            eprintln!("건너뜀: {error}");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    println!("{}", gpu.describe());
    let (_, mut stage) = demo();
    let mut view = View::new(&gpu, wgpu::TextureFormat::Rgba8UnormSrgb);
    let lamp = stage.scene.entity("lamp_path").unwrap().pos;
    let shot = Shot { at: Some(lamp), distance: Some(9.0), sharp: true, ..Default::default() };
    let brightness = |pixels: &[u8]| {
        pixels.as_chunks::<4>().0.iter().map(|p| f64::from(p[0]) + f64::from(p[1])).sum::<f64>()
            / (pixels.len() / 4) as f64
    };
    let lit = view.capture(&stage, &shot, [320, 180]);
    let mut dark = stage.scene.clone();
    dark.entities.iter_mut().for_each(|e| e.light = None);
    stage.preview(dark);
    let unlit = view.capture(&stage, &shot, [320, 180]);
    let (lit, unlit) = (brightness(&lit.pixels), brightness(&unlit.pixels));
    assert!(unlit > 5.0, "달빛만으로도 완전히 검지는 않음: {unlit}");
    assert!(lit > unlit * 1.3, "등불을 켜면 확실히 밝아짐: {lit} / {unlit}");
}
