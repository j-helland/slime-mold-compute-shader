use std::time::Duration;

use cgmath::Rad;

use crate::{
    render::gpu_resources::GpuSimUniforms,
    sim::particle::{Particle, ParticleSpawner},
};

pub struct SimulationState {
    pub config: SimulationConfig,
    pub particles: Vec<Particle>,
    pub attractor: AttractorState,
}

impl SimulationState {
    pub fn new(config: SimulationConfig) -> Self {
        let particles = config.spawn.spawn(config.parameters.num_particles);
        Self {
            config,
            particles,
            attractor: AttractorState::default(),
        }
    }

    pub fn to_gpu_uniforms(&self, time: Duration) -> GpuSimUniforms {
        GpuSimUniforms::from(
            time,
            &self.config.parameters,
            &self.attractor,
            self.config.texture,
        )
    }
}

#[derive(Debug, Clone)]
pub enum AttractorMode {
    Attract,
    Repulse,
}

#[derive(Debug, Clone)]
pub struct AttractorState {
    pub is_active: bool,
    pub position: [f32; 2],
    pub strength: f32,
    pub mode: AttractorMode,
}

impl Default for AttractorState {
    fn default() -> Self {
        Self {
            is_active: false,
            position: Default::default(),
            strength: 0.5,
            mode: AttractorMode::Repulse,
        }
    }
}

impl AttractorState {
    pub fn to_gpu_uniforms(&self) -> [f32; 4] {
        const IS_ACTIVE_MARKER: f32 = 1.0;

        if !self.is_active {
            return Default::default();
        }

        let strength = match self.mode {
            AttractorMode::Repulse => -self.strength,
            AttractorMode::Attract => self.strength,
        };
        [
            self.position[0],
            self.position[1],
            strength,
            IS_ACTIVE_MARKER,
        ]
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
                width: 2056,
                height: 1329,
            },
            spawn: ParticleSpawner::Disc {
                radius: 0.1,
                angular_offset: Rad(0.0),
            },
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
            num_particles: 10_000_000,
            dt: 1.0 / 60.0,
            sensor: SensorParams::default(),
            particle: ParticleParams::default(),
            trail: TrailParams::default(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SensorParams {
    pub distance: f32,
    pub angle: Rad<f32>,
}

impl Default for SensorParams {
    fn default() -> Self {
        Self {
            distance: 0.01,
            angle: Rad(std::f32::consts::PI / 3.0),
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

#[derive(Debug, Clone, Copy)]
pub struct TextureSize {
    pub width: u32,
    pub height: u32,
}
