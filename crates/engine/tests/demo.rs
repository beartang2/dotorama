//! 데모 에셋으로 조립 층 전체를 확인합니다.

use dotorama_engine::render::{Gpu, wgpu};
use dotorama_engine::sim::Input;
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

#[test]
fn ground_points_survive_a_round_trip_through_the_screen() {
    let (_, stage) = demo();
    let shot = Shot { at: Some([15.5, 8.0]), distance: Some(20.0), ..Default::default() };
    // 광장, 계단 위 언덕, 강물
    for [x, z] in [[15.5, 14.5], [15.5, 3.5], [27.0, 11.5]] {
        let surface = stage.world.ground.surface([x, z].into());
        let at = stage.project([x, surface, z].into(), 1.6, &shot).unwrap();
        let back = stage.pick_ground(at, 1.6, &shot).unwrap();
        assert!(back.distance([x, surface, z].into()) < 0.1, "{x},{z} → {back}");
    }
}

#[test]
fn walking_and_places_make_the_right_sounds() {
    let (_, mut stage) = demo();
    let names = |stage: &mut Stage| -> (Vec<String>, Vec<String>) {
        let name = |c: &dotorama_engine::audio::Clip| {
            c.path().file_stem().unwrap().to_string_lossy().into_owned()
        };
        let mix = stage.mix();
        (
            mix.loops.iter().map(|l| name(&l.clip)).collect(),
            mix.hits.iter().map(|h| name(&h.clip)).collect(),
        )
    };
    let (loops, hits) = names(&mut stage);
    assert!(loops.contains(&"music_village".into()) && loops.contains(&"night".into()));
    assert!(!loops.contains(&"waterfall".into()), "멀리 있는 폭포는 들리지 않음");
    assert!(hits.is_empty());

    // 흙길에서 돌바닥 광장으로 올라갑니다.
    let up = Input { direction: [0.0, -1.0].into(), ..Default::default() };
    (0..60).for_each(|_| stage.step(up));
    let (_, hits) = names(&mut stage);
    assert!(hits.contains(&"step_dirt".into()) && hits.contains(&"step_stone".into()), "{hits:?}");
    assert!(names(&mut stage).1.is_empty(), "효과음은 한 번만 나감");

    // 폭포로 가는 다리 근처
    let mut near = stage.scene.clone();
    near.entities.iter_mut().find(|e| e.id == "hero").unwrap().pos = [26.0, 12.5];
    stage.preview(near);
    let (loops, _) = names(&mut stage);
    assert!(loops.contains(&"waterfall".into()) && loops.contains(&"stream".into()), "{loops:?}");
    assert_eq!(loops.iter().filter(|l| *l == "stream").count(), 1, "같은 소리는 하나로 합침");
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
