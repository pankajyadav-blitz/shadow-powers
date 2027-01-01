import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::globals;
import shaders::shared::stored;

struct MistLook { color: vec4<f32>, offset: f32, unused_a: f32, unused_b: f32, unused_c: f32 }

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: MistLook;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var grain_picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var grain_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let height = 1.0 - in.uv.y;
    let clock = globals.time;
    // The mist runs around the arena, so the picture repeats a whole number of times.
    let wide = textureSample(grain_picture, grain_sampler, vec2(in.uv.x * 5.0 + clock * 0.011 + look.offset, height * 0.2 - clock * 0.003)).a;
    let small = textureSample(grain_picture, grain_sampler, vec2(in.uv.x * 13.0 + clock * 0.023, height * 0.55)).a;
    let cloud = wide * 0.65 + small * 0.35;
    let fade = smoothstep(0.0, 0.3, height) * (1.0 - smoothstep(0.3, 1.0, height));
    return vec4(stored(look.color.rgb), smoothstep(0.34, 0.72, cloud) * fade * look.color.a);
}
