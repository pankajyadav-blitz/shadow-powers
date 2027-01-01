import bevy_ui_render::ui_vertex_output::UiVertexOutput;
import shaders::menu_shared::{finished, over};

struct Look { size: vec2<f32>, offset: f32, fights_won: f32, fight_count: f32, second_part: f32, unused_a: f32, unused_b: f32 }

@group(1) @binding(0) var<uniform> look: Look;

// Keep in step with `spot_of` in story_map.rs.
fn stop(fight: f32) -> vec2<f32> {
    return vec2(7.0 + fight * 10.5 + select(0.0, 5.0, fight >= look.second_part), 6.2 + sin(fight * 1.15) * 1.9);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let spot = vec2(in.uv.x * look.size.x + look.offset, in.uv.y * look.size.y);
    let guess = (spot.x - 7.0) / 10.5;
    var fight = clamp(floor(guess), 0.0, look.fight_count - 2.0);
    if stop(fight).x > spot.x {
        fight = max(fight - 1.0, 0.0);
    }
    let start = stop(fight);
    let to = stop(fight + 1.0);
    let share = clamp((spot.x - start.x) / (to.x - start.x), 0.0, 1.0);
    // The bends leave and reach every stop level: x(t) = 1.5t - 1.5t^2 + t^3, y(t) = 3t^2 - 2t^3.
    var t = share;
    for (var turn = 0; turn < 4; turn += 1) {
        t -= (((t - 1.5) * t + 1.5) * t - share) / ((3.0 * t - 3.0) * t + 1.5);
    }
    let y = mix(start.y, to.y, t * t * (3.0 - 2.0 * t));
    let slope = (to.y - start.y) * 6.0 * t * (1.0 - t) / ((to.x - start.x) * ((3.0 * t - 3.0) * t + 1.5));
    var away = abs(spot.y - y) / sqrt(1.0 + slope * slope);
    let last = stop(look.fight_count - 1.0);
    away = max(away, max(stop(0.0).x - spot.x, spot.x - last.x));
    let soft = look.size.x / 1900.0;
    var paint = vec4(0.227, 0.141, 0.082, 0.28 * clamp(0.5 - (away - 0.475) / soft, 0.0, 1.0));
    let dash = abs(fract(spot.x / 1.3) * 1.3 - 0.65);
    paint = over(paint, vec3(0.165, 0.102, 0.063), 0.7 * clamp(0.5 - (max(away - 0.11, dash - 0.42)) / soft, 0.0, 1.0));
    if spot.x < stop(min(look.fights_won, look.fight_count - 1.0)).x {
        paint = over(paint, vec3(0.612, 0.169, 0.102), clamp(0.5 - (away - 0.21) / soft, 0.0, 1.0));
    }
    return finished(paint.rgb, paint.a);
}
