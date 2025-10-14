@group(0) @binding(0) var particle_map: texture_2d<f32>;
@group(0) @binding(1) var trail_map: texture_2d<f32>;
@group(0) @binding(2) var particle_sampler: sampler;

struct FragUniforms {
    time_sec: f32,
};
@group(0) @binding(3) var<uniform> frag_uniforms: FragUniforms;

struct VsOut {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec3f,
};

fn rand(n: f32) -> f32 {
    return fract(cos(n) * 43758.5453123);
}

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
    out.color = vec3f(0.5, 0.1, 0.2);
    return out;
}

//fn small_palette(i: f32) -> vec3f {
//    // 4-color ramp
//    let c0 = vec3f(0.02, 0.03, 0.08);
//    let c1 = vec3f(0.06, 0.60, 0.88);
//    let c2 = vec3f(0.90, 0.90, 0.20);
//    let c3 = vec3f(1.00, 0.50, 0.10);
//    return mix(mix(c0, c1, smoothstep(0.0, 0.33, i)),
//        mix(c2, c3, smoothstep(0.66, 1.0, i)),
//        smoothstep(0.33, 0.66, i));
//}

fn smooth01(x: f32) -> f32 {
    // cubic smoothstep; nicer blends than linear
    let x1 = clamp(x, 0.0, 1.0);
    return x1 * x1 * (3.0 - 2.0 * x1);
}

fn ramp5(c0: vec3f, c1: vec3f, c2: vec3f, c3: vec3f, c4: vec3f, t: f32) -> vec3f {
    // piecewise mix over 4 segments
    let x = clamp(t, 0.0, 1.0) * 4.0;
    let i = u32(floor(x));              // 0..4 (clamp to 3 for blend)
    let f = smooth01(fract(x));

    if i == 0u { return mix(c0, c1, f); } else if i == 1u { return mix(c1, c2, f); } else if i == 2u { return mix(c2, c3, f); } else if i == 3u { return mix(c3, c4, f); } else { return c4; }     // x==4 exactly
}

fn palette_1(t: f32) -> vec3f {
    // FA2B31, FFBF1F, FFF146, ABE319, 00C481
    let c0 = vec3f(0.980, 0.169, 0.192);
    let c1 = vec3f(1.000, 0.749, 0.122);
    let c2 = vec3f(1.000, 0.945, 0.275);
    let c3 = vec3f(0.671, 0.890, 0.098);
    let c4 = vec3f(0.000, 0.769, 0.506);
    return ramp5(c0, c1, c2, c3, c4, t);
}

fn palette_2(t: f32) -> vec3f {
    // 004358, 1F8A70, BEDB39, FFE11A, FD7400
    let c0 = vec3f(0.000, 0.263, 0.345);
    let c1 = vec3f(0.122, 0.541, 0.439);
    let c2 = vec3f(0.745, 0.859, 0.224);
    let c3 = vec3f(1.000, 0.882, 0.102);
    let c4 = vec3f(0.992, 0.455, 0.000);
    return ramp5(c0, c1, c2, c3, c4, t);
}

fn palette_3(t: f32) -> vec3f {
    // 334D5C, 45B29D, EFC94C, E27A3F, DF5A49
    let c0 = vec3f(0.200, 0.302, 0.361);
    let c1 = vec3f(0.271, 0.698, 0.616);
    let c2 = vec3f(0.937, 0.788, 0.298);
    let c3 = vec3f(0.886, 0.478, 0.247);
    let c4 = vec3f(0.875, 0.353, 0.286);
    return ramp5(c0, c1, c2, c3, c4, t);
}

fn palette_4(t: f32) -> vec3f {
    // FF8000, FFD933, CCCC52, 8FB359, 192B33
    let c0 = vec3f(1.000, 0.502, 0.000);
    let c1 = vec3f(1.000, 0.851, 0.200);
    let c2 = vec3f(0.800, 0.800, 0.322);
    let c3 = vec3f(0.561, 0.702, 0.349);
    let c4 = vec3f(0.098, 0.169, 0.200);
    return ramp5(c0, c1, c2, c3, c4, t);
}

fn palette_5(t: f32) -> vec3f {
    // 730046, BFBB11, FFC200, E88801, C93C00
    let c0 = vec3f(0.451, 0.000, 0.275);
    let c1 = vec3f(0.749, 0.733, 0.067);
    let c2 = vec3f(1.000, 0.761, 0.000);
    let c3 = vec3f(0.910, 0.533, 0.004);
    let c4 = vec3f(0.788, 0.235, 0.000);
    return ramp5(c0, c1, c2, c3, c4, t);
}

fn palette_6(t: f32) -> vec3f {
    // E6DD00, 8CB302, 008C74, 004C66, 332B40
    let c0 = vec3f(0.902, 0.867, 0.000);
    let c1 = vec3f(0.549, 0.702, 0.008);
    let c2 = vec3f(0.000, 0.549, 0.455);
    let c3 = vec3f(0.000, 0.298, 0.400);
    let c4 = vec3f(0.200, 0.169, 0.251);
    return ramp5(c0, c1, c2, c3, c4, t);
}

fn palette_7(t: f32) -> vec3f {
    // F15A5A, F0C419, 4EBA6F, 2D95BF, 955BA5
    let c0 = vec3f(0.945, 0.353, 0.353);
    let c1 = vec3f(0.941, 0.769, 0.098);
    let c2 = vec3f(0.306, 0.729, 0.435);
    let c3 = vec3f(0.176, 0.584, 0.749);
    let c4 = vec3f(0.584, 0.357, 0.647);
    return ramp5(c0, c1, c2, c3, c4, t);
}

fn palette_8(t: f32) -> vec3f {
    // F41C54, FF9F00, FBD506, A8BF12, 00AAB5
    let c0 = vec3f(0.957, 0.110, 0.329);
    let c1 = vec3f(1.000, 0.624, 0.000);
    let c2 = vec3f(0.984, 0.835, 0.024);
    let c3 = vec3f(0.659, 0.749, 0.071);
    let c4 = vec3f(0.000, 0.667, 0.710);
    return ramp5(c0, c1, c2, c3, c4, t);
}

fn tonemap_aces(x: vec3f) -> vec3f {
    let a = 2.51; let b = 0.03; let c = 2.43; let d = 0.59; let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3f(0.0), vec3f(1.0));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    var intensity = textureSampleLevel(trail_map, particle_sampler, in.uv, 0.0).x;
    let threshold = f32(intensity > 2e-2);

    //var color = palette_1(abs(1.0 - intensity));
    //var color = palette_5(intensity);
    var color = palette_6(pow(1.0 - intensity, 2.0));

    color *= threshold;

    color = pow(color, vec3f(2.2));  // inv gamma
    color = tonemap_aces(color * 1.6);
    //color = pow(color, vec3f(1.0 / 2.2));  // gamma

    return vec4f(color, 1.0);
}
