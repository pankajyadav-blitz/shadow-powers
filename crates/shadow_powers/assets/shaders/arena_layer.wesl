import bevy_pbr::render::forward_io::VertexOutput;

struct LayerLook { light: f32, highlight_boost: f32, unused_a: f32, unused_b: f32 }

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: LayerLook;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var picture_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let painted = textureSample(picture, picture_sampler, in.uv);
    let shine = max(painted.r, max(painted.g, painted.b));
    let boost = 1.0 + look.highlight_boost * smoothstep(0.78, 1.0, shine) * smoothstep(0.35, 0.8, painted.g);
    return vec4(painted.rgb * boost * look.light, painted.a);
}
