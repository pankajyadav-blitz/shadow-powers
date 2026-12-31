import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::globals;

struct MistLook { color: vec4<f32>, offset: f32, unused_a: f32, unused_b: f32, unused_c: f32 }

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: MistLook;

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

// The mist runs around the arena, so the noise repeats after `period` cells.
fn noise(p: vec2<f32>, period: f32) -> f32 {
    let cell = floor(p);
    let left = cell.x - period * floor(cell.x / period);
    let right = (cell.x + 1.0) - period * floor((cell.x + 1.0) / period);
    var f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(vec2(left, cell.y)), hash(vec2(right, cell.y)), f.x),
        mix(hash(vec2(left, cell.y + 1.0)), hash(vec2(right, cell.y + 1.0)), f.x),
        f.y,
    );
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let height = 1.0 - in.uv.y;
    let clock = globals.time;
    let around = in.uv.x * 40.0;
    let cloud = noise(vec2(around + clock * 0.09 + look.offset, height * 1.6 - clock * 0.02), 40.0) * 0.55
        + noise(vec2(around * 2.0 + clock * 0.14, height * 3.7), 80.0) * 0.3
        + noise(vec2(around * 5.0 + clock * 0.09, height * 8.2), 200.0) * 0.15;
    let fade = smoothstep(0.0, 0.3, height) * (1.0 - smoothstep(0.3, 1.0, height));
    return vec4(look.color.rgb, smoothstep(0.3, 0.85, cloud) * fade * look.color.a);
}
