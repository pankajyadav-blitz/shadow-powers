import bevy_pbr::render::forward_io::VertexOutput;
import shaders::shared::stored;

@group(constants::MATERIAL_BIND_GROUP) @binding(1) var sprites: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var sprite_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let sprite = textureSample(sprites, sprite_sampler, in.uv_b).rg;
    let soft = 1.0 - smoothstep(0.3, 1.0, length(in.uv));
    let is_sprite = in.uv_b.x >= 0.0;
    let density = select(soft, sprite.r, is_sprite);
    let relief = select(1.0, 0.55 + sprite.g, is_sprite);
    return vec4(stored(in.color.rgb * density * relief), in.color.a * density);
}
