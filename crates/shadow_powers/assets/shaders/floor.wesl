import bevy_pbr::render::forward_io::VertexOutput;

struct FloorLook {
    eye: vec4<f32>,
    picture_range: vec4<f32>,
    sun: vec4<f32>,
    counts: vec4<f32>,
    limb_starts: array<vec4<f32>, 40>,
    limb_ends: array<vec4<f32>, 40>,
    light_places: array<vec4<f32>, 6>,
    light_colors: array<vec4<f32>, 6>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: FloorLook;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var picture_sampler: sampler;

// How much of the sun one limb hides from this floor point: closest distance between the sun ray and the limb.
fn hidden_by_limb(place: vec3<f32>, start: vec4<f32>, end: vec4<f32>) -> f32 {
    let along = end.xyz - start.xyz;
    let from_start = place - start.xyz;
    let ray_along = dot(look.sun.xyz, along);
    let length_squared = max(dot(along, along), 1e-5);
    let ray_from = dot(look.sun.xyz, from_start);
    let limb_from = dot(along, from_start);
    let spread = max(length_squared - ray_along * ray_along, 1e-5);
    let share = clamp((limb_from - ray_along * ray_from) / spread, 0.0, 1.0);
    let ray_distance = max(ray_along * share - ray_from, 0.0);
    let nearest = from_start + look.sun.xyz * ray_distance - along * share;
    let softness = 0.025 + ray_distance * 0.05;
    return 1.0 - smoothstep(start.w - softness, start.w + softness, length(nearest));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let place = in.world_position.xyz;
    let away = look.eye.x - place.z;
    let across = place.x / away / (2.0 * look.eye.z) + 0.5;
    let up = ((place.y - look.eye.y) / away - look.picture_range.x) / (look.picture_range.y - look.picture_range.x);
    let painted = textureSample(picture, picture_sampler, vec2(across, 1.0 - up));
    if painted.a < 0.4 {
        discard;
    }
    var sunlight = 1.0;
    if place.y > -0.01 {
        for (var limb = 0; limb < i32(look.counts.x); limb++) {
            sunlight *= 1.0 - hidden_by_limb(place, look.limb_starts[limb], look.limb_ends[limb]);
        }
    }
    var brightness = vec3(look.picture_range.z * (1.0 - look.picture_range.w * (1.0 - sunlight)));
    for (var index = 0; index < i32(look.counts.y); index++) {
        let light = look.light_places[index];
        let gap = light.xyz - place;
        brightness += look.light_colors[index].rgb * light.w / (0.6 + dot(gap, gap));
    }
    return vec4(painted.rgb * brightness, 1.0);
}
