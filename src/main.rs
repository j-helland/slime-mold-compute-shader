#![warn(clippy::pedantic)]

mod render;
mod sim;
mod timer;
mod ui;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use color_eyre::eyre::Result;
use egui_wgpu::ScreenDescriptor;
use env_logger::Env;
use winit::{
    application::ApplicationHandler,
    event::{KeyEvent, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::Window,
};

use crate::{
    render::{renderer::Renderer, simulation_scene::SimulationScene},
    sim::config::SimulationConfig,
    timer::timed,
    ui::EguiRenderer,
};

fn handle_key_event(event_loop: &ActiveEventLoop, event: &KeyEvent) {
    if let PhysicalKey::Code(code) = event.physical_key {
        match (code, event.state.is_pressed()) {
            (KeyCode::Escape, true) => event_loop.exit(),
            _ => {}
        }
    }
}

pub struct App {
    window: Option<Arc<Window>>,
    scene: Option<SimulationScene>,
    egui_renderer: Option<EguiRenderer>,
    renderer: Option<Renderer>,
    next_frame: Instant,
    frame_time: Duration,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            scene: None,
            egui_renderer: None,
            renderer: None,
            next_frame: Instant::now(),
            frame_time: Duration::from_micros(16_667), // ~60Hz
        }
    }

    fn handle_frame_err(
        event_loop: &ActiveEventLoop,
        renderer: &mut Renderer,
        window: &Window,
        scene: &mut SimulationScene,
        err: wgpu::SurfaceError,
    ) {
        match err {
            wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated => {
                log::warn!("Surface lost or outdated, resuming...");
                let size = window.inner_size();
                renderer.resize(size.width, size.height);
                timed!("scene resumed", scene.resume(renderer));
            }
            wgpu::SurfaceError::OutOfMemory => {
                log::error!("Surface out of memory, shutting down");
                event_loop.exit();
            }
            e => log::error!("Unable to render {e}"),
        }
    }
}

impl ApplicationHandler<()> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let window = timed!(
            "window init",
            Arc::new(
                event_loop
                    .create_window(
                        Window::default_attributes()
                            .with_title("🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠🦠")
                    )
                    .unwrap(),
            )
        );

        let renderer = timed!(
            "renderer init",
            pollster::block_on(Renderer::new(window.clone())).unwrap()
        );
        let egui_renderer = timed!(
            "egui renderer init",
            EguiRenderer::new(renderer.device(), &window, renderer.surface_format())
        );
        self.renderer = Some(renderer);
        self.egui_renderer = Some(egui_renderer);

        let sim_config = SimulationConfig::default();
        self.scene = timed!(
            "sim scene init",
            self.renderer
                .as_ref()
                .map(|r| SimulationScene::new(sim_config, r))
        );

        self.next_frame = Instant::now();
        self.frame_time = Duration::default();
        window.request_redraw();
        self.window = Some(window);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        // TODO(jwh): Lazy init leads to stupid code like this
        let Some(window) = &self.window else {
            log::warn!("scene is None, skipping window event {event:?}");
            return;
        };
        let Some(scene) = &mut self.scene else {
            log::warn!("scene is None, skipping window event {event:?}");
            return;
        };
        let Some(renderer) = &mut self.renderer else {
            log::warn!("renderer is None, skipping window event {event:?}");
            return;
        };
        let Some(egui_renderer) = &mut self.egui_renderer else {
            log::warn!("egui_renderer is None, skipping window event {event:?}");
            return;
        };

        egui_renderer.handle_input(window, &event);

        match event {
            WindowEvent::KeyboardInput { event, .. } => handle_key_event(event_loop, &event),
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => renderer.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                scene.step_simulation(renderer.queue());

                let frame = match renderer.acquire_frame() {
                    Ok(frame) => frame,
                    Err(err) => {
                        Self::handle_frame_err(event_loop, renderer, window, scene, err);
                        return;
                    }
                };
                let mut encoder =
                    renderer
                        .device()
                        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("command buffer"),
                        });

                scene.draw(&frame, &mut encoder);

                // UI pass
                {
                    egui_renderer.begin_frame(window);

                    egui::Window::new("Hello").show(egui_renderer.context(), |ui| {
                        ui.label("Label");
                    });

                    let size = window.inner_size();
                    egui_renderer
                        .end_frame_and_draw(
                            renderer.device(),
                            renderer.queue(),
                            &mut encoder,
                            window,
                            frame.view(),
                            &ScreenDescriptor {
                                size_in_pixels: [size.width, size.height],
                                pixels_per_point: window.scale_factor() as f32,
                            },
                        )
                        .expect("Failed to end egui frame");
                }

                // finalize the frame
                renderer.submit(frame, [encoder.finish()]);
                self.next_frame += self.frame_time;
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next_frame {
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            // Next frame should be in the future
            if self.next_frame <= now {
                self.next_frame = now + self.frame_time;
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }
}

fn main() -> Result<()> {
    color_eyre::install()?;
    env_logger::init_from_env(Env::default().default_filter_or("info"));

    let event_loop = EventLoop::with_user_event().build()?;
    let mut app = App::new();
    event_loop.run_app(&mut app)?;

    Ok(())
}
