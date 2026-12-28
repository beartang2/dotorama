//! Dotorama Studio: 씬을 실시간으로 보고 가볍게 만지는 앱.
//!
//! 저장하지 않은 상태라는 것이 없습니다. 슬라이더를 놓는 순간 파일에 적히고,
//! Claude나 편집기가 파일을 고치면 바로 화면에 나타납니다.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod brush;
mod history;
mod inspector;
mod lens;
mod palette;
mod recent;
mod session;
mod theme;
mod toolbar;
mod ui;
mod viewport;

use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use dotorama_engine::render::{Gpu, Screen, wgpu};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use ui::Ui;

fn main() -> Result<()> {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("warn,dotorama=info"),
    )
    .init();
    let project = std::env::args().nth(1).map(Into::into).or_else(recent::find);
    let event_loop = EventLoop::new()?;
    let mut app = App { ui: Ui::new(project), window: None, failure: None };
    event_loop.run_app(&mut app)?;
    app.failure.map_or(Ok(()), Err)
}

struct App {
    ui: Ui,
    window: Option<Open>,
    failure: Option<anyhow::Error>,
}

struct Open {
    window: Arc<Window>,
    gpu: Gpu,
    screen: Screen,
    egui: egui_winit::State,
    painter: egui_wgpu::Renderer,
    last: std::time::Instant,
}

impl Open {
    fn new(event_loop: &ActiveEventLoop) -> Result<Self> {
        let attributes = Window::default_attributes()
            .with_title("Dotorama Studio")
            .with_inner_size(winit::dpi::LogicalSize::new(1440.0, 860.0))
            .with_min_inner_size(winit::dpi::LogicalSize::new(900.0, 560.0));
        let window = Arc::new(event_loop.create_window(attributes)?);
        let size = window.inner_size();
        let (gpu, screen) =
            pollster::block_on(Screen::open(window.clone(), [size.width, size.height], false))?;
        let context = egui::Context::default();
        theme::apply(&context);
        let egui = egui_winit::State::new(
            context,
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(gpu.device.limits().max_texture_dimension_2d as usize),
        );
        let painter = egui_wgpu::Renderer::new(&gpu.device, screen.format(), Default::default());
        Ok(Self { window, gpu, screen, egui, painter, last: std::time::Instant::now() })
    }

    /// 화면 구성 → 씬 그리기 → 앱 화면 그리기. 다음에 다시 그릴 때까지 기다려도 되는 시간을 돌려줍니다.
    fn frame(&mut self, ui: &mut Ui) -> Duration {
        let now = std::time::Instant::now();
        ui.meter.tick((now - self.last).as_secs_f32());
        self.last = now;
        let input = self.egui.take_egui_input(&self.window);
        let context = self.egui.egui_ctx().clone();
        let mut output = context.run_ui(input, |root| ui.show(root));
        self.egui.handle_platform_output(&self.window, output.platform_output);
        ui.draw_scene(&self.gpu, &mut self.painter, context.pixels_per_point());

        let wait = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map_or(Duration::MAX, |v| v.repaint_delay);
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        // 창이 가려져 이번 프레임을 건너뛰더라도 글꼴 같은 텍스처 변경은 반드시 적용해야 합니다.
        for (id, deltas) in &output.textures_delta.set {
            for delta in deltas {
                self.painter.update_texture(device, queue, *id, delta);
            }
        }
        let freed: Vec<_> = output.textures_delta.free.iter().copied().collect();
        output.textures_delta.clear();
        let Some(frame) = self.screen.next(&self.gpu) else {
            freed.iter().for_each(|id| self.painter.free_texture(id));
            return wait;
        };
        let shapes = context.tessellate(output.shapes, output.pixels_per_point);
        let target = egui_wgpu::ScreenDescriptor {
            size_in_pixels: self.screen.size(),
            pixels_per_point: output.pixels_per_point,
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        let extra = self.painter.update_buffers(device, queue, &mut encoder, &shapes, &target);
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("studio"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &frame.view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            self.painter.render(&mut pass, &shapes, &target);
        }
        queue.submit(extra.into_iter().chain([encoder.finish()]));
        self.window.pre_present_notify();
        frame.present(&self.gpu);
        freed.iter().for_each(|id| self.painter.free_texture(id));
        wait
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        match Open::new(event_loop) {
            Ok(open) => self.window = Some(open),
            Err(error) => {
                self.failure = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(open) = &mut self.window else { return };
        match &event {
            WindowEvent::CloseRequested => return event_loop.exit(),
            WindowEvent::Resized(size) => {
                open.screen.resize(&open.gpu, [size.width, size.height]);
            }
            WindowEvent::RedrawRequested => {
                let wait = open.frame(&mut self.ui);
                if wait.is_zero() {
                    open.window.request_redraw();
                    event_loop.set_control_flow(ControlFlow::Wait);
                } else {
                    let until = std::time::Instant::now().checked_add(wait);
                    event_loop
                        .set_control_flow(until.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
                }
                return;
            }
            _ => {}
        }
        if open.egui.on_window_event(&open.window, &event).repaint {
            open.window.request_redraw();
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: winit::event::StartCause) {
        if let (winit::event::StartCause::ResumeTimeReached { .. }, Some(open)) =
            (cause, &self.window)
        {
            open.window.request_redraw();
        }
    }
}
