use std::time::Duration;

use wgpu::util::DeviceExt;

use crate::sim::{
    config::{AttractorState, SimulationParameters, TextureSize},
    particle::Particle,
};

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuSimUniforms {
    pub time_sec: f32,
    pub dt: f32,
    pub sensor_distance: f32,
    pub sensor_angle: f32,
    pub step_size: f32,
    pub angular_velocity: f32,
    pub base_speed: f32,
    pub deposition: f32,
    pub diffusion: f32,
    pub decay: f32,
    pub texture_width: u32,
    pub texture_height: u32,
    pub num_particles: u32,

    // There must be a better way...
    _pad_align_16: [f32; 3],

    pub attractor: [f32; 4],
}

impl GpuSimUniforms {
    pub fn from(
        time: Duration,
        params: &SimulationParameters,
        attractor: &AttractorState,
        texture: TextureSize,
    ) -> Self {
        Self {
            time_sec: time.as_secs_f32(),
            dt: params.dt,
            sensor_distance: params.sensor.distance,
            sensor_angle: params.sensor.angle.0,
            step_size: params.particle.step_size,
            angular_velocity: params.particle.angular_velocity,
            base_speed: params.particle.base_speed,
            deposition: params.trail.deposition,
            diffusion: params.trail.diffusion,
            decay: params.trail.decay,
            texture_width: texture.width,
            texture_height: texture.height,
            num_particles: params.num_particles,
            _pad_align_16: Default::default(),
            attractor: attractor.to_gpu_uniforms(),
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuFragUniforms {
    pub time_sec: f32,
    pub height_scale: f32,
    pub ambient_intensity: f32,
    pub diffuse_intensity: f32,
    pub specular_intensity: f32,
    pub specular_power: f32,
    pub normal_blur_radius: f32,
    pub _pad_align_16: [f32; 1],
    pub light_dir: [f32; 4],
}

impl Default for GpuFragUniforms {
    fn default() -> Self {
        Self {
            time_sec: 0.0,
            height_scale: 35.0,
            ambient_intensity: 0.35,
            diffuse_intensity: 1.85,
            specular_intensity: 1.15,
            specular_power: 32.0,
            normal_blur_radius: 3.0,
            _pad_align_16: [0.0; 1],
            light_dir: [0.3, 0.8, 0.5, 0.0],
        }
    }
}

pub struct SimTextures {
    size: TextureSize,
    particle_texture: wgpu::Texture,
    particle_view: wgpu::TextureView,
    particle_sample_view: wgpu::TextureView,
    trail_layers: [TrailLayer; 2],
    active_read_index: usize,
}

struct TrailLayer {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl TrailLayer {
    fn new(
        device: &wgpu::Device,
        label: &str,
        size: TextureSize,
        format: wgpu::TextureFormat,
    ) -> Self {
        let (texture, view) = create_storage_texture(device, label, size, format);
        Self { texture, view }
    }

    fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }
}

impl SimTextures {
    const PARTICLE_MAP_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
    const TRAIL_MAP_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

    pub fn new(device: &wgpu::Device, size: TextureSize) -> Self {
        let (particle_texture, particle_view) = create_storage_texture(
            device,
            "particle occupancy map",
            size,
            Self::PARTICLE_MAP_FORMAT,
        );
        let particle_sample_view =
            particle_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let trail_layers = [
            TrailLayer::new(device, "trail map A", size, Self::TRAIL_MAP_FORMAT),
            TrailLayer::new(device, "trail map B", size, Self::TRAIL_MAP_FORMAT),
        ];

        Self {
            size,
            particle_texture,
            particle_view,
            particle_sample_view,
            trail_layers,
            active_read_index: 0,
        }
    }

    pub fn particle_view(&self) -> &wgpu::TextureView {
        &self.particle_view
    }

    pub fn particle_sample_view(&self) -> &wgpu::TextureView {
        &self.particle_sample_view
    }

    pub fn trail_views_pair(&self) -> [&wgpu::TextureView; 2] {
        [self.trail_layers[0].view(), self.trail_layers[1].view()]
    }

    pub fn size(&self) -> TextureSize {
        self.size
    }

    pub fn clear(&self, queue: &wgpu::Queue) {
        let size = self.size;
        let extent = wgpu::Extent3d {
            width: size.width.max(1),
            height: size.height.max(1),
            depth_or_array_layers: 1,
        };

        write_zero_texture(queue, self.particle_texture(), extent);
        write_zero_texture(queue, self.trail_layers[0].texture(), extent);
        write_zero_texture(queue, self.trail_layers[1].texture(), extent);
    }

    pub fn clear_particle_map(&self, queue: &wgpu::Queue) {
        let size = self.size;
        let extent = wgpu::Extent3d {
            width: size.width.max(1),
            height: size.height.max(1),
            depth_or_array_layers: 1,
        };

        write_zero_texture(queue, self.particle_texture(), extent);
    }

    fn particle_texture(&self) -> &wgpu::Texture {
        &self.particle_texture
    }

    pub fn swap_trails(&mut self) {
        self.active_read_index = 1 - self.active_read_index;
    }

    pub fn active_trail_index(&self) -> usize {
        self.active_read_index
    }
}

fn create_storage_texture(
    device: &wgpu::Device,
    label: &str,
    size: TextureSize,
    format: wgpu::TextureFormat,
) -> (wgpu::Texture, wgpu::TextureView) {
    let extent = wgpu::Extent3d {
        width: size.width.max(1),
        height: size.height.max(1),
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::STORAGE_BINDING
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[format],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn write_zero_texture(queue: &wgpu::Queue, texture: &wgpu::Texture, extent: wgpu::Extent3d) {
    let bytes_per_pixel = 4u32;
    let bytes_per_row = extent.width.max(1) * bytes_per_pixel;
    let rows = extent.height.max(1);
    let total_size = bytes_per_row as usize * rows as usize;
    let zero_data = vec![0u8; total_size];

    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &zero_data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(bytes_per_row),
            rows_per_image: Some(rows),
        },
        extent,
    );
}

fn create_render_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    particle_view: &wgpu::TextureView,
    trail_view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    frag_uniforms: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("render bind group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(particle_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(trail_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: frag_uniforms.as_entire_binding(),
            },
        ],
    })
}

