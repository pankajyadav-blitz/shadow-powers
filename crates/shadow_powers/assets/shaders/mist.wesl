import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::globals;

struct MistLook { color: vec4<f32>, offset: f32, unused_a: f32, unused_b: f32, unused_c: f32 }

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: MistLook;

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

fn noise(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    var f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(cell), hash(cell + vec2(1.0, 0.0)), f.x), mix(hash(cell + vec2(0.0, 1.0)), hash(cell + vec2(1.0, 1.0)), f.x), f.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let height = 1.0 - in.uv.y;
    let clock = globals.time;
    let p = vec2(in.uv.x * 9.0 + clock * 0.09 + look.offset, height * 1.6 - clock * 0.02);
    let cloud = noise(p) * 0.55 + noise(p * 2.3 + clock * 0.05) * 0.3 + noise(p * 5.1) * 0.15;
    let fade = smoothstep(0.0, 0.3, height) * (1.0 - smoothstep(0.3, 1.0, height)) * smoothstep(0.0, 0.12, in.uv.x) * (1.0 - smoothstep(0.88, 1.0, in.uv.x));
    return vec4(look.color.rgb, smoothstep(0.3, 0.85, cloud) * fade * look.color.a);
}
