import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

struct BodyLook { edge_light: vec4<f32>, interior: vec4<f32> }

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: BodyLook;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let surface = normalize(in.world_normal);
    let toward_eye = normalize(view.world_position - in.world_position.xyz);
    let edge = 1.0 - abs(dot(surface, toward_eye));
    let from_above = smoothstep(-0.5, 0.9, surface.y);
    let light = look.edge_light.rgb * pow(edge, 3.0) * (0.25 + 0.75 * from_above);
    return vec4(look.interior.rgb * (0.35 + 0.65 * from_above) + light, 1.0);
}
