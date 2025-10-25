@group(0) @binding(0) var particle_map: texture_2d<f32>;
@group(0) @binding(1) var trail_map: texture_2d<f32>;
@group(0) @binding(2) var particle_sampler: sampler;

struct FragUniforms {
    time_sec: f32,
    height_scale: f32,
    ambient_intensity: f32,
    diffuse_intensity: f32,
    specular_intensity: f32,
    specular_power: f32,
    normal_blur_radius: f32,
    _pad_align_16: f32,
    light_dir: vec4f,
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

fn hash31(p: vec3f) -> f32 {
    return fract(sin(dot(p, vec3f(12.9898, 78.233, 45.164))) * 43758.5453);
}

fn jitter_vec(uv: vec2f, time: f32) -> vec2f {
    let base = vec3f(uv * 157.0, time * 0.37);
    let jx = hash31(base + vec3f(3.1, 5.7, 1.1));
    let jy = hash31(base + vec3f(8.3, 2.4, 7.2));
    return vec2f(jx, jy) * 2.0 - vec2f(1.0, 1.0);
}

fn sample_trail_mip(uv: vec2f, mip_level: f32) -> f32 {
    return textureSampleLevel(trail_map, particle_sampler, uv, mip_level).x;
}

fn sample_trail(uv: vec2f) -> f32 {
    return sample_trail_mip(uv, 0.0);
}

/// 1D gaussian blur along an axis.
fn blur_gaussian_axis(base: vec2f, axis_step: vec2f, radius: i32, mip_level: f32) -> f32 {
    if radius <= 0 {
        return sample_trail_mip(base, mip_level);
    }

    let sigma = f32(radius) * 0.5 + 0.5;
    let two_sigma_sq = 2.0 * sigma * sigma;

    var accum = sample_trail_mip(base, mip_level);
    var weight_sum = 1.0;

    var i = 1;
    loop {
        if i > radius { break; }
        let offset = axis_step * f32(i);
        let weight = exp(-f32(i * i) / two_sigma_sq);
        let sample_plus = sample_trail_mip(base + offset, mip_level);
        let sample_minus = sample_trail_mip(base - offset, mip_level);
        accum += weight * (sample_plus + sample_minus);
        weight_sum += 2.0 * weight;
        i += 1;
    }

    return accum / max(weight_sum, 1e-5);
}

fn trail_gradient_strength(uv: vec2f, texel: vec2f, mip_level: f32) -> f32 {
    let offset_x = vec2f(texel.x, 0.0);
    let offset_y = vec2f(0.0, texel.y);
    let dx = sample_trail_mip(uv + offset_x, mip_level) - sample_trail_mip(uv - offset_x, mip_level);
    let dy = sample_trail_mip(uv + offset_y, mip_level) - sample_trail_mip(uv - offset_y, mip_level);
    return length(vec2f(dx, dy));
}

/// Treat the trail intensity texture as a height map and approximate a normal vector from it using finite-difference.
fn sample_trail_normal(uv: vec2f, base_intensity: f32) -> vec3f {
    let dims = textureDimensions(trail_map, 0);
    let tex_dims = max(vec2f(f32(dims.x), f32(dims.y)), vec2f(1.0, 1.0));
    let texel = vec2f(1.0, 1.0) / tex_dims;

    // Apply a gaussian blur to the trail intensities to smooth the gradients.
    // Use a separable approximation, otherwise this becomes too computationally expensive.
    // To avoid excessive artifacts from the separable approximation, use small perturbations of the position.
    let offset_x = vec2f(texel.x, 0.0);
    let offset_y = vec2f(0.0, texel.y);

    let base_blur_radius = max(frag_uniforms.normal_blur_radius, 1.0);
    let grad_strength = trail_gradient_strength(uv, texel, 0.0);
    let extra_radius = clamp(grad_strength * 12.0, 0.0, 3.0);
    let blur_radius_f = base_blur_radius + extra_radius;
    let blur_radius = max(i32(floor(blur_radius_f + 0.5)), 1);
    let mip_level = clamp(0.5 * (blur_radius_f - 1.0), 0.0, 4.0);

    let blur_axis_x = vec2f(texel.x, 0.0);
    let blur_axis_y = vec2f(0.0, texel.y);

    let jitter_raw = jitter_vec(uv, frag_uniforms.time_sec);
    let jitter_scale = 0.65;
    let jitter = jitter_raw * texel * jitter_scale;
    let jitter_rot = vec2f(-jitter.y, jitter.x);

    let h_left = blur_gaussian_axis(uv - 1.5 * offset_x + jitter, blur_axis_y, blur_radius, mip_level);
    let h_right = blur_gaussian_axis(uv + 1.5 * offset_x + jitter_rot, blur_axis_y, blur_radius, mip_level);
    let h_down = blur_gaussian_axis(uv - 1.5 * offset_y - jitter_rot, blur_axis_x, blur_radius, mip_level);
    let h_up = blur_gaussian_axis(uv + 1.5 * offset_y - jitter, blur_axis_x, blur_radius, mip_level);

    // Finite difference gradient approximation on the heightmap.
    // The surface normal is then an orthogonal vector to the gradient.
    let grad = vec2f(h_right - h_left, h_up - h_down);
    let grad_limit = 0.5;
    let grad_len = length(grad);
    let grad_scale = min(1.0, grad_limit / max(grad_len, 1e-5));
    let grad_clamped = grad * grad_scale;
    let thickness = smoothstep(0.08, 0.65, base_intensity);
    let height_strength = mix(0.35, 1.0, thickness) * frag_uniforms.height_scale;
    let normal = normalize(vec3f(
        -grad_clamped.x * height_strength,
        1.0,
        -grad_clamped.y * height_strength,
    ));

    return normal;
}

/// Crude lighting model to fake a 3D look for the slime.
/// This is basically just Blinn-Phong.
fn lit_color(color: vec3f, uv: vec2f, base_intensity: f32) -> vec3f {
    let normal = sample_trail_normal(uv, base_intensity);

    let light_dir = normalize(frag_uniforms.light_dir.xyz);
    let lambert = max(dot(normal, light_dir), 0.0);
    let lighting = frag_uniforms.ambient_intensity + frag_uniforms.diffuse_intensity * lambert;

    let view_dir = normalize(vec3f(0.0, 1.0, 0.15));
    let half_vec = normalize(light_dir + view_dir);
    let spec = pow(max(dot(normal, half_vec), 0.0), frag_uniforms.specular_power);
    let flicker = 0.5 + 0.5 * sin(frag_uniforms.time_sec * 0.8 + base_intensity * 6.28318);
    let specular = frag_uniforms.specular_intensity * mix(0.6, 1.2, flicker) * spec;

    // Add fresnel to make the slime look shiny.
    // Only apply fresnel with a narrow angle, otherwise everything gets washed out and brightened.
    var fresnel = 0.0;
    if lambert > 0.62 {
        fresnel = pow(1.0 - max(dot(normal, view_dir), 0.0), 3.5);
    }
    let highlight_strength = specular + fresnel * 0.25;
    let highlight_color = mix(color, vec3f(0.85, 0.96, 1.0), 0.7);

    // Slight height-based fog to push depth.
    let fog = smoothstep(0.0, 1.0, base_intensity);
    let fog_color = vec3f(0.02, 0.01, 0.03);

    let lit = color * lighting + highlight_color * highlight_strength;
    return mix(fog_color, lit, fog);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let intensity = sample_trail(in.uv);

    var color = palette_viridis(abs(1.0 - intensity));

    // Adjust colors
    color *= f32(intensity > 2e-2);  // threshold out the background
    color = pow(color, vec3f(2.2));  // inv gamma
    color = tonemap_aces(color * 1.6);

    color = lit_color(color, in.uv, intensity);

    return vec4f(color, 1.0);
}
