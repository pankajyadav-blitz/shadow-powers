import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import shaders::shared::stored;

struct BodyLook {
    edge_light: vec4<f32>,
    interior: vec4<f32>,
    sun: vec3<f32>,
    sheen: f32,
    sun_color: vec3<f32>,
    flash_place: vec3<f32>,
    flash_color: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: BodyLook;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let surface = normalize(in.world_normal) * select(-1.0, 1.0, is_front);
    let toward_eye = normalize(view.world_position - in.world_position.xyz);
    let edge = 1.0 - abs(dot(surface, toward_eye));
    // A seam that turns away within one point would only flicker, so its edge stays dark.
    let calm = 1.0 - smoothstep(0.25, 0.9, length(fwidth(surface)));
    let edge_cubed = edge * edge * edge * calm;
    let from_above = smoothstep(-0.5, 0.9, surface.y);
    let sunlit = smoothstep(0.0, 0.7, dot(surface, look.sun));
    let halfway = normalize(toward_eye + look.sun);
    let gleam = pow(max(dot(surface, halfway), 0.0), 20.0) * look.sheen * calm;
    let to_flash = look.flash_place - in.world_position.xyz;
    let flash_gap = dot(to_flash, to_flash);
    let flash = smoothstep(-0.1, 0.9, dot(surface, to_flash) / sqrt(flash_gap + 1e-4)) * (0.025 + edge * edge * calm) / (0.5 + flash_gap);
    let light = look.edge_light.rgb * edge_cubed * (0.25 + 0.75 * from_above)
        + look.sun_color * (edge_cubed * sunlit + gleam)
        + look.flash_color.rgb * flash;
    return vec4(stored(look.interior.rgb * (0.35 + 0.65 * from_above) + light), 1.0);
}
