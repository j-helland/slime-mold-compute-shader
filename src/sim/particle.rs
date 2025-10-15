use cgmath::{Rad, Vector2, vec2};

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

#[derive(Debug, Clone)]
pub enum ParticleSpawner {
    Disc {
        radius: f32,
        angular_offset: Rad<f32>,
    },
}

impl ParticleSpawner {
    pub fn spawn(&self, num_particles: u32) -> Vec<Particle> {
        match self {
            Self::Disc {
                radius,
                angular_offset,
            } => spawn_disc(num_particles, *radius, *angular_offset),
        }
    }
}

fn spawn_disc(num_particles: u32, radius: f32, angular_offset: Rad<f32>) -> Vec<Particle> {
    let mut particles = Vec::with_capacity(num_particles as usize);
    if num_particles == 0 {
        return particles;
    }

    //let mut rng = rand::rng();

    #[allow(clippy::cast_precision_loss)]
    let angular_step = std::f32::consts::TAU / num_particles as f32;

    for i in 0..num_particles {
        #[allow(clippy::cast_precision_loss)]
        let angle = angular_offset.0 + angular_step * i as f32;

        //let noise: f32 = rand_distr::StandardNormal.sample(&mut rng);
        let heading = Rad(angle + angular_step * 0.5);
        let position = vec2(angle.cos(), angle.sin()) * radius;
        particles.push(Particle::new(position, heading, 1.0));
    }
    particles
}
