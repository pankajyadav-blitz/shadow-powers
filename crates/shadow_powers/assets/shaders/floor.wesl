import bevy_pbr::render::mesh_view_bindings::{globals, view};
import bevy_pbr::render::forward_io::VertexOutput;
import shaders::shared::{speckle, stored};

const LIMBS_PER_WARRIOR: i32 = 16;
const WARRIOR_REACH: f32 = 2.1;
const GRAIN_TILE: f32 = 1.7;
const PUDDLE_TILE: f32 = 9.0;
const GRAIN_DARKNESS: f32 = 0.75;
const GRAIN_RELIEF: f32 = 0.5;
const LAMP_LIMIT: f32 = 0.4;
const SHINE: f32 = 0.5;
const CONTACT_DARKNESS: f32 = 0.5;
const CONTACT_REACH: f32 = 0.3;
const SKY_BLUR: f32 = 3.0;
const LOWEST_SKY_DEGREES: f32 = 14.0;
const SKY_DEGREES: f32 = 104.0;

struct FloorLook {
    sun: vec3<f32>,
    brightness: f32,
    sun_color: vec3<f32>,
    shadow_strength: f32,
    light_count: u32,
    wetness: f32,
    ripples: f32,
    sky_height_share: f32,
    warriors: array<vec4<f32>, 4>,
    limb_starts: array<vec4<f32>, 64>,
    limb_ends: array<vec4<f32>, 64>,
    light_places: array<vec4<f32>, 8>,
    light_colors: array<vec4<f32>, 8>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: FloorLook;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var picture_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var grain_picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var grain_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var sky: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var sky_sampler: sampler;

// How much of a ray one limb hides from this floor point: closest distance between the ray and the limb.
fn hidden_by_limb(place: vec3<f32>, ray: vec3<f32>, start: vec4<f32>, end: vec4<f32>) -> f32 {
    let along = end.xyz - start.xyz;
    let from_start = place - start.xyz;
    let ray_along = dot(ray, along);
    let length_squared = max(dot(along, along), 1e-5);
    let ray_from = dot(ray, from_start);
    let limb_from = dot(along, from_start);
    let spread = max(length_squared - ray_along * ray_along, 1e-5);
    let share = clamp((limb_from - ray_along * ray_from) / spread, 0.0, 1.0);
    let ray_distance = max(ray_along * share - ray_from, 0.0);
    let nearest = from_start + ray * ray_distance - along * share;
    let softness = 0.025 + ray_distance * 0.05;
    return 1.0 - smoothstep(start.w - softness, start.w + softness, length(nearest));
}

fn is_out_of_reach(place: vec3<f32>, ray: vec3<f32>, warrior: i32) -> bool {
    let from_warrior = place - look.warriors[warrior].xyz;
    let ray_distance = max(-dot(ray, from_warrior), 0.0);
    return look.warriors[warrior].w < 1.0 || length(from_warrior + ray * ray_distance) > WARRIOR_REACH;
}

fn light_along(place: vec3<f32>, ray: vec3<f32>) -> f32 {
    var light = 1.0;
    for (var warrior = 0; warrior < 4; warrior++) {
        if is_out_of_reach(place, ray, warrior) {
            continue;
        }
        let first = warrior * LIMBS_PER_WARRIOR;
        for (var limb = first; limb < first + i32(look.warriors[warrior].w); limb++) {
            light *= 1.0 - hidden_by_limb(place, ray, look.limb_starts[limb], look.limb_ends[limb]);
        }
    }
    return light;
}

// The closer a foot or a lying body is to the floor, the less of the sky reaches the stone below.
fn open_sky_at(place: vec3<f32>) -> f32 {
    var open = 1.0;
    for (var warrior = 0; warrior < 4; warrior++) {
        let from_warrior = place - look.warriors[warrior].xyz;
        if look.warriors[warrior].w < 1.0 || length(from_warrior.xz) > WARRIOR_REACH {
            continue;
        }
        let first = warrior * LIMBS_PER_WARRIOR;
        for (var limb = first; limb < first + i32(look.warriors[warrior].w); limb++) {
            let start = look.limb_starts[limb];
            let along = look.limb_ends[limb].xyz - start.xyz;
            let share = clamp(dot(place - start.xyz, along) / max(dot(along, along), 1e-5), 0.0, 1.0);
            let gap = length(place - start.xyz - along * share) - start.w;
            let nearness = 1.0 - smoothstep(0.0, CONTACT_REACH, gap);
            open *= 1.0 - CONTACT_DARKNESS * nearness * nearness;
        }
        open *= 1.0 - 0.22 * (1.0 - smoothstep(0.1, 0.9, length(from_warrior.xz)));
    }
    return open;
}

fn sky_toward(way: vec3<f32>) -> vec3<f32> {
    let around = 1.0 - atan2(way.x, way.z) / 6.2831853;
    let down = 1.0 - (degrees(asin(clamp(way.y, 0.0, 1.0))) + LOWEST_SKY_DEGREES) / SKY_DEGREES;
    return textureSampleLevel(sky, sky_sampler, vec2(fract(around), down * look.sky_height_share), SKY_BLUR).rgb;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let place = in.world_position.xyz;
    let painted = textureSample(picture, picture_sampler, in.uv).rgb;
    let coarse = textureSample(grain_picture, grain_sampler, place.xz / GRAIN_TILE);
    let fine = textureSample(grain_picture, grain_sampler, vec2(place.x * 0.8 - place.z * 0.6, place.x * 0.6 + place.z * 0.8) / (GRAIN_TILE * 0.23));
    let pools = textureSample(grain_picture, grain_sampler, place.xz / PUDDLE_TILE).a;
    let height = (coarse.b - 0.5) + (fine.b - 0.5) * 0.7;
    let slope = (coarse.rg - 0.5) * 2.0 + (fine.rg - 0.5) * 1.4;
    let to_eye = normalize(view.world_position - place);
    let sunlight = light_along(place, look.sun);
    let open_sky = open_sky_at(place);
    let lit = (1.0 - look.shadow_strength * (1.0 - sunlight)) * open_sky;
    let sunward = normalize(look.sun.xz + vec2(1e-4));
    let wet = look.wetness * mix(0.3, 1.0, smoothstep(0.5, 0.62, pools - height * 0.12));
    let dryness = 1.0 - 0.75 * wet;
    let relief = 1.0 + (height * GRAIN_DARKNESS - dot(slope, sunward) * GRAIN_RELIEF) * dryness;
    var brightness = vec3(look.brightness * lit * relief * (0.93 + 0.14 * pools) * (1.0 - 0.3 * wet));
    let ripple = look.ripples * vec2(sin(place.x * 31.0 + globals.time * 9.0 + pools * 20.0), sin(place.z * 29.0 - globals.time * 8.0 + pools * 17.0));
    let roughness = mix(0.1, 0.022, wet);
    let normal = normalize(vec3(-slope.x * roughness + ripple.x * 0.012, 1.0, -slope.y * roughness + ripple.y * 0.012));
    let mirrored = reflect(-to_eye, normal);
    let shallow = pow(1.0 - clamp(to_eye.y, 0.0, 1.0), 3.0);
    var lamps = vec3(0.0);
    var glints = vec3(0.0);
    for (var index = 0u; index < look.light_count; index++) {
        let light = look.light_places[index];
        let color = look.light_colors[index].rgb * light.w;
        let gap = light.xyz - place;
        let gap_squared = dot(gap, gap);
        let relief_to_light = 1.0 + (height * GRAIN_DARKNESS - dot(slope, gap.xz) / (0.3 + sqrt(gap_squared)) * GRAIN_RELIEF) * dryness;
        lamps += color * relief_to_light * open_sky / (0.6 + gap_squared);
        glints += color * pow(max(dot(mirrored, gap) / sqrt(gap_squared + 1e-4), 0.0), 50.0) / (3.0 + gap_squared);
    }
    // Close to a fire the stone gets brighter and brighter, but never so bright that its pattern is gone.
    let paleness = max(painted.r, max(painted.g, painted.b));
    brightness += lamps / (1.0 + max(lamps.r, max(lamps.g, lamps.b)) * (LAMP_LIMIT + paleness));
    glints /= 1.0 + max(glints.r, max(glints.g, glints.b));
    // Worn stone mirrors a little of the sun or moon, most of all when one looks along the floor.
    let halfway = normalize(to_eye + look.sun);
    let shine = pow(max(dot(normal, halfway), 0.0), mix(42.0, 160.0, wet)) * (0.25 + shallow) * SHINE * (1.0 + 2.5 * wet) * sunlight;
    var color = painted * brightness + sqrt(painted) * look.sun_color * shine * look.brightness;
    if wet > 0.02 {
        let way = vec3(mirrored.x, max(mirrored.y, 0.02), mirrored.z);
        let reflected = sky_toward(way) * light_along(place, normalize(way)) * look.brightness + glints;
        color = mix(color, reflected, wet * (0.1 + 0.7 * shallow));
    }
    return vec4(stored(color) + speckle(in.position.xy) * 0.003, 1.0);
}