fn create_compute_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("compute bind group layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::ReadWrite,
                    format: SimTextures::PARTICLE_MAP_FORMAT,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::ReadOnly,
                    format: SimTextures::TRAIL_MAP_FORMAT,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: SimTextures::TRAIL_MAP_FORMAT,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
                count: None,
            },
        ],
    })
}

fn create_render_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("render bind group layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    })
}

fn create_render_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("particle map sampler"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        mipmap_filter: wgpu::FilterMode::Nearest,
        ..Default::default()
    })
}

fn create_frag_uniform_buffer(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("fragment uniforms"),
        size: std::mem::size_of::<GpuFragUniforms>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn create_render_bind_groups(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    particle_view: &wgpu::TextureView,
    trail_views: [&wgpu::TextureView; 2],
    sampler: &wgpu::Sampler,
    frag_uniforms: &wgpu::Buffer,
) -> [wgpu::BindGroup; 2] {
    trail_views.map(|trail_view| {
        create_render_bind_group(
            device,
            layout,
            particle_view,
            trail_view,
            sampler,
            frag_uniforms,
        )
    })
}

pub struct SimulationBuffers {
    params: wgpu::Buffer,
    positions: wgpu::Buffer,
    headings: wgpu::Buffer,
}

impl SimulationBuffers {
    pub fn new(device: &wgpu::Device, particles: &[Particle], uniforms: &GpuSimUniforms) -> Self {
        let positions_data: Vec<[f32; 2]> = particles.iter().map(|p| p.position).collect();
        let positions = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("particle positions"),
            contents: bytemuck::cast_slice(&positions_data),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });

        let headings_data: Vec<f32> = particles.iter().map(|p| p.heading).collect();
        let headings = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("particle headings"),
            contents: bytemuck::cast_slice(&headings_data),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });

        let params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("simulation params"),
            contents: bytemuck::bytes_of(uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        Self {
            params,
            positions,
            headings,
        }
    }

    pub fn params(&self) -> &wgpu::Buffer {
        &self.params
    }

    pub fn positions(&self) -> &wgpu::Buffer {
        &self.positions
    }

    pub fn headings(&self) -> &wgpu::Buffer {
        &self.headings
    }
}

