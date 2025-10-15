use crate::render::gpu_resources::SimulationBindGroups;

pub struct SimulationPipelines {
    compute_sim: wgpu::ComputePipeline,
    compute_diffuse: wgpu::ComputePipeline,
    render: wgpu::RenderPipeline,
}

impl SimulationPipelines {
    pub fn new(
        device: &wgpu::Device,
        bind_groups: &SimulationBindGroups,
        surface_format: wgpu::TextureFormat,
    ) -> Self {
        let sim_shader = device.create_shader_module(wgpu::include_wgsl!("../sim/sim.wgsl"));
        let diffuse_shader =
            device.create_shader_module(wgpu::include_wgsl!("../sim/diffuse.wgsl"));
        let render_shader =
            device.create_shader_module(wgpu::include_wgsl!("../render/paint.wgsl"));

        let compute_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("compute pipeline layout"),
                bind_group_layouts: &[bind_groups.compute_layout()],
                push_constant_ranges: &[],
            });
        let compute_sim = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("compute sim pipeline"),
            layout: Some(&compute_pipeline_layout),
            module: &sim_shader,
            entry_point: None,
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        let compute_diffuse = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("compute diffuse pipeline"),
            layout: Some(&compute_pipeline_layout),
            module: &diffuse_shader,
            entry_point: None,
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });

        let render_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("render pipeline layout"),
                bind_group_layouts: &[bind_groups.render_layout()],
                push_constant_ranges: &[],
            });
        let render = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("render pipeline"),
            layout: Some(&render_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &render_shader,
                entry_point: None,
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &render_shader,
                entry_point: None,
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::all(),
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        Self {
            compute_sim,
            compute_diffuse,
            render,
        }
    }

    pub fn compute_sim(&self) -> &wgpu::ComputePipeline {
        &self.compute_sim
    }

    pub fn compute_diffuse(&self) -> &wgpu::ComputePipeline {
        &self.compute_diffuse
    }

    pub fn render(&self) -> &wgpu::RenderPipeline {
        &self.render
    }
}
