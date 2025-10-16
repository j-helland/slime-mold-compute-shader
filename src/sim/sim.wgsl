struct SimUniforms {
    time_sec: f32,
    dt: f32,
    sensor_distance: f32,
    sensor_angle: f32,
    step_size: f32,
    angular_velocity: f32,
    base_speed: f32,
    deposition: f32,
    diffusion: f32,
    decay: f32,
    texture_width: u32,
    texture_height: u32,
    num_particles: u32,
    attractor: vec4f,
};

@group(0) @binding(0) var<uniform> params: SimUniforms;
@group(0) @binding(1) var<storage, read_write> positions: array<vec2f>;
@group(0) @binding(2) var<storage, read_write> headings: array<f32>;
@group(0) @binding(3) var particle_map: texture_storage_2d<r32float, read_write>;
@group(0) @binding(4) var trail_map_read: texture_storage_2d<r32float, read>;
@group(0) @binding(5) var trail_map_write: texture_storage_2d<r32float, write>;

fn get_coord(pos: vec2f) -> vec2i {
    let dims = vec2u(max(params.texture_width, 1u), max(params.texture_height, 1u));
    let dims_f = vec2f(f32(dims.x), f32(dims.y));
    let uv = pos * 0.5 + vec2f(0.5, 0.5);
    let coord_f = clamp(
        uv * (dims_f - vec2f(1.0, 1.0)),
        vec2f(0.0, 0.0),
        dims_f - vec2f(1.0, 1.0),
    );
    let coord = vec2i(i32(coord_f.x), i32(coord_f.y));
    return coord;
}

fn rand(n: f32) -> f32 {
    return fract(cos(n + params.time_sec) * 43758.5453123);
}

fn attractor_force(pos: vec2f) -> vec2f {
    if params.attractor.w < 0.5 {
        return vec2f(0.0, 0.0);
    }

    let dir = params.attractor.xy - pos;
    let dist = length(dir);
    if dist < 1e-4 {
        return vec2f(0.0, 0.0);
    }

    // Radial basis function to determine the zone of attraction.
    let strength = params.attractor.z * exp(-5.0 * dist);

    let direction = dir / dist;
    return direction * strength;
}

@compute
@workgroup_size(256)
fn main(
    @builtin(global_invocation_id) global_id: vec3<u32>,
) {
    // bounds checking
    let idx = global_id.x;
    if idx >= arrayLength(&positions) { return; }

    let pos = positions[idx];
    let coord = get_coord(pos);
    var angle = headings[idx];

    // Sense trails
    let sensor_front = pos + vec2f(
        params.sensor_distance * cos(angle),
        params.sensor_distance * sin(angle),
    );
    let sensor_left = pos + vec2f(
        params.sensor_distance * cos(angle + params.sensor_angle),
        params.sensor_distance * sin(angle + params.sensor_angle),
    );
    let sensor_right = pos + vec2f(
        params.sensor_distance * cos(angle - params.sensor_angle),
        params.sensor_distance * sin(angle - params.sensor_angle),
    );

    let sensor_front_i = get_coord(sensor_front);
    let sensor_left_i = get_coord(sensor_left);
    let sensor_right_i = get_coord(sensor_right);

    let trail_front = textureLoad(trail_map_read, sensor_front_i).x;
    let trail_left = textureLoad(trail_map_read, sensor_left_i).x;
    let trail_right = textureLoad(trail_map_read, sensor_right_i).x;

    // Turn particles towards trails
    if trail_front < trail_left && trail_front < trail_right {
        let angle_delta = params.angular_velocity;
        if rand(angle) < 0.5 {
            angle += angle_delta;
        } else {
            angle -= angle_delta;
        }
    } else if trail_left < trail_right {
        angle -= params.angular_velocity * params.dt;
    } else if trail_right < trail_left {
        angle += params.angular_velocity * params.dt;
    }

    var pos_new = pos + params.dt * params.base_speed * params.step_size * vec2f(cos(angle), sin(angle));

    // Apply attraction / repulsion forces from user-input.
    let attraction = attractor_force(pos);
    pos_new += params.dt * attraction;

    // Wrap screen: topologically a torus.
    if pos_new.x > 1.0 { pos_new.x = -1.0; }
    if pos_new.x < -1.0 { pos_new.x = 1.0; }
    if pos_new.y > 1.0 { pos_new.y = -1.0; }
    if pos_new.y < -1.0 { pos_new.y = 1.0; }

    // Write. 
    // NOTE: Deposition happens in the diffusion shader
    let coord_new = get_coord(pos_new);
    let particle_new = textureLoad(particle_map, coord_new).x;
    textureStore(particle_map, coord_new, vec4f(particle_new + 1.0));

    positions[idx] = pos_new;
    headings[idx] = angle;
}
