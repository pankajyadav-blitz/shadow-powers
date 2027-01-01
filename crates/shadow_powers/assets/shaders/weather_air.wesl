import bevy_render::globals::Globals;
import bevy_ui_render::ui_vertex_output::UiVertexOutput;
import shaders::menu_shared::{TAU, chance, chances, finished, over};

// `flake`: half width and height in rem, how far it turns, how much it sways. `wind`: rem per second, cells per rem, speed of time.
struct Look { color: vec4<f32>, flake: vec4<f32>, wind: vec4<f32>, size: vec4<f32> }

@group(0) @binding(1) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> look: Look;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let seconds = globals.time * look.wind.w;
    var cover = 0.0;
    for (var layer = 0; layer < 3; layer += 1) {
        let near = 0.5 + 0.25 * f32(layer);
        let cells = look.size.zw / near;
        let moved = in.uv * look.size.xy - look.wind.xy * near * seconds + f32(layer) * vec2(3.7, 8.1);
        let cell = floor(moved / cells);
        let seed = cell + f32(layer) * 31.0;
        let luck = chances(seed);
        let phase = chance(seed + 4.4) * TAU;
        let sway = sin(seconds * 1.1 + phase) * look.flake.w;
        let middle = (0.2 + luck * 0.6) * cells + vec2(sway, 0.0);
        var away = moved - cell * cells - middle;
        let turn = seconds * 1.6 * look.flake.z + phase * look.flake.z;
        away = vec2(away.x * cos(turn) + away.y * sin(turn), away.y * cos(turn) - away.x * sin(turn));
        let shape = look.flake.xy * near * (0.7 + 0.5 * luck.x);
        let inside = 1.0 - smoothstep(0.75, 1.25, length(away / shape));
        cover = max(cover, inside * near * 0.6 * step(0.12, luck.y));
    }
    if cover <= 0.003 {
        discard;
    }
    return finished(look.color.rgb, cover * look.color.a);
}
