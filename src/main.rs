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
use env_logger::Env;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalPosition,
    event::{KeyEvent, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::Window,
};

use crate::{
    render::{renderer::Renderer, simulation_scene::SimulationScene},
    sim::config::SimulationConfig,
    timer::timed,
    ui::{EguiRenderer, UiState},
};

pub struct App {
    window: Option<Arc<Window>>,
    scene: Option<SimulationScene>,
    ui_state: Option<UiState>,
    renderer: Option<Renderer>,
    next_frame: Instant,
    frame_time: Duration,
    cursor_position: PhysicalPosition<f64>,
    is_attractor_active: bool,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            scene: None,
            ui_state: None,
            renderer: None,
            next_frame: Instant::now(),
            frame_time: Duration::from_micros(16_667), // ~60Hz
            cursor_position: PhysicalPosition::default(),
            is_attractor_active: false,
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

    fn handle_key_event(&mut self, event_loop: &ActiveEventLoop, event: &KeyEvent) {
        if let PhysicalKey::Code(code) = event.physical_key {
            match (code, event.state.is_pressed()) {
                (KeyCode::Escape, true) => event_loop.exit(),
                (KeyCode::Space, true) => {
                    if let Some(ui) = &mut self.ui_state {
                        ui.toggle_active();
                    }
                }
                _ => {}
            }
        }
    }

    /// Assume window dimensions are positive
    fn cursor_position_to_ndc(window: &Window, position: PhysicalPosition<f64>) -> [f32; 2] {
        let size = window.inner_size();

        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let x = (position.x as f32 / size.width as f32).clamp(0.0, 1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let y = (position.y as f32 / size.height as f32).clamp(0.0, 1.0);

        // NOTE: y sign is flipped
        [x * 2.0 - 1.0, -y * 2.0 + 1.0]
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
        self.ui_state = Some(UiState::new(egui_renderer));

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
        self.cursor_position = PhysicalPosition::default();
        self.is_attractor_active = false;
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
        let Some(ui_state) = &mut self.ui_state else {
            log::warn!("ui_state is None, skipping window event {event:?}");
            return;
        };

        ui_state.handle_input(window, &event);

        match event {
            // User input
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_position = position;
            }
            WindowEvent::CursorLeft { .. } => {
                // Cursor out of window
                self.is_attractor_active = false;
            }
            WindowEvent::MouseInput { state, button, .. } => {
                // Only activate the attractor when the mouse is pressed AND not in a UI panel.
                self.is_attractor_active = (button == MouseButton::Left
                    || button == MouseButton::Right)
                    && state.is_pressed()
                    && !ui_state.is_pointer_over_ui();

                if self.is_attractor_active {
                    scene.set_attractor_mode(match button {
                        MouseButton::Left => sim::config::AttractorMode::Repulse,
                        MouseButton::Right => sim::config::AttractorMode::Attract,
                        _ => unreachable!(),
                    });
                }
            }
            WindowEvent::KeyboardInput { event, .. } => self.handle_key_event(event_loop, &event),

            // Simulation and rendering
            WindowEvent::RedrawRequested => {
                //==================================================
                // Simulate
                //==================================================
                if self.is_attractor_active {
                    let ndc = Self::cursor_position_to_ndc(window, self.cursor_position);
                    scene.set_attractor(ndc);
                } else {
                    scene.disable_attractor();
                }

                scene.sync_ui_settings(&ui_state.settings);
                scene.step_simulation(renderer.queue());

                //==================================================
                // Draw
                //==================================================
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

                // Always do UI last. It should be an overlay.
                ui_state
                    .draw(&mut encoder, window, &frame, renderer)
                    .expect("Failed to draw UI");

                // finalize the frame
                renderer.submit(frame, [encoder.finish()]);
                self.next_frame += self.frame_time;
            }

            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => renderer.resize(size.width, size.height),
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
