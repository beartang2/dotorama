//! 게임 실행기: 창을 열고, 입력을 받고, 고정 스텝으로 진행하며 그립니다.
//!
//! ```no_run
//! dotorama_app::App::new("내 게임", "village")
//!     .dev_assets(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"))
//!     .run()
//!     .unwrap();
//! ```

mod controls;
mod files;
mod gamepad;
mod menu;
mod quality;
mod saves;

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use dotorama_engine::audio::Speaker;
use dotorama_engine::render::{Gpu, Screen};
use dotorama_engine::{Clock, Hud, Meter, Project, Shot, Spot, Stage, Target, View};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

pub use dotorama_engine as engine;
pub use dotorama_engine::Game;

use controls::Controls;
use gamepad::Gamepad;
use menu::{Command, Menu};
use quality::Quality;
use saves::Saves;

/// 파일이 바뀌었는지 확인하는 간격
const WATCH_EVERY: Duration = Duration::from_millis(400);
/// 갑자기 꺼져도 이만큼만 잃습니다.
const SAVE_EVERY: Duration = Duration::from_secs(10);

pub struct App {
    title: String,
    scene: String,
    dev_assets: Option<String>,
    watch: bool,
    game: Option<Box<dyn Game>>,
    saves: Option<String>,
}

impl App {
    pub fn new(title: &str, scene: &str) -> Self {
        Self {
            title: title.into(),
            scene: scene.into(),
            dev_assets: None,
            // 개발 중에는 씬 파일을 고치면 바로 반영합니다.
            watch: cfg!(debug_assertions),
            game: None,
            saves: None,
        }
    }

    /// 설치하지 않고 `cargo run`으로 실행할 때 쓸 에셋 폴더
    pub fn dev_assets(mut self, path: &str) -> Self {
        self.dev_assets = Some(path.into());
        self
    }

    /// 게임 고유의 규칙
    pub fn game(mut self, game: impl Game + 'static) -> Self {
        self.game = Some(Box::new(game));
        self
    }

    /// 자동으로 저장하고, 다음에 켜면 이어 합니다. `id`는 저장 폴더 이름입니다.
    pub fn saves(mut self, id: &str) -> Self {
        self.saves = Some(id.into());
        self
    }

    /// 창이 닫힐 때까지 실행합니다.
    pub fn run(self) -> Result<()> {
        env_logger::Builder::from_env(
            env_logger::Env::default().default_filter_or("warn,dotorama=info"),
        )
        .init();
        let project = files::find_assets(self.dev_assets.as_deref())?;
        let mut saves = self.saves.as_deref().and_then(Saves::new);
        let stage = match saves.as_mut().and_then(|s| s.resume(&project)) {
            Some(stage) => stage,
            None => Stage::load(&project, &self.scene)?,
        };
        let event_loop = EventLoop::new()?;
        event_loop.set_control_flow(ControlFlow::Poll);
        let mut runner = Runner {
            fingerprint: project.fingerprint(),
            app: self,
            project,
            stage,
            clock: Clock::default(),
            controls: Controls::default(),
            gamepad: Gamepad::default(),
            meter: Meter::default(),
            menu: Menu::default(),
            saves,
            saved: Instant::now(),
            last: Instant::now(),
            checked: Instant::now(),
            window: None,
            failure: None,
        };
        event_loop.run_app(&mut runner)?;
        runner.failure.map_or(Ok(()), Err)
    }
}

/// 실제로 그려야 하는 픽셀 크기.
///
/// iOS의 `inner_size`는 노치와 홈 막대를 뺀 크기인데, 그림은 화면 전체를 덮으므로
/// 그대로 쓰면 가로로 늘어나 보입니다.
fn drawable_size(window: &Window) -> [u32; 2] {
    let size = if cfg!(target_os = "ios") { window.outer_size() } else { window.inner_size() };
    [size.width, size.height]
}

struct Runner {
    app: App,
    project: Project,
    stage: Stage,
    clock: Clock,
    controls: Controls,
    gamepad: Gamepad,
    meter: Meter,
    menu: Menu,
    saves: Option<Saves>,
    saved: Instant,
    last: Instant,
    checked: Instant,
    fingerprint: u64,
    window: Option<Open>,
    failure: Option<anyhow::Error>,
}

struct Open {
    window: Arc<Window>,
    gpu: Gpu,
    screen: Screen,
    view: View,
    quality: Quality,
    speaker: Speaker,
}

impl Open {
    fn new(event_loop: &ActiveEventLoop, title: &str) -> Result<Self> {
        let mut attributes = Window::default_attributes().with_title(title);
        // iOS는 크기를 지정하면 화면보다 큰 창을 그대로 만들어 왼쪽 위만 보입니다.
        // 지정하지 않으면 화면 전체를 씁니다.
        if cfg!(not(target_os = "ios")) {
            attributes = attributes
                .with_inner_size(winit::dpi::LogicalSize::new(1280.0, 720.0))
                .with_min_inner_size(winit::dpi::LogicalSize::new(480.0, 320.0));
        }
        let window = Arc::new(event_loop.create_window(attributes)?);
        let size = drawable_size(&window);
        let (gpu, screen) = pollster::block_on(Screen::open(window.clone(), size, true))?;
        log::info!("화면 크기: {}×{}, 형식 {:?}", size[0], size[1], screen.format());
        let view = View::new(&gpu, screen.format());
        Ok(Self {
            window,
            gpu,
            screen,
            view,
            quality: Quality::default(),
            speaker: Speaker::default(),
        })
    }
}

