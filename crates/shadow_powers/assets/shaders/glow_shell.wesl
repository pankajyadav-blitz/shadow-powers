import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::view,
    skinning,
    view_transformations::position_world_to_clip,
};
import bevy_render::utils::octahedral_decode_signed;
import shaders::shared::stored;

struct GlowLook { color: vec4<f32>, width: f32, depth_push: f32, unused_a: f32, unused_b: f32 }

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: GlowLook;

@vertex
fn vertex(compressed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(compressed, compressed.instance_index);
    let outline_normal = octahedral_decode_signed(vertex.uv);
@if(SKINNED)
    let world_from_local = skinning::skin_model(vertex.joint_indices, vertex.joint_weights, compressed.instance_index);
@else
    let world_from_local = mesh_functions::get_world_from_local(compressed.instance_index);
@if(SKINNED)
    let normal = normalize(skinning::skin_normals(world_from_local, outline_normal));
@else
    let normal = normalize(mesh_functions::mesh_normal_local_to_world(outline_normal, compressed.instance_index));
    let surface = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(vertex.position, 1.0));
    let raised = surface.xyz + normal * look.width;
    let away = normalize(raised - view.world_position);
    let pushed = position_world_to_clip(raised + away * look.depth_push);
    out.world_position = vec4(raised, 1.0);
    out.world_normal = normal;
    out.position = position_world_to_clip(raised);
    out.position.z = pushed.z / pushed.w * out.position.w;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let toward_eye = normalize(view.world_position - in.world_position.xyz);
    let inward = abs(dot(normalize(in.world_normal), toward_eye));
    return vec4(stored(look.color.rgb), 0.85 * pow(smoothstep(0.0, 1.0, inward), 1.3) * look.color.a);
}
