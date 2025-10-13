struct Params {
    dt: f32,
    speed: f32,
    _pad: vec2f,  // align to 16 bytes
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read_write> positions: array<vec2f>;

//@group(0)
//@binding(1)
//var<storage, read_write> headings: array<f32>;

@compute
@workgroup_size(256)
fn main(
    @builtin(global_invocation_id) global_id: vec3<u32>,
) {
    // bounds checking
    let idx = global_id.x;
    if idx >= arrayLength(&positions) { return; }

    var p = positions[idx];
    let t = params.dt * params.speed;
    let wiggle = 1e-3 * vec2f(sin(f32(idx) * 0.1 + t), cos(f32(idx) * 0.1 + t));
    p += wiggle + vec2f(0.0005, 0.0);
    if p.x > 1.0 { p.x = -1.0; }
    positions[idx] = p;
}
