import bevy_pbr::render::forward_io::VertexOutput;

const LIMBS_PER_WARRIOR: i32 = 16;
const WARRIOR_REACH: f32 = 2.1;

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

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let place = in.world_position.xyz;
    let painted = textureSample(picture, picture_sampler, in.uv);
    var brightness = vec3(look.brightness * (1.0 - look.shadow_strength * (1.0 - sunlight_at(place))));
    for (var index = 0u; index < look.light_count; index++) {
        let light = look.light_places[index];
        let gap = light.xyz - place;
        brightness += look.light_colors[index].rgb * light.w / (0.6 + dot(gap, gap));
    }
    return vec4(painted.rgb * brightness, 1.0);
}
