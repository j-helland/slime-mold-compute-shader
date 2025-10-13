@group(0) @binding(0) var<storage, read> positions: array<vec2f>;

struct VsOut {
    @builtin(position) pos: vec4f,
    @location(0) color: vec3f,
};

@vertex
fn vs_main(
    @builtin(vertex_index) vid: u32,
) -> VsOut {
    let p = positions[vid];
    var out: VsOut;
    out.pos = vec4f(p, 0.0, 1.0);
    out.color = vec3f(normalize(p), 1.0);
    return out;
}

@fragment
fn fs_main(
    in: VsOut,
) -> @location(0) vec4f {
    return vec4f(in.color, 1.0);
}

