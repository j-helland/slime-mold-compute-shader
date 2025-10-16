use color_eyre::{Result, eyre::eyre};
use egui::vec2;
use egui::{Area, DragValue, Frame, Id, Order, RichText, Slider, Ui};
use egui_wgpu::ScreenDescriptor;
use egui_winit::State;
use winit::{
    event::{MouseButton, WindowEvent},
    window::Window,
};

use crate::render::renderer::{RenderFrame, Renderer};

#[derive(Debug)]
pub struct UiSettings {
    is_visible: bool,

    pub sensor_distance: f32,
    pub sensor_angle_pi_divisor: f32,

    pub trail_deposition: f32,
    pub trail_diffusion: f32,
    pub trail_decay: f32,

    pub particle_step_size: f32,
    pub particle_angular_velocity: f32,
    pub particle_base_speed: f32,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            is_visible: false,
            sensor_distance: 1e-2,
            sensor_angle_pi_divisor: 3.0,
            trail_deposition: 0.18,
            trail_diffusion: 0.58,
            trail_decay: 0.2,
            particle_step_size: 0.1,
            particle_angular_velocity: 1.0,
            particle_base_speed: 1.0,
        }
    }
}

pub struct UiState {
    egui_renderer: EguiRenderer,

    pub settings: UiSettings,
}

impl UiState {
    pub fn new(egui_renderer: EguiRenderer) -> Self {
        Self {
            egui_renderer,
            settings: UiSettings::default(),
        }
    }

    pub fn toggle_active(&mut self) {
        self.settings.is_visible ^= true;
    }

    pub fn is_pointer_over_ui(&self) -> bool {
        self.egui_renderer.context().is_pointer_over_area()
    }

    pub fn handle_input(&mut self, window: &Window, event: &WindowEvent) {
        // Close the UI panel if user clicks off.
        if let WindowEvent::MouseInput {
            device_id: _,
            state,
            button,
        } = event
            && let (MouseButton::Left, true) = (button, state.is_pressed())
            && !self.egui_renderer.context().is_pointer_over_area()
        {
            self.settings.is_visible = false;
        }

        self.egui_renderer.handle_input(window, event);
    }

    pub fn draw(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        window: &Window,
        frame: &RenderFrame,
        renderer: &Renderer,
    ) -> Result<()> {
        if !self.settings.is_visible {
            return Ok(());
        }

        self.egui_renderer.begin_frame(window);

        let ctx = self.egui_renderer.context();
        Area::new(Id::new("slime-controls"))
            .default_pos(egui::pos2(28.0, 32.0))
            .order(Order::Foreground)
            .movable(true)
            .show(ctx, |area_ui| {
                Frame::window(area_ui.style()).show(area_ui, |ui| {
                    ui.set_min_width(220.0);
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);

                    let section = |ui: &mut Ui, title: &str| {
                        ui.add_space(4.0);
                        ui.label(RichText::new(title).strong());
                    };

                    section(ui, "Sensors");
                    slider_row(
                        ui,
                        "Distance",
                        &mut self.settings.sensor_distance,
                        0.0,
                        1.0,
                        1e-4,
                    );
                    slider_row(
                        ui,
                        "Angle (pi / x)",
                        &mut self.settings.sensor_angle_pi_divisor,
                        0.5,
                        100.0,
                        1e-1,
                    );

                    section(ui, "Trail");
                    slider_row(
                        ui,
                        "Deposition",
                        &mut self.settings.trail_deposition,
                        0.0,
                        10.0,
                        1e-1,
                    );
                    slider_row(
                        ui,
                        "Diffusion",
                        &mut self.settings.trail_diffusion,
                        0.0,
                        10.0,
                        1e-1,
                    );
                    slider_row(ui, "Decay", &mut self.settings.trail_decay, 0.0, 1.0, 1e-1);

                    section(ui, "Particles");
                    slider_row(
                        ui,
                        "Step Size",
                        &mut self.settings.particle_step_size,
                        0.0,
                        2.0,
                        1e-1,
                    );
                    slider_row(
                        ui,
                        "Angular Vel.",
                        &mut self.settings.particle_angular_velocity,
                        0.0,
                        2.0,
                        1e-1,
                    );
                    slider_row(
                        ui,
                        "Base Speed",
                        &mut self.settings.particle_base_speed,
                        0.0,
                        2.0,
                        1e-1,
                    );
                });
            });

