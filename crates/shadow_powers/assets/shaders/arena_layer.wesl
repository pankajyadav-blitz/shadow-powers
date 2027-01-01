import bevy_pbr::render::mesh_view_bindings::{globals, view};
import bevy_pbr::render::forward_io::VertexOutput;
import shaders::shared::{speckle, stored};

struct LayerLook {
    haze_color: vec3<f32>,
    haze: f32,
    light: f32,
    highlight_boost: f32,
    height_share: f32,
    cover: f32,
    haze_start: f32,
    haze_depth: f32,
    haze_height: f32,
    liquid: f32,
}

const LIQUID_TILE: f32 = 26.0;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: LayerLook;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var picture_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var grain_picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var grain_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = vec2(in.uv.x, in.uv.y * look.height_share);
    let painted = textureSample(picture, picture_sampler, uv);
    @if(ONE_SAMPLE)
    if painted.a < 0.5 && look.cover > 0.95 {
        discard;
    }
    let shine = max(painted.r, max(painted.g, painted.b));
    let boost = 1.0 + look.highlight_boost * smoothstep(0.78, 1.0, shine) * smoothstep(0.35, 0.8, painted.g);
    var color = painted.rgb * boost;
    let place = in.world_position.xyz;
    let level = smoothstep(0.93, 0.99, abs(in.world_normal.y)) * look.liquid;
    let flow = place.xz / LIQUID_TILE;
    let waves = textureSample(grain_picture, grain_sampler, flow + vec2(globals.time * 0.011, globals.time * 0.004)).b
        + textureSample(grain_picture, grain_sampler, flow * 1.7 - vec2(globals.time * 0.006, globals.time * 0.013)).b - 1.0;
    color *= 1.0 + level * waves * (0.8 + 2.4 * smoothstep(0.3, 0.8, shine));
    let distance = length(place - view.world_position);
    let haze = look.haze * (1.0 - exp(-max(distance - look.haze_start, 0.0) / look.haze_depth)) * exp(-max(place.y, 0.0) / look.haze_height);
    color = mix(color, look.haze_color, haze);
    return vec4(stored(color * look.light) + speckle(in.position.xy) * 0.003, painted.a * look.cover);
}
