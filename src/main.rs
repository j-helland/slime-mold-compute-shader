#![warn(clippy::pedantic)]

mod gpu_resources;
mod pipeline;
mod renderer;
mod sim;
mod timer;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use color_eyre::eyre::Result;
use winit::{
    application::ApplicationHandler,
    event::{KeyEvent, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::Window,
};

use crate::{
    gpu_resources::{GpuFragUniforms, SimTextures, SimulationBindGroups, SimulationBuffers},
    pipeline::SimulationPipelines,
    renderer::Renderer,
    sim::{SimulationConfig, SimulationState},
    timer::timed,
};

struct State {
    sim: SimulationState,
    buffers: SimulationBuffers,
    bind_groups: SimulationBindGroups,
    pipelines: SimulationPipelines,
    textures: SimTextures,
    last_frame: Instant,
    time_accum: Duration,
}

impl State {
    fn new(renderer: &Renderer) -> Self {
        let device = renderer.device();

        let sim = SimulationState::new(SimulationConfig::default());
        let initial_uniforms = sim.gpu_uniforms();

        let buffers = SimulationBuffers::new(device, &sim.particles, &initial_uniforms);
        let textures = SimTextures::new(device, sim.config.texture);
        textures.clear(renderer.queue());
        let bind_groups = SimulationBindGroups::new(device, &buffers, &textures);
        let initial_frag_uniforms = GpuFragUniforms {
            time_sec: 0.0,
            _pad: [0.0; 3],
        };
        renderer.queue().write_buffer(
            bind_groups.frag_uniforms(),
            0,
            bytemuck::bytes_of(&initial_frag_uniforms),
        );
        let pipelines = SimulationPipelines::new(device, &bind_groups, renderer.surface_format());

        Self {
            sim,
            buffers,
            bind_groups,
            pipelines,
            textures,
            last_frame: Instant::now(),
            time_accum: Duration::default(),
        }
    }

    fn update(&mut self, queue: &wgpu::Queue) {
        let now = Instant::now();
        let dt = now - self.last_frame;
        self.last_frame = now;
        self.time_accum += dt;

        let uniforms = self.sim.gpu_uniforms_with_dt(dt.as_secs_f32());
        //let uniforms = self
        //    .sim
        //    .gpu_uniforms_with_dt(self.time_accum.as_secs_f32() * 1e-1);
        queue.write_buffer(self.buffers.params(), 0, bytemuck::bytes_of(&uniforms));

        self.textures.clear_particle_map(queue);

        let frag_uniforms = GpuFragUniforms {
            time_sec: self.time_accum.as_secs_f32(),
            _pad: [0.0; 3],
        };
        queue.write_buffer(
            self.bind_groups.frag_uniforms(),
            0,
            bytemuck::bytes_of(&frag_uniforms),
        );
    }

    fn rotate_trail_targets(&mut self) {
        self.textures.swap_trails();
        let active = self.textures.active_trail_index();
        self.bind_groups.set_trail_render_index(active);
        self.bind_groups.swap_compute();
    }
}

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
    state: Option<State>,
    renderer: Option<Renderer>,
    next_frame: Instant,
    frame_time: Duration,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            state: None,
            renderer: None,
            next_frame: Instant::now(),
            frame_time: Duration::from_micros(16_667), // ~60Hz
        }
    }
}

impl ApplicationHandler<State> for App {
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

        self.renderer = timed!(
            "renderer init",
            Some(pollster::block_on(Renderer::new(window.clone())).unwrap())
        );
        self.state = timed!("sim state init", self.renderer.as_ref().map(State::new));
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
        let Some(window) = &self.window else { return };
        let Some(state) = &mut self.state else {
            return;
        };
        let Some(renderer) = &mut self.renderer else {
            return;
        };

        match event {
            WindowEvent::KeyboardInput { event, .. } => handle_key_event(event_loop, &event),
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => renderer.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                state.update(renderer.queue());
                match renderer.acquire_frame() {
                    Ok(frame) => {
                        let mut encoder = renderer.device().create_command_encoder(
                            &wgpu::CommandEncoderDescriptor {
                                label: Some("frame encoder"),
                            },
                        );

                        {
                            let mut cpass =
                                encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                                    label: Some("particle integrate pass"),
                                    timestamp_writes: None,
                                });
                            cpass.set_pipeline(state.pipelines.compute_sim());
                            cpass.set_bind_group(0, state.bind_groups.compute(), &[]);
                            let wg = 256u32;
                            let particle_count = state.sim.particles.len() as u32;
                            let dispatch = particle_count.div_ceil(wg);
                            cpass.dispatch_workgroups(dispatch, 1, 1);
                        }

                        {
                            let mut cpass =
                                encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                                    label: Some("trail diffuse pass"),
                                    timestamp_writes: None,
                                });
                            cpass.set_pipeline(state.pipelines.compute_diffuse());
                            cpass.set_bind_group(0, state.bind_groups.compute(), &[]);
                            let wg = 256u32;
                            let tex = state.textures.size();
                            let texels = tex.width.max(1).saturating_mul(tex.height.max(1));
                            let dispatch = texels.div_ceil(wg);
                            cpass.dispatch_workgroups(dispatch, 1, 1);
                        }

                        state.rotate_trail_targets();

                        {
                            let mut rpass =
                                encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                    label: Some("render pass"),
                                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                        view: frame.view(),
                                        resolve_target: None,
                                        ops: wgpu::Operations {
                                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                                r: 0.03,
                                                g: 0.03,
                                                b: 0.05,
                                                a: 1.0,
                                            }),
                                            store: wgpu::StoreOp::Store,
                                        },
                                        depth_slice: None,
                                    })],
                                    depth_stencil_attachment: None,
                                    timestamp_writes: None,
                                    occlusion_query_set: None,
                                });
                            rpass.set_pipeline(state.pipelines.render());
                            rpass.set_bind_group(0, state.bind_groups.render(), &[]);
                            rpass.draw(0..3, 0..1);
                        }

                        let command_buffer = encoder.finish();
                        renderer.submit(frame, [command_buffer]);
                    }
                    Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                        let size = window.inner_size();
                        renderer.resize(size.width, size.height);
                    }
                    Err(wgpu::SurfaceError::OutOfMemory) => {
                        log::error!("Surface out of memory, shutting down");
                        event_loop.exit();
                    }
                    Err(e) => {
                        log::error!("Unable to render {e}");
                    }
                }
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
    env_logger::init();

    let event_loop = EventLoop::with_user_event().build()?;
    let mut app = App::new();
    event_loop.run_app(&mut app)?;

    Ok(())
}
