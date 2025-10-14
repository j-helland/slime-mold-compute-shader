use std::f32::consts::TAU;

use cgmath::{Rad, Vector2, vec2};
use rand_distr::Distribution;

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Particle {
    pub position: [f32; 2],
    pub heading: f32,
    pub speed: f32,
}

impl Particle {
    pub fn new(position: Vector2<f32>, heading: Rad<f32>, speed: f32) -> Self {
        let position = [position.x, position.y];
        Self {
            position,
            heading: heading.0,
            speed,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TextureSize {
    pub width: u32,
    pub height: u32,
}

impl TextureSize {
    pub fn total_texels(&self) -> u32 {
        self.width.saturating_mul(self.height)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SensorParams {
    pub distance: f32,
    pub angle: Rad<f32>,
    pub spread: f32,
}

impl Default for SensorParams {
    fn default() -> Self {
        Self {
            //distance: 0.005,
            distance: 0.01,
            angle: Rad(std::f32::consts::PI / 3.0),
            spread: 0.65,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TrailParams {
    pub deposition: f32,
    pub diffusion: f32,
    pub decay: f32,
}

impl Default for TrailParams {
    fn default() -> Self {
        Self {
            deposition: 0.18,
            diffusion: 0.58,
            decay: 0.2,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ParticleParams {
    pub step_size: f32,
    pub angular_velocity: f32,
    pub base_speed: f32,
}

impl Default for ParticleParams {
    fn default() -> Self {
        Self {
            step_size: 0.1,
            angular_velocity: 1.0,
            base_speed: 1.0,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuSimUniforms {
    pub dt: f32,
    pub sensor_distance: f32,
    pub sensor_angle: f32,
    pub sensor_spread: f32,
    pub step_size: f32,
    pub angular_velocity: f32,
    pub base_speed: f32,
    pub deposition: f32,
    pub diffusion: f32,
    pub decay: f32,
    pub texture_width: u32,
    pub texture_height: u32,
    pub num_particles: u32,
    pub pad0: u32,
    pub pad1: [u32; 2],
}

impl GpuSimUniforms {
    pub fn from(params: &SimulationParameters, texture: TextureSize) -> Self {
        Self {
            dt: params.dt,
            sensor_distance: params.sensor.distance,
            sensor_angle: params.sensor.angle.0,
            sensor_spread: params.sensor.spread,
            step_size: params.particle.step_size,
            angular_velocity: params.particle.angular_velocity,
            base_speed: params.particle.base_speed,
            deposition: params.trail.deposition,
            diffusion: params.trail.diffusion,
            decay: params.trail.decay,
            texture_width: texture.width,
            texture_height: texture.height,
            num_particles: params.num_particles,
            pad0: 0,
            pad1: [0, 0],
        }
    }
}

#[derive(Debug, Clone)]
pub struct SimulationParameters {
    pub num_particles: u32,
    pub dt: f32,
    pub sensor: SensorParams,
    pub particle: ParticleParams,
    pub trail: TrailParams,
}

impl Default for SimulationParameters {
    fn default() -> Self {
        Self {
            num_particles: 1_000_000,
            dt: 1.0 / 60.0,
            sensor: SensorParams::default(),
            particle: ParticleParams::default(),
            trail: TrailParams::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SimulationConfig {
    pub parameters: SimulationParameters,
    pub texture: TextureSize,
    pub spawn: ParticleSpawner,
}

impl Default for SimulationConfig {
    fn default() -> Self {
        Self {
            parameters: SimulationParameters::default(),
            texture: TextureSize {
                width: 4096,
                height: 2048,
            },
            spawn: ParticleSpawner::Disc {
                radius: 0.1,
                angular_offset: Rad(0.0),
            },
        }
    }
}

#[derive(Debug, Clone)]
pub enum ParticleSpawner {
    Disc {
        radius: f32,
        angular_offset: Rad<f32>,
    },
    Line {
        start: Vector2<f32>,
        end: Vector2<f32>,
    },
    Custom(fn(u32) -> Vec<Particle>),
}

impl ParticleSpawner {
    pub fn spawn(&self, num_particles: u32) -> Vec<Particle> {
        match self {
            Self::Disc {
                radius,
                angular_offset,
            } => spawn_disc(num_particles, *radius, *angular_offset),
            Self::Line { start, end } => spawn_line(num_particles, *start, *end),
            Self::Custom(fun) => fun(num_particles),
        }
    }
}

fn spawn_disc(num_particles: u32, radius: f32, angular_offset: Rad<f32>) -> Vec<Particle> {
    let mut particles = Vec::with_capacity(num_particles as usize);
    if num_particles == 0 {
        return particles;
    }

    let mut rng = rand::rng();

    let angular_step = TAU / num_particles as f32;
    for i in 0..num_particles {
        let angle = angular_offset.0 + angular_step * i as f32;
        let noise: f32 = rand_distr::StandardNormal.sample(&mut rng);
        let heading = Rad(angle + angular_step * 0.5 + 0.5 * noise);
        let position = vec2(angle.cos(), angle.sin()) * radius;
        particles.push(Particle::new(position, heading, 1.0));
    }
    particles
}

fn spawn_line(num_particles: u32, start: Vector2<f32>, end: Vector2<f32>) -> Vec<Particle> {
    if num_particles == 0 {
        return Vec::new();
    }

    let direction = end - start;
    let heading = Rad(direction.y.atan2(direction.x));
    (0..num_particles)
        .map(|i| {
            let t = i as f32 / (num_particles.saturating_sub(1).max(1) as f32);
            let position = start + direction * t;
            Particle::new(position, heading, 1.0)
        })
        .collect()
}

pub struct SimulationState {
    pub config: SimulationConfig,
    pub particles: Vec<Particle>,
}

pub type SimState = SimulationState;

impl SimulationState {
    pub fn new(config: SimulationConfig) -> Self {
        let mut config = config;
        let particles = config.spawn.spawn(config.parameters.num_particles);
        config.parameters.num_particles = particles.len() as u32;
        Self { config, particles }
    }

    pub fn gpu_uniforms(&self) -> GpuSimUniforms {
        GpuSimUniforms::from(&self.config.parameters, self.config.texture)
    }

    pub fn gpu_uniforms_with_dt(&self, dt: f32) -> GpuSimUniforms {
        let mut uniforms = self.gpu_uniforms();
        uniforms.dt = dt;
        uniforms
    }
}

#[derive(Debug, Clone)]
pub struct SimulationStepInput {
    pub dt_scale: f32,
    pub reset: bool,
}

impl Default for SimulationStepInput {
    fn default() -> Self {
        Self {
            dt_scale: 1.0,
            reset: false,
        }
    }
}
