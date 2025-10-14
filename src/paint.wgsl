@group(0) @binding(0) var particle_map: texture_2d<f32>;
@group(0) @binding(1) var trail_map: texture_2d<f32>;
@group(0) @binding(2) var particle_sampler: sampler;

struct VsOut {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    let positions = array<vec2f, 3>(
        vec2f(-1.0, -1.0),
        vec2f(3.0, -1.0),
        vec2f(-1.0, 3.0),
    );

    let pos = positions[vid];
    var out: VsOut;
    out.position = vec4f(pos, 0.0, 1.0);
    out.uv = pos * 0.5 + vec2f(0.5, 0.5);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    // Toggle which texture to view by commenting/uncommenting the lines below.
    // Default: sample the particle occupancy map. Swap to the trails line for visualizing deposits.
    //let intensity = textureSampleLevel(particle_map, particle_sampler, in.uv, 0.0).x;
    let intensity = textureSampleLevel(trail_map, particle_sampler, in.uv, 0.0).x;
    let color = vec3f(intensity);
    return vec4f(color, 1.0);
}