impl ApplicationHandler for Runner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        match Open::new(event_loop, &self.app.title) {
            Ok(open) => {
                self.last = Instant::now();
                self.window = Some(open);
            }
            Err(error) => {
                self.failure = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(open) = &mut self.window else { return };
        self.controls.handle(&event, open.window.scale_factor() as f32);
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Focused(false) => self.save(),
            WindowEvent::RedrawRequested => {
                let command = self.frame();
                if command == Some(Command::Quit) {
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }

    /// iPhone에서 홈으로 나갈 때. 다시 돌아오지 않고 꺼질 수 있으므로 여기서 저장합니다.
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.save();
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.save();
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(open) = &self.window {
            open.window.request_redraw();
        }
    }
}

impl Runner {
    /// 한 프레임. 실행기 전체에 관한 명령이 나오면 돌려줍니다.
    fn frame(&mut self) -> Option<Command> {
        let now = Instant::now();
        let elapsed = (now - self.last).as_secs_f32();
        self.last = now;
        self.meter.tick(elapsed);
        self.reload_if_changed(now);
        self.controls.gamepad(self.gamepad.poll());

        let mut command = self.press_spots();
        if std::mem::take(&mut self.controls.menu) {
            self.menu.toggle();
        }
        let place = self.stage.name().to_owned();
        for _ in 0..self.clock.advance(elapsed) {
            let input = self.controls.step();
            if self.menu.is_open() {
                command = command.or(self.menu.steer(input));
            } else if let Some(game) = &mut self.app.game {
                self.stage.play_step(game.as_mut(), input);
            } else {
                self.stage.step(input);
            }
        }
        match command {
            Some(Command::ToggleSound) => self.controls.muted ^= true,
            Some(Command::Restart) => self.restart(),
            Some(Command::Quit) | None => {}
        }
        if place != self.stage.name() || now - self.saved > SAVE_EVERY {
            self.save();
        }

        let Some(open) = &mut self.window else { return command };
        if open.speaker.muted() != self.controls.muted {
            open.speaker.set_muted(self.controls.muted);
        }
        open.speaker.play(&self.stage.mix());
        // 크기 변경 이벤트에 기대지 않고 직접 확인하면, 회전하거나 창을 옮기는 사이에 놓치지 않습니다.
        let size = drawable_size(&open.window);
        if size != open.screen.size() {
            open.screen.resize(&open.gpu, size);
            log::info!("화면 크기: {}×{}", size[0], size[1]);
        }
        let Some(frame) = open.screen.next(&open.gpu) else { return command };
        let size = open.quality.internal_size(open.screen.size(), elapsed);
        let screen = open.screen.size();
        let lines = if self.controls.stats {
            self.meter.lines(&open.gpu, screen, size)
        } else {
            Vec::new()
        };
        let hud = Hud {
            stats: &lines,
            menu: self.menu.show(self.controls.muted),
            button: self.controls.touched,
        };
        let target = Target { view: &frame.view, screen, internal: size };
        // 멈춘 동안에도 시계는 흐르므로, 마지막 자리에 고정하지 않으면 걷던 캐릭터가 떨립니다.
        let alpha = if self.menu.is_open() { 1.0 } else { self.clock.alpha() };
        open.view.render(&self.stage, alpha, &Shot::default(), &hud, &target);
        open.window.pre_present_notify();
        frame.present(&open.gpu);
        command
    }

    /// 짧게 누른 자리에 있는 것을 처리합니다. 메뉴에서 명령을 골랐으면 돌려줍니다.
    fn press_spots(&mut self) -> Option<Command> {
        let mut command = None;
        for tap in self.controls.take_taps() {
            match self.window.as_ref().and_then(|open| open.view.spot(tap.at)) {
                Some(Spot::MenuButton) => self.menu.toggle(),
                Some(Spot::MenuItem(item)) => command = self.menu.choose(item),
                Some(Spot::Answer(answer)) => self.controls.press_answer(answer),
                None => {
                    // 대답이나 메뉴를 빗나간 터치가 엉뚱한 것을 고르지 않게 합니다.
                    let choosing =
                        self.stage.world.dialogue().is_some_and(|d| d.choosing().is_some());
                    if tap.finger && !choosing && !self.menu.is_open() {
                        self.controls.press_action();
                    }
                }
            }
        }
        command
    }

    fn save(&mut self) {
        self.saved = Instant::now();
        if let Some(saves) = &mut self.saves {
            saves.store(&self.stage);
        }
    }

    fn restart(&mut self) {
        match Stage::load(&self.project, &self.app.scene) {
            Ok(stage) => {
                self.stage = stage;
                if let Some(saves) = &mut self.saves {
                    saves.clear();
                }
                if let Some(open) = &mut self.window {
                    open.view.forget();
                }
            }
            Err(error) => log::warn!("처음부터 시작할 수 없습니다. {error:#}"),
        }
    }

    fn reload_if_changed(&mut self, now: Instant) {
        if !self.app.watch || now - self.checked < WATCH_EVERY {
            return;
        }
        self.checked = now;
        let fingerprint = self.project.fingerprint();
        if fingerprint == self.fingerprint {
            return;
        }
        self.fingerprint = fingerprint;
        match self.stage.reload(&self.project) {
            Ok(changes) => log::info!("씬 다시 읽음: {} 군데 바뀜", changes.len()),
            Err(error) => log::warn!("바뀐 씬을 읽을 수 없어 이전 상태를 유지합니다.\n{error:#}"),
        }
    }
}
