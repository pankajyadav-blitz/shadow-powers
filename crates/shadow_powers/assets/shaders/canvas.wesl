import bevy_pbr::render::forward_io::VertexOutput;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return in.color * (1.0 - smoothstep(0.3, 1.0, length(in.uv)));
}
