@group(0) @binding(0) var particle_map: texture_2d<f32>;
@group(0) @binding(1) var trail_map: texture_2d<f32>;
@group(0) @binding(2) var particle_sampler: sampler;

struct FragUniforms {
    time_sec: f32,
};
@group(0) @binding(3) var<uniform> frag_uniforms: FragUniforms;

//==================================================
// VERTEX
//==================================================
struct VsOut {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
};

// Triangle that covers the entire screen. Do this to avoid a seam from a fullscreen quad.
// NOTE: The coords are clipped back to [-1,1] by the rasterizer after the vertex shader.
const SCREEN_VERTICES = array<vec2f, 3>(
    vec2f(-1.0, -1.0),
    vec2f(3.0, -1.0),
    vec2f(-1.0, 3.0),
);

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    let pos = SCREEN_VERTICES[vid];

    var out: VsOut;
    out.position = vec4f(pos, 0.0, 1.0);
    out.uv = pos * 0.5 + vec2f(0.5, 0.5);
    return out;
}

//==================================================
// FRAGMENT
//==================================================
fn smooth01(x: f32) -> f32 {
    // cubic smoothstep; nicer blends than linear
    let x1 = clamp(x, 0.0, 1.0);
    return x1 * x1 * (3.0 - 2.0 * x1);
}

/** Mix over 5 colors in a palette. */
fn ramp5(c0: vec3f, c1: vec3f, c2: vec3f, c3: vec3f, c4: vec3f, t: f32) -> vec3f {
    // piecewise mix over 4 segments
    let x = clamp(t, 0.0, 1.0) * 4.0;
    let i = u32(floor(x));              // 0..4 (clamp to 3 for blend)
    let f = smooth01(fract(x));

    if i == 0u {
        return mix(c0, c1, f);
    } else if i == 1u {
        return mix(c1, c2, f);
    } else if i == 2u {
        return mix(c2, c3, f);
    } else if i == 3u {
        return mix(c3, c4, f);
    } else {
        return c4;
    }
}

fn palette_1(t: f32) -> vec3f {
    let c0 = vec3f(0.980, 0.169, 0.192);
    let c1 = vec3f(1.000, 0.749, 0.122);
    let c2 = vec3f(1.000, 0.945, 0.275);
    let c3 = vec3f(0.671, 0.890, 0.098);
    let c4 = vec3f(0.000, 0.769, 0.506);
    return ramp5(c0, c1, c2, c3, c4, t);
}

fn palette_fire(t: f32) -> vec3f {
    let c0 = vec3f(0.451, 0.000, 0.275);
    let c1 = vec3f(0.749, 0.733, 0.067);
    let c2 = vec3f(1.000, 0.761, 0.000);
    let c3 = vec3f(0.910, 0.533, 0.004);
    let c4 = vec3f(0.788, 0.235, 0.000);
    return ramp5(c0, c1, c2, c3, c4, t);
}

fn palette_viridis(t: f32) -> vec3f {
    let c0 = vec3f(0.902, 0.867, 0.000);
    let c1 = vec3f(0.549, 0.702, 0.008);
    let c2 = vec3f(0.000, 0.549, 0.455);
    let c3 = vec3f(0.000, 0.298, 0.400);
    let c4 = 0.8 * vec3f(0.200, 0.169, 0.251);
    return ramp5(c0, c1, c2, c3, c4, t);
}

fn tonemap_aces(x: vec3f) -> vec3f {
    let a = 2.51; let b = 0.03; let c = 2.43; let d = 0.59; let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3f(0.0), vec3f(1.0));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let intensity = textureSampleLevel(trail_map, particle_sampler, in.uv, 0.0).x;

    //var color = palette_1(abs(1.0 - intensity));
    //var color = palette_fire(intensity);
    var color = palette_viridis(abs(1.0 - intensity));

    // Adjust colors
    color *= f32(intensity > 2e-2);  // threshold out the background
    color = pow(color, vec3f(2.2));  // inv gamma
    color = tonemap_aces(color * 1.6);

    return vec4f(color, 1.0);
}
