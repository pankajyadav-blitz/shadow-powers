import bevy_ui_render::ui_vertex_output::UiVertexOutput;
import shaders::menu_shared::{TAU, Sheet, box_distance, chance, finished, grey_of, over, overlaid, seen_at, to_stored};

struct Wash {
    start: vec4<f32>,
    end: vec4<f32>,
    shape: vec4<f32>,
    span: vec4<f32>,
}

// Keep in step with `PaintedLook` in painting.rs. All lengths are in rem.
struct Look {
    size: vec4<f32>,
    margin: vec4<f32>,
    fill: vec4<f32>,
    tile: vec4<f32>,
    place: vec4<f32>,
    focus: vec4<f32>,
    light: vec4<f32>,
    fade: vec4<f32>,
    cast_shape: vec4<f32>,
    cast_color: vec4<f32>,
    drop_shape: vec4<f32>,
    drop_color: vec4<f32>,
    dusk: vec4<f32>,
    washes: array<Wash, 4>,
    line_colors: array<vec4<f32>, 3>,
    line_places: array<vec4<f32>, 3>,
    sheet: Sheet,
}

@group(1) @binding(0) var<uniform> look: Look;
@group(1) @binding(1) var tile_picture: texture_2d<f32>;
@group(1) @binding(2) var tile_sampler: sampler;
@group(1) @binding(3) var picture: texture_2d<f32>;
@group(1) @binding(4) var picture_sampler: sampler;

const PLAIN_TILE: f32 = 1.0;
const COVERS: f32 = 1.0;
const FITS: f32 = 2.0;
const HAS_HEIGHT: f32 = 3.0;
const HAS_WIDTH: f32 = 4.0;
const IS_BRUSH: f32 = 5.0;
// A wide shadow needs more looks at the picture, otherwise its edge has steps.
const SHADOW_TAPS: i32 = 10;
const WIDE_SHADOW: f32 = 1.5;
const WIDE_SHADOW_TAPS: i32 = 26;

// Left, top, width and height of the whole picture.
fn picture_box(size: vec2<f32>) -> vec4<f32> {
    let pixels = vec2<f32>(textureDimensions(picture));
    let given = pixels.x / pixels.y;
    let mode = look.place.x;
    if mode == HAS_HEIGHT || mode == HAS_WIDTH {
        let tall = select(look.place.w / given, look.place.w, mode == HAS_HEIGHT);
        return vec4(look.place.y - tall * given * 0.5, look.place.z, tall * given, tall);
    }
    let room = size * look.place.yz;
    let is_wider = room.x / room.y > given;
    let tall = select(room.y, room.x / given, is_wider == (mode == COVERS)) * look.place.w;
    let whole = vec2(tall * given, tall);
    return vec4((size - whole) * look.focus.xy, whole);
}

