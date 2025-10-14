struct SimUniforms {
    dt: f32,
    sensor_distance: f32,
    sensor_angle: f32,
    sensor_spread: f32,
    step_size: f32,
    angular_velocity: f32,
    base_speed: f32,
    deposition: f32,
    diffusion: f32,
    decay: f32,
    texture_width: u32,
    texture_height: u32,
    num_particles: u32,
    _pad0: u32,
    _pad1: vec2u,
};

@group(0) @binding(0) var<uniform> params: SimUniforms;
@group(0) @binding(1) var<storage, read_write> positions: array<vec2f>;
@group(0) @binding(2) var<storage, read> headings: array<f32>;
@group(0) @binding(3) var particle_map: texture_storage_2d<r32float, read_write>;
@group(0) @binding(4) var trail_map_read: texture_storage_2d<r32float, read>;
@group(0) @binding(5) var trail_map_write: texture_storage_2d<r32float, write>;

fn texture_dims() -> vec2u {
    return vec2u(max(params.texture_width, 1u), max(params.texture_height, 1u));
}

fn clamp_coord(coord: vec2i, dims: vec2i) -> vec2i {
    let x = clamp(coord.x, 0, dims.x - 1);
    let y = clamp(coord.y, 0, dims.y - 1);
    return vec2i(x, y);
}

@compute
@workgroup_size(256)
fn main(
    @builtin(global_invocation_id) global_id: vec3<u32>,
) {
    let dims = texture_dims();
    let total_texels = dims.x * dims.y;
    let idx = global_id.x;
    if idx >= total_texels { return; }

    let width = dims.x;
    let x = i32(idx % width);
    let y = i32(idx / width);
    let dims_i = vec2i(i32(dims.x), i32(dims.y));
    let center_coord = vec2i(x, y);

    var sum = 0.0;
    var count = 0.0;
    for (var oy = -1; oy <= 1; oy++) {
        for (var ox = -1; ox <= 1; ox++) {
            let sample_coord = clamp_coord(center_coord + vec2i(ox, oy), dims_i);
            sum += textureLoad(trail_map_read, sample_coord).x;
            count += 1.0;
        }
    }

    let average = sum / count;
    let center = textureLoad(trail_map_read, center_coord).x;
    let diffused = mix(center, average, params.diffusion);
    let decayed = diffused * (1.0 - params.decay);
    let occupancy = textureLoad(particle_map, center_coord).x;
    let deposited = occupancy * params.deposition;
    let result = decayed + deposited;
    textureStore(trail_map_write, center_coord, vec4f(result, 0.0, 0.0, 0.0));
}
