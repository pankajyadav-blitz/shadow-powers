import bevy_ui_render::ui_vertex_output::UiVertexOutput;
import shaders::menu_shared::{TAU, chance, finished};

struct Look { color: vec4<f32>, size: vec2<f32>, age_seconds: f32, seed: f32 }

@group(1) @binding(0) var<uniform> look: Look;

const ARMS: f32 = 46.0;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let age = look.age_seconds;
    let grown = 1.0 - exp(-age * 13.0);
    let fade = clamp(1.0 - max(0.0, age - 0.25) / 0.75, 0.0, 1.0);
    var spot = (in.uv - 0.5) * look.size;
    let away = length(spot);
    spot.y -= age * age * (2.4 + 6.0 * smoothstep(18.0, 34.0, away));
    let reach = length(spot);
    let angle = atan2(spot.y, spot.x);
    let soft = max(fwidth(reach), 0.01);
    var cover = clamp(0.5 - (length(spot / vec2(0.9, 1.0)) - 13.0 * grown) / soft, 0.0, 1.0);
    let sector = floor((angle / TAU + 1.0) * ARMS);
    for (var step = -2; step <= 2; step += 1) {
        let number = (sector + f32(step) + ARMS) % ARMS;
        let seed = vec2(number, look.seed);
        let way = (number + chance(seed) * 1.5) / ARMS * TAU;
        let luck = chance(seed + 7.3);
        let far = (12.0 + chance(seed + 3.1) * 7.0 + select(0.0, 8.0, luck < 0.3)) * grown;
        let wide = 0.05 + chance(seed + 5.7) * 0.08;
        let drop = 0.25 + chance(seed + 9.9) * 0.7;
        var turn = angle - way;
        turn -= TAU * round(turn / TAU);
        let along = reach / max(far, 0.01);
        let width = wide * 2.4 * pow(clamp((1.0 - along) / 0.45, 0.0, 1.0), 1.6) * step(along, 1.0);
        cover = max(cover, clamp(0.5 - (abs(turn) - width) * reach / soft, 0.0, 1.0) * step(0.001, width));
        let direction = vec2(cos(way), sin(way));
        cover = max(cover, clamp(0.5 - (length(spot - direction * far) - drop * 0.6) / soft, 0.0, 1.0));
        cover = max(cover, clamp(0.5 - (length(spot - direction * far * 1.25) - drop * 0.35) / soft, 0.0, 1.0));
    }
    return finished(look.color.rgb, cover * fade * 0.9);
}