fn painting_at(local: vec2<f32>, frame: vec4<f32>) -> vec4<f32> {
    var place = (local - frame.xy) / frame.zw;
    let inside = select(0.0, 1.0, all(place >= vec2(0.0)) && all(place <= vec2(1.0)));
    if look.light.w < 0.0 {
        place.x = 1.0 - place.x;
    }
    let shown = textureSampleLevel(picture, picture_sampler, place, 0.0);
    return vec4(shown.rgb, shown.a * inside);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let size = look.size.xy;
    var local = in.uv * (size + look.margin.xy + look.margin.zw) - look.margin.xy;
    if look.sheet.eye.w > 0.0 {
        local = seen_at(look.sheet, local, 0.0);
    }
    let uv = local / size;
    let distance = box_distance(local, size, look.size.z);
    let softness = max(fwidth(distance), 0.0001);
    let inside = clamp(0.5 - distance / softness, 0.0, 1.0);
    let tile_place = (local - size * 0.5) / look.tile.x + look.tile.zw + 0.5;
    let tile_x = dpdx(tile_place);
    let tile_y = dpdy(tile_place);

    if look.place.x == IS_BRUSH {
        let mark = textureSampleLevel(picture, picture_sampler, uv, 0.0).a * (1.0 - smoothstep(look.place.y - 0.015, look.place.y, uv.x * 0.985));
        return finished(look.fill.rgb, look.fill.a * mark * inside);
    }

    var paint = look.fill;
    if look.tile.y > 0.0 {
        let ratio = vec2<f32>(textureDimensions(tile_picture));
        let stretch = vec2(1.0, ratio.x / ratio.y);
        let tile = to_stored(textureSampleGrad(tile_picture, tile_sampler, tile_place * stretch, tile_x * stretch, tile_y * stretch).rgb);
        if look.tile.y == PLAIN_TILE {
            paint = over(paint, tile, 1.0);
        } else {
            paint = vec4(overlaid(paint.rgb, tile), paint.a);
        }
    }

    var drop = 0.0;
    if look.place.x > 0.0 {
        let frame = picture_box(size);
        let shown = painting_at(local, frame);
        var color = to_stored(shown.rgb);
        color = mix(vec3(grey_of(color)), color, look.light.y) * look.light.x;
        var cover = shown.a * look.light.z;
        let high = (local.y - frame.y) / frame.w;
        if look.fade.y > look.fade.x {
            cover *= 1.0 - smoothstep(look.fade.x, look.fade.y, high);
        }
        if look.drop_color.a > 0.0 {
            let taps = select(SHADOW_TAPS, WIDE_SHADOW_TAPS, look.drop_shape.z > WIDE_SHADOW);
            let start = TAU * chance(floor(in.position.xy));
            for (var tap = 0; tap < taps; tap += 1) {
                let turn = start + f32(tap) * 2.3999632;
                let away = sqrt((f32(tap) + 0.5) / f32(taps)) * look.drop_shape.z;
                drop += painting_at(local - look.drop_shape.xy + vec2(cos(turn), sin(turn)) * away, frame).a;
            }
            drop *= look.drop_color.a * look.light.z / f32(taps);
            paint = over(paint, look.drop_color.rgb, drop);
        }
        paint = over(paint, color, cover);
    }

    for (var number = 0; number < 4; number += 1) {
        let wash = look.washes[number];
        if wash.start.a + wash.end.a <= 0.0 {
            continue;
        }
        var along = dot(uv, wash.shape.xy) + wash.shape.z;
        if wash.span.z == 1.0 {
            along = length((uv - wash.shape.xy) / wash.shape.zw);
        }
        let share = clamp((along - wash.span.x) / (wash.span.y - wash.span.x), 0.0, 1.0);
        let cover = mix(wash.start.a, wash.end.a, share);
        let color = mix(wash.start.rgb * wash.start.a, wash.end.rgb * wash.end.a, share) / max(cover, 0.0001);
        paint = over(paint, color, cover);
    }

    if look.dusk.y > 0.0 {
        let edge = distance + look.dusk.z;
        let deep = clamp(1.0 + edge / look.dusk.y, 0.0, 1.0);
        paint = over(paint, vec3(0.0), deep * deep * look.dusk.x * step(edge, 0.0));
    }
    for (var number = 0; number < 3; number += 1) {
        let place = look.line_places[number];
        if place.y > 0.0 {
            let on_line = clamp(0.5 + (place.y * 0.5 - abs(distance + place.x + place.y * 0.5)) / softness, 0.0, 1.0);
            paint = over(paint, look.line_colors[number].rgb, look.line_colors[number].a * on_line);
        }
    }

    let grey = vec3(grey_of(paint.rgb));
    var whole = vec4(mix(grey, paint.rgb, look.dusk.w) * look.fade.z, paint.a * inside);
    if look.cast_color.a > 0.0 {
        let beside = box_distance(local - look.cast_shape.xy, size + vec2(look.cast_shape.w * 2.0), look.size.z) ;
        let veil = 1.0 - smoothstep(-look.cast_shape.z, look.cast_shape.z, beside);
        whole = over(vec4(look.cast_color.rgb, look.cast_color.a * veil * (1.0 - inside)), whole.rgb, whole.a);
    }
    whole.a *= look.size.w;
    if whole.a <= 0.002 {
        discard;
    }
    return finished(whole.rgb, whole.a);
}
