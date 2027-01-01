import bevy_ui_render::ui_vertex_output::UiVertexOutput;
import shaders::menu_shared::{Sheet, box_distance, finished, grey_of, over, seen_at, to_stored};

// Keep in step with `CardLook` in painting.rs. The middle of the card is the origin.
struct Look {
    sheet: Sheet,
    bounds: vec4<f32>,
    lean: vec4<f32>,
    marks: vec4<f32>,
    glow: vec4<f32>,
    sill_place: vec4<f32>,
    rear_place: vec4<f32>,
    seal_place: vec4<f32>,
    padlock_place: vec4<f32>,
}

@group(1) @binding(0) var<uniform> look: Look;
@group(1) @binding(1) var brass: texture_2d<f32>;
@group(1) @binding(2) var tile_sampler: sampler;
@group(1) @binding(3) var lacquer: texture_2d<f32>;
@group(1) @binding(4) var backdrop: texture_2d<f32>;
@group(1) @binding(5) var picture_sampler: sampler;
@group(1) @binding(6) var portrait: texture_2d<f32>;
@group(1) @binding(7) var boards: texture_2d<f32>;

const SIZE: vec2<f32> = vec2(20.0, 27.0);
const PORTRAIT_PIXELS: f32 = 760.0;
const BORDER: f32 = 1.02;

fn tile(picture: texture_2d<f32>, place: vec2<f32>, width: f32) -> vec3<f32> {
    let pixels = vec2<f32>(textureDimensions(picture));
    let spot = place / vec2(width, width * pixels.y / pixels.x) + 0.5;
    return to_stored(textureSampleLevel(picture, tile_sampler, spot, 0.0).rgb);
}

fn board(place: vec4<f32>, spot: vec2<f32>) -> vec4<f32> {
    let shown = textureSampleLevel(boards, picture_sampler, place.xy + spot * place.zw, 0.0);
    let inside = all(spot >= vec2(0.0)) && all(spot <= vec2(1.0));
    return vec4(to_stored(shown.rgb), select(0.0, 1.0, inside && place.z > 0.0));
}

fn portrait_at(spot: vec2<f32>) -> vec4<f32> {
    let pixels = vec2<f32>(textureDimensions(portrait));
    let tall = max(27.5, 32.5 * pixels.y / PORTRAIT_PIXELS);
    let wide = tall * pixels.x / pixels.y;
    let place = vec2((spot.x - 10.0 - look.lean.x * 0.5) / wide + 0.5, (spot.y + 3.3) / tall);
    let shown = textureSampleLevel(portrait, picture_sampler, place, 0.0);
    return vec4(shown.rgb, select(0.0, shown.a, all(place >= vec2(0.0)) && all(place <= vec2(1.0))));
}

