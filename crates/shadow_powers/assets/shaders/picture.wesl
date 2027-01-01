import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import shaders::shared::speckle;

struct FinishLook {
    shadow_tint: vec3<f32>,
    exposure: f32,
    light_tint: vec3<f32>,
    contrast: f32,
    glow_tint: vec3<f32>,
    saturation: f32,
    ray_color: vec3<f32>,
    vignette: f32,
    flash: vec3<f32>,
    shimmer: f32,
    sun_place: vec2<f32>,
    glow_threshold: f32,
    clock_seconds: f32,
    picture_range: f32,
    width_to_height: f32,
}

const GLOW_SOFTNESS: f32 = 0.35;
const SPREAD_SHARE: f32 = 0.85;
const RAY_STEPS: i32 = 14;
const RAY_REACH: f32 = 0.55;
const SHOULDER_START: f32 = 0.72;

@group(0) @binding(0) var<uniform> look: FinishLook;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var source: texture_2d<f32>;
@if(FINISHES)
@group(0) @binding(3) var glow: texture_2d<f32>;
@if(FINISHES)
@group(0) @binding(4) var rays: texture_2d<f32>;

fn brightness_of(color: vec3<f32>) -> f32 {
    return dot(color, vec3(0.2126, 0.7152, 0.0722));
}

fn seen(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(source, smooth_sampler, uv, 0.0);
}

fn four_around(uv: vec2<f32>, reach: f32) -> vec4<f32> {
    let step = reach / vec2<f32>(textureDimensions(source));
    return (seen(uv + step * vec2(-1.0, -1.0)) + seen(uv + step * vec2(1.0, -1.0)) + seen(uv + step * vec2(-1.0, 1.0)) + seen(uv + step)) * 0.25;
}

// Four samples between the pixels cover all sixteen, so small sparks do not flicker.
@fragment
fn gather(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let color = four_around(in.uv, 1.0).rgb * look.picture_range;
    let shine = max(color.r, max(color.g, color.b));
    let over = smoothstep(look.glow_threshold - GLOW_SOFTNESS, look.glow_threshold + GLOW_SOFTNESS, shine);
    return vec4(color * over, 1.0);
}

@fragment
fn shrink(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    return vec4(four_around(in.uv, 1.0).rgb * 0.5 + seen(in.uv).rgb * 0.5, 1.0);
}

@fragment
fn spread(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    return vec4((four_around(in.uv, 0.75).rgb * 0.6 + four_around(in.uv, 1.6).rgb * 0.4) * SPREAD_SHARE, 1.0);
}

// Only open sky lets the sun through: everything else carries cover in its alpha.
@fragment
fn catch_sun(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let sky = four_around(in.uv, 2.0);
    let way = (in.uv - look.sun_place) * vec2(look.width_to_height, 1.0);
    let nearness = 1.0 - smoothstep(0.0, 0.75, length(way));
    return vec4((1.0 - sky.a) * brightness_of(sky.rgb) * look.picture_range * nearness);
}

@fragment
fn stretch_sun(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let step = (look.sun_place - in.uv) * RAY_REACH / f32(RAY_STEPS);
    var place = in.uv + step * (speckle(in.position.xy) + 0.5);
    var light = 0.0;
    var strength = 1.0;
    for (var index = 0; index < RAY_STEPS; index++) {
        light += seen(place).r * strength;
        strength *= 0.93;
        place += step;
    }
    return vec4(light / f32(RAY_STEPS) * 1.5);
}

@if(FINISHES)
fn sharp_edges_smoothed(uv: vec2<f32>, middle: vec3<f32>) -> vec3<f32> {
    let step = 1.0 / vec2<f32>(textureDimensions(source));
    let north = sqrt(brightness_of(seen(uv + step * vec2(0.0, -1.0)).rgb));
    let south = sqrt(brightness_of(seen(uv + step * vec2(0.0, 1.0)).rgb));
    let west = sqrt(brightness_of(seen(uv + step * vec2(-1.0, 0.0)).rgb));
    let east = sqrt(brightness_of(seen(uv + step * vec2(1.0, 0.0)).rgb));
    let here = sqrt(brightness_of(middle));
    let darkest = min(here, min(min(north, south), min(west, east)));
    let brightest = max(here, max(max(north, south), max(west, east)));
    if brightest - darkest < max(0.04, brightest * 0.14) {
        return middle;
    }
    var along = vec2(south - north, west - east);
    along /= max(min(abs(along.x), abs(along.y)) + 0.02, 0.06);
    along = clamp(along, vec2(-6.0), vec2(6.0)) * step;
    let near = 0.5 * (seen(uv + along * (1.0 / 3.0 - 0.5)).rgb + seen(uv + along * (2.0 / 3.0 - 0.5)).rgb);
    let wide = near * 0.5 + 0.25 * (seen(uv - along * 0.5).rgb + seen(uv + along * 0.5).rgb);
    let wide_brightness = sqrt(brightness_of(wide));
    return select(wide, near, wide_brightness < darkest || wide_brightness > brightest);
}

// Bright light rolls off instead of being cut, so strong colours keep their shade.
fn rolled_off(color: vec3<f32>) -> vec3<f32> {
    let over = max(color - SHOULDER_START, vec3(0.0)) / (1.0 - SHOULDER_START);
    let peak = max(color.r, max(color.g, color.b));
    let rolled = min(color, vec3(SHOULDER_START)) + (1.0 - SHOULDER_START) * (1.0 - exp(-over));
    return mix(rolled, vec3(1.0), smoothstep(1.3, 4.5, peak) * 0.6);
}

@if(FINISHES)
@fragment
fn finish(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    var uv = in.uv;
    if look.shimmer > 0.0 {
        let air = min(1.0 - seen(uv).a, 0.15) / 0.15;
        let wave = sin(uv.y * 190.0 - look.clock_seconds * 5.0 + sin(uv.x * 37.0 + look.clock_seconds) * 2.0);
        uv.x += wave * air * look.shimmer;
    }
    var color = seen(uv).rgb;
@if(SMOOTHS_EDGES)
    color = sharp_edges_smoothed(uv, color);
    color *= look.picture_range * look.exposure;
    color += textureSampleLevel(glow, smooth_sampler, uv, 0.0).rgb * look.glow_tint;
    color += textureSampleLevel(rays, smooth_sampler, uv, 0.0).r * look.ray_color;
    color = rolled_off(color);
    let light = brightness_of(color);
    color *= mix(look.shadow_tint, look.light_tint, smoothstep(0.0, 0.5, light));
    color = max(mix(vec3(light), color, look.saturation), vec3(0.0));
    let even = sqrt(color);
    color = mix(even, even * even * (3.0 - 2.0 * even), look.contrast);
    color *= color;
    let from_middle = (in.uv - 0.5) * vec2(1.0, 0.85);
    color *= 1.0 - look.vignette * smoothstep(0.1, 0.55, dot(from_middle, from_middle) * 1.6);
    color += look.flash * (0.25 + color);
    return vec4(color + speckle(in.position.xy) * (0.0003 + sqrt(color) * 0.006), 1.0);
}
