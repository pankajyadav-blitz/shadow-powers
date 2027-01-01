// Colours are mixed the way the design was drawn: as they are stored, not as light.
const TAU: f32 = 6.2831853;

fn to_linear(color: vec3<f32>) -> vec3<f32> {
    let c = clamp(color, vec3(0.0), vec3(1.0));
    return select(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045));
}

fn to_stored(color: vec3<f32>) -> vec3<f32> {
    let c = clamp(color, vec3(0.0), vec3(1.0));
    return select(1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3(0.0031308));
}

// The window mixes light, not stored colours, so a dark veil needs more cover and a bright one less.
fn finished(color: vec3<f32>, cover: f32) -> vec4<f32> {
    let light = dot(clamp(color, vec3(0.0), vec3(1.0)), vec3(0.299, 0.587, 0.114));
    let a = clamp(cover, 0.0, 1.0);
    let as_dark = 1.0 - pow(1.0 - a, 2.2);
    let as_bright = pow(a, 2.2);
    return vec4(to_linear(color), mix(as_dark, as_bright, smoothstep(0.0, 1.0, light)));
}

fn over(below: vec4<f32>, color: vec3<f32>, cover: f32) -> vec4<f32> {
    let a = cover + below.a * (1.0 - cover);
    return vec4((color * cover + below.rgb * below.a * (1.0 - cover)) / max(a, 0.0001), a);
}

fn overlaid(below: vec3<f32>, above: vec3<f32>) -> vec3<f32> {
    return select(1.0 - 2.0 * (1.0 - below) * (1.0 - above), 2.0 * below * above, below <= vec3(0.5));
}

fn box_distance(spot: vec2<f32>, size: vec2<f32>, radius: f32) -> f32 {
    let r = min(radius, min(size.x, size.y) * 0.5);
    let q = abs(spot - size * 0.5) - size * 0.5 + r;
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn chance(seed: vec2<f32>) -> f32 {
    return fract(sin(dot(seed, vec2(127.1, 311.7))) * 43758.5453);
}

fn chances(seed: vec2<f32>) -> vec2<f32> {
    return fract(sin(vec2(dot(seed, vec2(127.1, 311.7)), dot(seed, vec2(269.5, 183.3)))) * 43758.5453);
}

// Where the line of sight through a point of the picture meets a turned sheet that lies `height` above its own ground.
struct Sheet {
    eye: vec4<f32>,
    origin: vec4<f32>,
    across: vec4<f32>,
    down: vec4<f32>,
}

fn seen_at(sheet: Sheet, spot: vec2<f32>, height: f32) -> vec2<f32> {
    let way = sheet.origin.xyz + sheet.across.xyz * spot.x + sheet.down.xyz * spot.y - sheet.eye.xyz;
    let share = (height - sheet.eye.z) / select(way.z, -0.0001, abs(way.z) < 0.0001);
    return sheet.eye.xy + way.xy * share;
}

fn grey_of(color: vec3<f32>) -> f32 {
    return dot(color, vec3(0.299, 0.587, 0.114));
}