fn with_frame(spot: vec2<f32>, softness: f32) -> vec3<f32> {
    let along = dot((spot - SIZE * 0.5) / 20.0, normalize(vec2(0.88 - look.lean.x * 0.3, 0.47))) + 0.5;
    let gleam = clamp(1.0 - abs(along - 0.5 - look.lean.x * 0.22) / 0.18, 0.0, 1.0) * 0.8;
    var color = mix(tile(brass, spot - SIZE * 0.5, 15.0), vec3(1.0, 0.965, 0.847), gleam);
    let inner = spot - vec2(0.42);
    let wood = clamp(0.5 - box_distance(inner, SIZE - 0.84, 0.0) / softness, 0.0, 1.0);
    let edge = clamp(-box_distance(inner, SIZE - 0.84, 0.0) / 0.5, 0.0, 1.0);
    color = mix(color, tile(lacquer, spot - SIZE * 0.5, 40.0) * (0.35 + 0.65 * edge), wood);
    let line = box_distance(spot - vec2(BORDER), SIZE - BORDER * 2.0, 0.0);
    return mix(color, vec3(0.851, 0.663, 0.353), clamp(0.5 - (abs(line - 0.07) - 0.07) / softness, 0.0, 1.0));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let pixel = look.bounds.xy + in.uv * look.bounds.zw;
    let ground = seen_at(look.sheet, pixel, 0.0) + SIZE * 0.5;
    let softness = max(length(fwidth(ground)) * 0.7, 0.001);
    let is_front = look.sheet.eye.z > 0.0;
    let outside = box_distance(ground, SIZE, 0.35);
    let on_card = clamp(0.5 - outside / softness, 0.0, 1.0);
    let veil = 1.0 - smoothstep(-2.6, 2.6, box_distance(ground - vec2(0.0, 1.6), SIZE, 0.35));
    var whole = vec4(0.0, 0.0, 0.0, 0.75 * veil);
    if look.glow.a > 0.0 {
        whole = over(whole, look.glow.rgb, look.glow.a * (1.0 - smoothstep(0.0, 2.4, outside)));
    }

    if !is_front {
        let spot = vec2(SIZE.x - ground.x, ground.y);
        whole = over(whole, with_frame(spot, softness), on_card);
        let sheet = board(look.rear_place, (spot - vec2(BORDER)) / (SIZE - BORDER * 2.0));
        whole = over(whole, sheet.rgb, sheet.a);
        return finished(whole.rgb * look.lean.z, whole.a);
    }

    whole = over(whole, with_frame(ground, softness), on_card);
    let cloth_spot = (ground - vec2(BORDER)) / (SIZE - BORDER * 2.0);
    if all(cloth_spot >= vec2(0.0)) && all(cloth_spot <= vec2(1.0)) {
        let pixels = vec2<f32>(textureDimensions(backdrop));
        let wanted = (SIZE.x - BORDER * 2.0) / (SIZE.y - BORDER * 2.0);
        let given = pixels.x / pixels.y;
        let share = select(vec2(wanted / given, 1.0), vec2(1.0, given / wanted), wanted > given) / 1.18;
        let shift = vec2(0.5 - look.lean.x * 0.35, 0.35 - look.lean.y * 0.25);
        var cloth = to_stored(textureSampleLevel(backdrop, picture_sampler, shift * (1.0 - share) + cloth_spot * share, 0.0).rgb);
        let edge = min(min(cloth_spot.x, 1.0 - cloth_spot.x) * 18.0, min(cloth_spot.y, 1.0 - cloth_spot.y) * 25.0);
        cloth *= 1.0 - 0.62 * pow(1.0 - clamp(edge / 2.4, 0.0, 1.0), 2.0);
        cloth *= mix(1.0, 0.55, look.marks.x);
        whole = over(whole, cloth, 1.0);
    }

    let raised = (seen_at(look.sheet, pixel, 2.2) - vec2(0.0, -1.34)) / 0.985 + vec2(0.0, -1.34) + SIZE * 0.5;
    if raised.x > BORDER && raised.x < SIZE.x - BORDER && raised.y > -3.7 && raised.y < SIZE.y - BORDER {
        var shade = 0.0;
        for (var tap = 0; tap < 5; tap += 1) {
            let turn = f32(tap) * 1.2566;
            shade += portrait_at(raised - vec2(0.0, 0.5) + vec2(cos(turn), sin(turn)) * 0.6).a;
        }
        whole = over(whole, vec3(0.0), shade * 0.11 * on_card);
        let person = portrait_at(raised);
        var color = to_stored(person.rgb);
        color = mix(color, mix(vec3(grey_of(color)), color, 0.3) * 0.25, look.marks.x);
        whole = over(whole, color, person.a);
        let low = (raised.y + 3.7) / 29.68;
        let dark = clamp((low - 0.62) / 0.27, 0.0, 1.0) * 0.88;
        whole = over(whole, vec3(0.043, 0.024, 0.024), dark * step(0.0, raised.y));
    }

    let sill_middle = vec2(0.0, SIZE.y * 0.5 - 1.3 - 2.5);
    let sill_spot = (seen_at(look.sheet, pixel, 3.4) - sill_middle) / 0.975 + vec2(10.35, 2.5);
    let under_sill = 1.0 - smoothstep(-0.7, 0.9, box_distance(sill_spot - vec2(0.0, 0.5), vec2(20.7, 5.0), 0.0));
    whole = over(whole, vec3(0.0), under_sill * 0.6 * max(on_card, 0.3));
    let sill = board(look.sill_place, sill_spot / vec2(20.7, 5.0));
    whole = over(whole, sill.rgb, sill.a);

    let near = seen_at(look.sheet, pixel, 4.0) + SIZE * 0.5;
    if look.marks.y > 0.0 {
        let away = near - vec2(17.2, 0.55);
        let turned = vec2(away.x * 0.9962 + away.y * 0.0872, away.y * 0.9962 - away.x * 0.0872) + vec2(2.0, 1.1);
        let shade = 1.0 - smoothstep(-0.5, 0.7, box_distance(turned - vec2(0.0, 0.4), vec2(4.0, 2.2), 0.2));
        whole = over(whole, vec3(0.0), shade * 0.55);
        let seal = board(look.seal_place, turned / vec2(4.0, 2.2));
        whole = over(whole, seal.rgb, seal.a * look.marks.y);
    }
    if look.marks.x > 0.0 {
        let spot = (near - vec2(8.3, 9.0)) / vec2(3.4, 4.2);
        let shown = textureSampleLevel(boards, picture_sampler, look.padlock_place.xy + spot * look.padlock_place.zw, 0.0);
        let inside = all(spot >= vec2(0.0)) && all(spot <= vec2(1.0));
        let color = to_stored(shown.rgb);
        whole = over(whole, color, select(0.0, smoothstep(0.12, 0.3, max(color.r, max(color.g, color.b))), inside));
    }
    return finished(whole.rgb * look.lean.z, whole.a);
}