pub struct SimulationBindGroups {
    compute_layout: wgpu::BindGroupLayout,
    render_layout: wgpu::BindGroupLayout,
    compute_ping: wgpu::BindGroup,
    compute_pong: wgpu::BindGroup,
    current_compute: ComputePhase,
    render_bind_groups: [wgpu::BindGroup; 2],
    render_current: usize,
    frag_uniforms: wgpu::Buffer,
}

#[derive(Copy, Clone)]
enum ComputePhase {
    Ping,
    Pong,
}

impl SimulationBindGroups {
    pub fn new(device: &wgpu::Device, buffers: &SimulationBuffers, textures: &SimTextures) -> Self {
        let compute_layout = create_compute_bind_group_layout(device);
        let render_layout = create_render_bind_group_layout(device);

        let [trail_a, trail_b] = textures.trail_views_pair();

        let compute_ab_bg = create_compute_bind_group(
            device,
            &compute_layout,
            buffers,
            textures.particle_view(),
            trail_a,
            trail_b,
        );
        let compute_ba_bg = create_compute_bind_group(
            device,
            &compute_layout,
            buffers,
            textures.particle_view(),
            trail_b,
            trail_a,
        );

        let render_sampler = create_render_sampler(device);
        let frag_uniforms = create_frag_uniform_buffer(device);
        let render_bind_groups = create_render_bind_groups(
            device,
            &render_layout,
            textures.particle_sample_view(),
            textures.trail_views_pair(),
            &render_sampler,
            &frag_uniforms,
        );

        let render_current = textures.active_trail_index();

        Self {
            compute_layout,
            render_layout,
            compute_ping: compute_ab_bg,
            compute_pong: compute_ba_bg,
            current_compute: ComputePhase::Ping,
            render_bind_groups,
            render_current,
            frag_uniforms,
        }
    }

    pub fn compute(&self) -> &wgpu::BindGroup {
        match self.current_compute {
            ComputePhase::Ping => &self.compute_ping,
            ComputePhase::Pong => &self.compute_pong,
        }
    }

    pub fn swap_compute(&mut self) {
        self.current_compute = match self.current_compute {
            ComputePhase::Ping => ComputePhase::Pong,
            ComputePhase::Pong => ComputePhase::Ping,
        };
    }

    pub fn compute_layout(&self) -> &wgpu::BindGroupLayout {
        &self.compute_layout
    }

    pub fn render(&self) -> &wgpu::BindGroup {
        &self.render_bind_groups[self.render_current]
    }

    pub fn render_layout(&self) -> &wgpu::BindGroupLayout {
        &self.render_layout
    }

    pub fn set_trail_render_index(&mut self, index: usize) {
        debug_assert!(index < self.render_bind_groups.len());
        self.render_current = index;
    }

    pub fn frag_uniforms(&self) -> &wgpu::Buffer {
        &self.frag_uniforms
    }
}

fn create_compute_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffers: &SimulationBuffers,
    particle_view: &wgpu::TextureView,
    trail_read: &wgpu::TextureView,
    trail_write: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("compute bind group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: buffers.params().as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: buffers.positions().as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: buffers.headings().as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(particle_view),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(trail_read),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(trail_write),
            },
        ],
    })
}
