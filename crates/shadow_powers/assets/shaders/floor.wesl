import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::forward_io::VertexOutput;

const LIMBS_PER_WARRIOR: i32 = 16;
const WARRIOR_REACH: f32 = 2.1;
const GRAIN_LAYERS: i32 = 5;
const GRAIN_WIDTHS: array<f32, 5> = array(0.55, 0.19, 0.07, 0.028, 0.011);
const GRAIN_SHARES: array<f32, 5> = array(0.3, 0.24, 0.26, 0.26, 0.22);
const GRAIN_DARKNESS: f32 = 0.42;
const GRAIN_RELIEF: f32 = 0.3;
const SHINE: f32 = 0.55;

struct FloorLook {
    sun: vec3<f32>,
    brightness: f32,
    shadow_strength: f32,
    light_count: u32,
    warriors: array<vec4<f32>, 4>,
    limb_starts: array<vec4<f32>, 64>,
    limb_ends: array<vec4<f32>, 64>,
    light_places: array<vec4<f32>, 8>,
    light_colors: array<vec4<f32>, 8>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: FloorLook;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var picture_sampler: sampler;

// How much of the sun one limb hides from this floor point: closest distance between the sun ray and the limb.
fn hidden_by_limb(place: vec3<f32>, start: vec4<f32>, end: vec4<f32>) -> f32 {
    let along = end.xyz - start.xyz;
    let from_start = place - start.xyz;
    let ray_along = dot(look.sun, along);
    let length_squared = max(dot(along, along), 1e-5);
    let ray_from = dot(look.sun, from_start);
    let limb_from = dot(along, from_start);
    let spread = max(length_squared - ray_along * ray_along, 1e-5);
    let share = clamp((limb_from - ray_along * ray_from) / spread, 0.0, 1.0);
    let ray_distance = max(ray_along * share - ray_from, 0.0);
    let nearest = from_start + look.sun * ray_distance - along * share;
    let softness = 0.025 + ray_distance * 0.05;
    return 1.0 - smoothstep(start.w - softness, start.w + softness, length(nearest));
}

fn sunlight_at(place: vec3<f32>) -> f32 {
    var sunlight = 1.0;
    for (var warrior = 0; warrior < 4; warrior++) {
        let from_warrior = place - look.warriors[warrior].xyz;
        let ray_distance = max(-dot(look.sun, from_warrior), 0.0);
        let limb_count = i32(look.warriors[warrior].w);
        if limb_count == 0 || length(from_warrior + look.sun * ray_distance) > WARRIOR_REACH {
            continue;
        }
        let first = warrior * LIMBS_PER_WARRIOR;
        for (var limb = first; limb < first + limb_count; limb++) {
            sunlight *= 1.0 - hidden_by_limb(place, look.limb_starts[limb], look.limb_ends[limb]);
        }
        let contact = length(vec2(from_warrior.x, from_warrior.z));
        sunlight *= 1.0 - 0.35 * (1.0 - smoothstep(0.1, 0.75, contact));
    }
    return sunlight;
}

fn chance_at(corner: vec2<i32>) -> f32 {
    var mixed = (bitcast<u32>(corner.x) * 1597334677u) ^ (bitcast<u32>(corner.y) * 3812015801u);
    mixed = (mixed ^ (mixed >> 15u)) * 2246822519u;
    return f32((mixed ^ (mixed >> 13u)) >> 8u) / 16777215.0;
}

// Height of rough stone and how it rises along x and z.
fn stone_grain(place: vec2<f32>) -> vec3<f32> {
    let corner = vec2<i32>(floor(place));
    let inside = fract(place);
    let blend = inside * inside * (3.0 - 2.0 * inside);
    let rise = 6.0 * inside * (1.0 - inside);
    let a = chance_at(corner);
    let b = chance_at(corner + vec2(1, 0));
    let c = chance_at(corner + vec2(0, 1));
    let d = chance_at(corner + vec2(1, 1));
    let twist = a - b - c + d;
    return vec3(
        a + (b - a) * blend.x + (c - a) * blend.y + twist * blend.x * blend.y,
        rise.x * (b - a + twist * blend.y),
        rise.y * (c - a + twist * blend.x),
    );
}

// The picture has one point every 6 mm. Close to the camera the grain adds what is finer, and it fades before it could shimmer.
fn grain_at(place: vec2<f32>, pixel_size: f32) -> vec3<f32> {
    var grain = vec3(0.0);
    var turned = place;
    for (var layer = 0; layer < GRAIN_LAYERS; layer++) {
        let width = GRAIN_WIDTHS[layer];
        let share = GRAIN_SHARES[layer] * (1.0 - smoothstep(0.2, 0.6, pixel_size / width));
        if share > 0.0 {
            let layer_grain = stone_grain(turned / width) - vec3(0.5, 0.0, 0.0);
            grain += layer_grain * share;
        }
        turned = vec2(turned.x * 0.8 - turned.y * 0.6, turned.x * 0.6 + turned.y * 0.8);
    }
    return grain;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let place = in.world_position.xyz;
    let painted = textureSample(picture, picture_sampler, in.uv);
    let pixel_size = max(length(dpdx(place.xz)), length(dpdy(place.xz)));
    let grain = grain_at(place.xz, pixel_size);
    let sunlight = 1.0 - look.shadow_strength * (1.0 - sunlight_at(place));
    let sunward = normalize(look.sun.xz + vec2(1e-4));
    let relief = 1.0 + grain.x * GRAIN_DARKNESS - dot(grain.yz, sunward) * GRAIN_RELIEF;
    var brightness = vec3(look.brightness * sunlight * relief);
    for (var index = 0u; index < look.light_count; index++) {
        let light = look.light_places[index];
        let gap = light.xyz - place;
        let relief_to_light = 1.0 + grain.x * GRAIN_DARKNESS - dot(grain.yz, gap.xz) / (0.3 + length(gap)) * GRAIN_RELIEF;
        brightness += look.light_colors[index].rgb * light.w * relief_to_light / (0.6 + dot(gap, gap));
    }
    // Worn stone mirrors a little of the sun or moon, most of all when one looks along the floor.
    let to_eye = normalize(view.world_position - place);
    let normal = normalize(vec3(-grain.y * 0.11, 1.0, -grain.z * 0.11));
    let halfway = normalize(to_eye + look.sun);
    let shallow = pow(1.0 - clamp(to_eye.y, 0.0, 1.0), 3.0);
    let shine = pow(max(dot(normal, halfway), 0.0), 42.0) * (0.25 + shallow) * SHINE * sunlight;
    return vec4(painted.rgb * brightness + sqrt(painted.rgb) * shine * look.brightness, 1.0);
}
