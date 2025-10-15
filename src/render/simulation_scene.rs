use std::time::{Duration, Instant};

use crate::{
    render::{
        gpu_resources::{GpuFragUniforms, SimTextures, SimulationBindGroups, SimulationBuffers},
        pipeline::SimulationPipelines,
        renderer::Renderer,
    },
    sim::config::{SimulationConfig, SimulationState},
};

pub struct SimulationScene {
    sim: SimulationState,
    buffers: SimulationBuffers,
    bind_groups: SimulationBindGroups,
    pipelines: SimulationPipelines,
    textures: SimTextures,
    last_frame: Instant,
    time_accum: Duration,
}

impl SimulationScene {
    pub fn new(config: SimulationConfig, renderer: &Renderer) -> Self {
        let device = renderer.device();
        let queue = renderer.queue();

        let time = Duration::default();
        let sim = SimulationState::new(config);
        let initial_uniforms = sim.to_gpu_uniforms(time);

        let buffers = SimulationBuffers::new(device, &sim.particles, &initial_uniforms);
        let textures = SimTextures::new(device, sim.config.texture);
        textures.clear(queue);
        let bind_groups = SimulationBindGroups::new(device, &buffers, &textures);
        let initial_frag_uniforms = GpuFragUniforms {
            time_sec: time.as_secs_f32(),
            _pad_align_16: Default::default(),
        };
        queue.write_buffer(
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

    /// Resume the simulation, keeping the underlying GPU buffers to avoid losing simulation state.
    pub fn resume(&mut self, renderer: &Renderer) {
        let device = renderer.device();
        let queue = renderer.queue();

        self.textures = SimTextures::new(device, self.sim.config.texture);
        self.textures.clear(queue);

        self.bind_groups = SimulationBindGroups::new(device, &self.buffers, &self.textures);
        let frag_uniforms = GpuFragUniforms {
            time_sec: self.time_accum.as_secs_f32(),
            _pad_align_16: Default::default(),
        };
        queue.write_buffer(
            self.bind_groups.frag_uniforms(),
            0,
            bytemuck::bytes_of(&frag_uniforms),
        );

        self.pipelines =
            SimulationPipelines::new(device, &self.bind_groups, renderer.surface_format());
    }

    pub fn step_simulation(&mut self, queue: &wgpu::Queue) {
        let now = Instant::now();
        let dt = now - self.last_frame;
        self.last_frame = now;
        self.time_accum += dt;

        let mut uniforms = self.sim.to_gpu_uniforms(self.time_accum);
        uniforms.dt = dt.as_secs_f32();

        // Uncomment below to make the simulation go crazy!
        //uniforms.dt = self.time_accum.as_secs_f32();

        queue.write_buffer(self.buffers.params(), 0, bytemuck::bytes_of(&uniforms));

        self.textures.clear_particle_map(queue);

        let frag_uniforms = GpuFragUniforms {
            time_sec: self.time_accum.as_secs_f32(),
            _pad_align_16: [0.0; 3],
        };
        queue.write_buffer(
            self.bind_groups.frag_uniforms(),
            0,
            bytemuck::bytes_of(&frag_uniforms),
        );
    }

    pub fn draw(&mut self, renderer: &mut Renderer) -> Result<(), wgpu::SurfaceError> {
        let frame = renderer.acquire_frame()?;
        let mut encoder =
            renderer
                .device()
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("frame encoder"),
                });

        self.encode_simulation_pass(&mut encoder);
        self.encode_diffuse_pass(&mut encoder);

        self.rotate_trail_targets();

        self.encode_render_pass(&mut encoder, frame.view());

        let command_buffer = encoder.finish();
        renderer.submit(frame, [command_buffer]);

        Ok(())
    }

    fn encode_simulation_pass(&self, encoder: &mut wgpu::CommandEncoder) {
        let mut cpass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("particle integrate pass"),
            timestamp_writes: None,
        });
        cpass.set_pipeline(self.pipelines.compute_sim());
        cpass.set_bind_group(0, self.bind_groups.compute(), &[]);
        let wg = 256u32;
        let particle_count = self.sim.config.parameters.num_particles;
        let dispatch = particle_count.div_ceil(wg);
        cpass.dispatch_workgroups(dispatch, 1, 1);
    }

    fn encode_diffuse_pass(&self, encoder: &mut wgpu::CommandEncoder) {
        let mut cpass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("trail diffuse pass"),
            timestamp_writes: None,
        });
        cpass.set_pipeline(self.pipelines.compute_diffuse());
        cpass.set_bind_group(0, self.bind_groups.compute(), &[]);
        let wg = 256u32;
        let tex = self.textures.size();
        let texels = tex.width.max(1).saturating_mul(tex.height.max(1));
        let dispatch = texels.div_ceil(wg);
        cpass.dispatch_workgroups(dispatch, 1, 1);
    }

    fn encode_render_pass(&mut self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
        let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("render pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::default()),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        rpass.set_pipeline(self.pipelines.render());
        rpass.set_bind_group(0, self.bind_groups.render(), &[]);

        // Request 3 vertices to issue vertex indices 0, 1, and 2.
        // We use these to index a hard-coded triangle in the shader
        // that spans the entire screen.
        rpass.draw(0..3, 0..1);
    }

    fn rotate_trail_targets(&mut self) {
        self.textures.swap_trails();
        let active = self.textures.active_trail_index();
        self.bind_groups.set_trail_render_index(active);
        self.bind_groups.swap_compute();
    }
}