        self.egui_renderer.end_frame_and_draw(
            renderer.device(),
            renderer.queue(),
            encoder,
            window,
            frame.view(),
        )
    }
}

fn slider_row(ui: &mut Ui, label: &str, value: &mut f32, min: f32, max: f32, speed: f32) {
    ui.horizontal(|ui| {
        let slider = Slider::new(value, min..=max)
            .show_value(false)
            .drag_value_speed(f64::from(speed));
        ui.add_sized([120.0, 0.0], slider);

        ui.add_space(6.0);
        ui.add(
            DragValue::new(value)
                .range(f64::from(min)..=f64::from(max))
                .speed(f64::from(speed)),
        );

        ui.add_space(6.0);
        ui.label(label);
    });
}

pub struct EguiRenderer {
    state: State,
    renderer: egui_wgpu::Renderer,
    frame_started: bool,
}

impl EguiRenderer {
    pub fn new(
        device: &wgpu::Device,
        window: &Window,
        output_color_format: wgpu::TextureFormat,
    ) -> Self {
        #[allow(clippy::cast_possible_truncation)]
        let scale = window.scale_factor() as f32;
        let state = egui_winit::State::new(
            egui::Context::default(),
            egui::viewport::ViewportId::ROOT,
            window,
            Some(scale),
            None,
            Some(2 * 1024),
        );
        let renderer = egui_wgpu::Renderer::new(
            device,
            output_color_format,
            egui_wgpu::RendererOptions::default(),
        );
        Self {
            state,
            renderer,
            frame_started: false,
        }
    }

    pub fn context(&self) -> &egui::Context {
        self.state.egui_ctx()
    }

    pub fn handle_input(&mut self, window: &Window, event: &WindowEvent) {
        let _ = self.state.on_window_event(window, event);
    }

    pub fn begin_frame(&mut self, window: &Window) {
        let raw_input = self.state.take_egui_input(window);
        self.state.egui_ctx().begin_pass(raw_input);
        self.frame_started = true;
    }

    pub fn end_frame_and_draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        window: &Window,
        window_surface_view: &wgpu::TextureView,
    ) -> Result<()> {
        if !self.frame_started {
            return Err(eyre!(
                "begin_frame must be called before end_frame_and_draw"
            ));
        }

        #[allow(clippy::cast_possible_truncation)]
        let scale = window.scale_factor() as f32;
        let window_size = window.inner_size();
        let screen_descriptor = &ScreenDescriptor {
            size_in_pixels: [window_size.width, window_size.height],
            pixels_per_point: scale,
        };

        self.context()
            .set_pixels_per_point(screen_descriptor.pixels_per_point);

        let full_output = self.state.egui_ctx().end_pass();
        self.state
            .handle_platform_output(window, full_output.platform_output);

        let tris = self
            .state
            .egui_ctx()
            .tessellate(full_output.shapes, self.state.egui_ctx().pixels_per_point());
        for (id, image_delta) in &full_output.textures_delta.set {
            self.renderer
                .update_texture(device, queue, *id, image_delta);
        }
        self.renderer
            .update_buffers(device, queue, encoder, &tris, screen_descriptor);
        let rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: window_surface_view,
                resolve_target: None,
                ops: egui_wgpu::wgpu::Operations {
                    load: egui_wgpu::wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            label: Some("egui main render pass"),
            occlusion_query_set: None,
        });

        self.renderer
            .render(&mut rpass.forget_lifetime(), &tris, screen_descriptor);
        for x in &full_output.textures_delta.free {
            self.renderer.free_texture(x);
        }

        self.frame_started = false;

        Ok(())
    }
}
