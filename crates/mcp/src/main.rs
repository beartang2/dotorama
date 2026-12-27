use anyhow::Result;
use dotorama_engine::render::{Gpu, wgpu};
use dotorama_engine::{Project, Shot, Stage, View};

fn main() -> Result<()> {
    env_logger::init();
    let args: Vec<String> = std::env::args().collect();
    let project = Project::open(&args[2])?;
    let mut stage = Stage::load(&project, &args[3])?;
    let gpu = pollster::block_on(Gpu::headless())?;
    println!("{}", gpu.describe());
    let mut view = View::new(&gpu, wgpu::TextureFormat::Rgba8UnormSrgb);
    for _ in 0..args.get(5).map_or(60, |v| v.parse().unwrap()) {
        stage.step(Default::default());
    }
    let mut shot = Shot::default();
    if let Some(a) = args.get(6) {
        let v: Vec<f32> = a.split(',').map(|v| v.parse().unwrap()).collect();
        shot.at = Some([v[0], v[1]]);
        shot.distance = v.get(2).copied();
        shot.sharp = v.len() > 3;
    }
    let t = std::time::Instant::now();
    view.capture(&stage, &shot, [1280, 720]).save(args[4].as_ref())?;
    println!("{:?}", t.elapsed());
    Ok(())
}
