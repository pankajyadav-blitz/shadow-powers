import bevy_ui_render::ui_vertex_output::UiVertexOutput;

// The old page falls apart along a line; `low` and `high` are where that line meets the bottom and the top.
struct Look { size: vec2<f32>, low: f32, high: f32, age_seconds: f32, slash_seconds: f32, cut_seconds: f32, unused: f32 }

@group(1) @binding(0) var<uniform> look: Look;
@group(1) @binding(1) var old_page: texture_2d<f32>;
@group(1) @binding(2) var page_sampler: sampler;

const SLIP: f32 = 0.9;
const TURN: f32 = 0.0872665;

fn beside_line(spot: vec2<f32>, foot: vec2<f32>, way: vec2<f32>) -> f32 {
    return (spot.x - foot.x) * -way.y + (spot.y - foot.y) * way.x;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let spot = in.uv * look.size;
    let foot = vec2(look.low * look.size.x, look.size.y);
    let top = vec2(look.high * look.size.x, 0.0);
    let long = distance(foot, top);
    let way = (top - foot) / long;
    let share = look.age_seconds / look.cut_seconds;
    let slip = smoothstep(0.14, 0.3, share) * SLIP;
    let fly = pow(clamp((share - 0.3) / 0.7, 0.0, 1.0), 2.1);
    var color = vec4(0.0);
    for (var half = 0; half < 2; half += 1) {
        let side = f32(half) * 2.0 - 1.0;
        let slipped = -side * way * slip;
        let moved = mix(slipped, side * vec2(look.size.x * 0.78, look.size.y * 0.16), fly);
        let angle = -side * TURN * fly;
        let middle = spot - moved - look.size * 0.5;
        let old = vec2(middle.x * cos(angle) - middle.y * sin(angle), middle.x * sin(angle) + middle.y * cos(angle)) + look.size * 0.5;
        let beside = beside_line(old, foot, way) * side;
        if beside < 0.0 || any(old < vec2(0.0)) || any(old > look.size) {
            continue;
        }
        let edge = 1.0 - clamp(beside / 0.75, 0.0, 1.0);
        let page = textureSampleLevel(old_page, page_sampler, old / look.size, 0.0).rgb;
        let bright = smoothstep(0.02, 0.1, look.age_seconds);
        color = vec4(mix(mix(page, vec3(0.74, 0.35, 0.07), edge * edge * 0.6 * bright), vec3(1.0, 0.9, 0.62), pow(edge, 9.0) * bright), 1.0);
    }

    let along = dot(spot - foot, way) / long / 1.02;
    let tip = min(1.0, look.age_seconds / look.slash_seconds);
    let tail = max(0.0, (look.age_seconds - 0.06) / 0.2);
    let light = 1.0 - clamp((look.age_seconds - look.slash_seconds) / 0.17, 0.0, 1.0);
    if light > 0.0 && along > tail && along < tip {
        let swell = 1.0 - pow(abs(2.0 * (along - tail) / max(tip - tail, 0.001) - 1.0), 2.0);
        let away = abs(beside_line(spot, foot, way));
        let warm = 1.0 - smoothstep(0.2, 0.75, away / max(swell, 0.01));
        let white = 1.0 - smoothstep(0.12, 0.24, away / max(swell, 0.01));
        color = vec4(mix(color.rgb, vec3(0.74, 0.3, 0.045), warm * light * 0.6), max(color.a, warm * light * 0.4));
        color = vec4(mix(color.rgb, vec3(1.0, 0.92, 0.72), white * light), max(color.a, white * light));
    }
    if color.a <= 0.002 {
        discard;
    }
    return color;
}
