import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::{lights, view},
    shadows::fetch_directional_shadow,
    skinning,
    view_transformations::position_world_to_clip,
};
import shaders::shared::stored;

struct FighterLook {
    tint: vec3<f32>,
    lacquer: f32,
    trim: vec3<f32>,
    bone_above: f32,
    upper_cloth: vec3<f32>,
    pattern: f32,
    leg_cloth: vec3<f32>,
    paint: f32,
    scan_size: f32,
    scan_rough: f32,
    metal: f32,
    softness: f32,
}

struct FighterLight {
    sun: vec3<f32>,
    sky_height_share: f32,
    sun_color: vec3<f32>,
    brightness: f32,
    sky_color: vec3<f32>,
    edge_strength: f32,
    ground_color: vec3<f32>,
    frost: f32,
    edge_color: vec3<f32>,
    hit_flash: f32,
    flash_place: vec3<f32>,
    glow: f32,
    flash_color: vec3<f32>,
    has_shadows: f32,
    key_color: vec3<f32>,
    unused: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: FighterLook;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> light: FighterLight;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var smooth_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var photo: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var scan: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var ornament: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var grain: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(7) var sky: texture_2d<f32>;

const LOWEST_SKY_DEGREES: f32 = 14.0;
const SKY_DEGREES: f32 = 104.0;
const ROUGHEST_SKY_BLUR: f32 = 6.5;
const BROW_LIFT: f32 = 0.0016;

struct Seen {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) rest_place: vec3<f32>,
    @location(3) rest_normal: vec3<f32>,
    @location(4) shade: vec4<f32>,
    @location(5) part: vec4<f32>,
    @location(6) turned_x: vec3<f32>,
    @location(7) turned_y: vec3<f32>,
    @location(8) turned_z: vec3<f32>,
}

@vertex
fn vertex(compressed: Vertex) -> Seen {
    var out: Seen;
    let vertex = decompress_vertex(compressed, compressed.instance_index);
@if(SKINNED)
    let world_from_local = skinning::skin_model(vertex.joint_indices, vertex.joint_weights, compressed.instance_index);
@else
    let world_from_local = mesh_functions::get_world_from_local(compressed.instance_index);
@if(SKINNED)
    out.world_normal = normalize(skinning::skin_normals(world_from_local, vertex.normal));
@else
    out.world_normal = normalize(mesh_functions::mesh_normal_local_to_world(vertex.normal, compressed.instance_index));
    var place = vertex.position;
@if(IS_CARD)
    place += vertex.normal * BROW_LIFT;
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(place, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
    out.rest_place = vertex.position;
    out.rest_normal = vertex.normal;
    out.shade = vec4(1.0, 0.5, 0.5, 1.0);
@if(VERTEX_COLORS)
    out.shade = vertex.color;
    out.part = vec4(0.0, 0.0, 0.0, 1.0);
@if(VERTEX_UVS_A)
    out.part.x = vertex.uv.x;
@if(VERTEX_UVS_A)
    out.part.y = vertex.uv.y;
@if(VERTEX_UVS_B)
    out.part.z = vertex.uv_b.x;
@if(VERTEX_UVS_B)
    out.part.w = vertex.uv_b.y;
    out.turned_x = normalize(world_from_local[0].xyz);
    out.turned_y = normalize(world_from_local[1].xyz);
    out.turned_z = normalize(world_from_local[2].xyz);
    return out;
}

// What the surface is made of at one point.
struct Surface {
    color: vec3<f32>,
    normal: vec3<f32>,
    smooth_normal: vec3<f32>,
    rough: f32,
    metal: f32,
    openness: f32,
    fuzz: f32,
}

fn sides_of(normal: vec3<f32>, sharpness: f32) -> vec3<f32> {
    let weights = pow(abs(normalize(normal)), vec3(sharpness));
    return weights / (weights.x + weights.y + weights.z);
}

// Soft clouds over the whole body. The position at rest carries them, so they stay on the cloth while it moves.
fn clouds_at(place: vec3<f32>, sides: vec3<f32>) -> f32 {
    return textureSample(grain, smooth_sampler, place.zy).r * sides.x + textureSample(grain, smooth_sampler, place.xz).r * sides.y + textureSample(grain, smooth_sampler, place.xy).r * sides.z;
}

// Cheaper, for everything that is hardly seen from above.
fn clouds_beside(place: vec3<f32>, sides: vec3<f32>) -> f32 {
    return mix(textureSample(grain, smooth_sampler, place.xy).r, textureSample(grain, smooth_sampler, place.zy).r, sides.x / (sides.x + sides.z + 0.0001));
}

// Trousers and skirts fall in long folds, above the belt cloth creases in every direction.
fn folds_at(place: vec3<f32>, sides: vec3<f32>) -> f32 {
    let above_belt = smoothstep(0.94, 1.08, place.y);
    return mix(clouds_beside(place * vec3(4.2, 0.9, 4.2), sides), clouds_beside(place * vec3(2.4, 2.9, 2.4), sides), above_belt);
}

fn flat_place(in: Seen) -> vec2<f32> {
    let side = abs(in.rest_normal);
    return select(in.rest_place.xy, in.rest_place.zy, side.x > side.z);
}

fn band(at: f32, soft_width: f32, middle: f32, half_width: f32) -> f32 {
    let soft = soft_width + 0.0004;
    return (1.0 - smoothstep(half_width - soft * 0.5, half_width + soft * 0.5, abs(at - middle))) * clamp(half_width * 2.0 / soft, 0.0, 1.0);
}

fn lattice(place: vec2<f32>, size: f32, soft_width: f32) -> f32 {
    let cell = abs(fract(vec2(place.x + place.y * 0.6, place.x - place.y * 0.6) / size) - 0.5) * size;
    let soft = soft_width + 0.0002;
    return (1.0 - smoothstep(0.0007, 0.0007 + soft * 1.5, min(cell.x, cell.y))) * clamp(0.002 / soft, 0.0, 1.0);
}

fn chain_mail(place: vec2<f32>, soft_width: f32) -> f32 {
    var cell = place / 0.0125;
    cell.x += 0.5 * (floor(cell.y) - 2.0 * floor(floor(cell.y) / 2.0));
    let ring = abs(length(fract(cell) - 0.5) - 0.36);
    let soft = soft_width / 0.0125;
    return (1.0 - smoothstep(0.08, 0.08 + soft, ring)) * clamp(0.9 / (soft * 6.0), 0.25, 1.0);
}

// Metres to the nearest edge, metres along that edge, and how large the piece is. Pieces without edges answer with a distance below zero.
fn border_of(part: vec4<f32>) -> vec3<f32> {
    let height = 1.0 - part.w;
    let up = 1.0 - part.y;
    let ends = min(up, height - up);
    let aside = min(part.x, part.z - part.x);
    let sheet = select(vec3(ends, part.x, min(part.z, height)), vec3(aside, up, min(part.z, height)), aside < ends);
    let closed = select(sheet, vec3(ends, part.x, height), part.z < 0.0);
    let whole = select(closed, vec3(-1.0, 0.0, 0.0), height < 0.022);
    return select(whole, vec3(part.x, 0.0, 0.2), height < -0.5);
}

// Tilts a normal by a height in metres that is known at this point and its neighbours.
fn raised_by(normal: vec3<f32>, place_right: vec3<f32>, place_up: vec3<f32>, height_right: f32, height_up: f32, strength: f32) -> vec3<f32> {
    let across_up = cross(place_up, normal);
    let across_right = cross(normal, place_right);
    let turn = dot(place_right, across_up);
    let slope = sign(turn) * (height_right * across_up + height_up * across_right) * strength;
    return normalize(abs(turn) * normal - slope);
}

fn sky_toward(way: vec3<f32>, blur: f32) -> vec3<f32> {
    let around = 1.0 - atan2(way.x, way.z) / 6.2831853;
    let down = 1.0 - (degrees(asin(clamp(way.y, 0.0, 1.0))) + LOWEST_SKY_DEGREES) / SKY_DEGREES;
    return textureSampleLevel(sky, smooth_sampler, vec2(fract(around), down * light.sky_height_share), blur).rgb;
}

// The painted sky, and below the horizon what the ground throws back.
fn surroundings(way: vec3<f32>, rough: f32) -> vec3<f32> {
    let painted = sky_toward(vec3(way.x, max(way.y, 0.02), way.z), sqrt(rough) * ROUGHEST_SKY_BLUR) * 1.6 + light.sky_color * 0.25;
    return mix(light.ground_color, painted, smoothstep(-0.25 - rough * 0.5, 0.15 + rough * 0.5, way.y)) * light.brightness;
}

// How much a surface shines: the usual microfacet model.
fn shine_of(surface: Surface, to_eye: vec3<f32>, to_light: vec3<f32>, mirrored: vec3<f32>) -> vec3<f32> {
    let halfway = normalize(to_eye + to_light);
    let facing_light = max(dot(surface.normal, to_light), 0.0);
    let facing_eye = max(dot(surface.normal, to_eye), 0.001);
    let facing_half = max(dot(surface.normal, halfway), 0.0);
    let alpha = surface.rough * surface.rough;
    let spread = facing_half * facing_half * (alpha * alpha - 1.0) + 1.0;
    let gathered = alpha * alpha / (3.14159 * spread * spread);
    let hidden = 0.5 / (facing_light * sqrt(facing_eye * facing_eye * (1.0 - alpha * alpha) + alpha * alpha) + facing_eye * sqrt(facing_light * facing_light * (1.0 - alpha * alpha) + alpha * alpha) + 1e-4);
    let fresnel = mirrored + (1.0 - mirrored) * pow(1.0 - max(dot(to_eye, halfway), 0.0), 5.0);
    return min(gathered * hidden * facing_light, 12.0) * fresnel;
}

// Light creeps around soft things, so skin and cloth have no hard border between light and dark.
fn soft_light(facing: f32) -> vec3<f32> {
    let around = saturate((facing + look.softness) / (1.0 + look.softness));
@if(IS_SKIN)
    return pow(vec3(around), vec3(1.35, 2.3, 2.7));
@else
    return vec3(mix(around, around * around, step(0.01, look.softness)));
}

fn mirrored_share(rough: f32, facing_eye: f32, mirrored: vec3<f32>) -> vec3<f32> {
    let first = vec4(-1.0, -0.0275, -0.572, 0.022) * rough + vec4(1.0, 0.0425, 1.04, -0.04);
    let second = min(first.x * first.x, exp2(-9.28 * facing_eye)) * first.x + first.y;
    let parts = vec2(-1.04, 1.04) * second + first.zw;
    return mirrored * parts.x + parts.y;
}

fn lit(surface: Surface, in: Seen) -> vec3<f32> {
    let to_eye = normalize(view.world_position - in.world_position.xyz);
    let facing_eye = max(dot(surface.normal, to_eye), 0.001);
    let scattered = surface.color * (1.0 - surface.metal);
    let mirrored = mix(vec3(0.04), surface.color, surface.metal);
    let key_way = lights.directional_lights[0].direction_to_light;
    var key_share = 1.0;
@if(HAS_SUN_SHADOWS) {
    let depth = dot(vec4(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), in.world_position);
    key_share = fetch_directional_shadow(0u, in.world_position, surface.smooth_normal, depth, in.position.xy);
}
    let key = light.key_color * light.brightness * key_share;
    var seen = scattered * soft_light(dot(surface.normal, key_way)) * key + shine_of(surface, to_eye, key_way, mirrored) * key * 3.0;

    // The sun of the arena mostly stands behind the fighters and draws a bright line around them.
    let sun = light.sun_color * light.brightness;
    seen += scattered * soft_light(dot(surface.normal, light.sun)) * sun * 0.7 + shine_of(surface, to_eye, light.sun, mirrored) * sun * 2.0;

    let closed = mix(0.2, 1.0, surface.openness);
    let from_above = surface.normal.y * 0.5 + 0.5;
    let around = mix(light.ground_color, light.sky_color, from_above) * light.brightness;
    seen += scattered * around * closed;
    let reflected = reflect(-to_eye, surface.normal);
    seen += surroundings(reflected, surface.rough) * mirrored_share(surface.rough, facing_eye, mirrored) * closed;

    let to_flash = light.flash_place - in.world_position.xyz;
    let flash_gap = dot(to_flash, to_flash);
    let flash_way = to_flash / sqrt(flash_gap + 1e-4);
    let flash = light.flash_color / (0.5 + flash_gap);
    seen += scattered * soft_light(dot(surface.normal, flash_way)) * flash + shine_of(surface, to_eye, flash_way, mirrored) * flash * 2.0;

    let turned = 1.0 - abs(dot(surface.smooth_normal, to_eye));
    let calm = 1.0 - smoothstep(0.35, 1.1, length(fwidth(surface.smooth_normal)));
    let above = 0.3 + 0.7 * smoothstep(-0.6, 0.8, surface.smooth_normal.y);
    // Fine hairs and fibres catch a little light where the surface turns away.
    seen += scattered * pow(turned, 3.0) * surface.fuzz * surface.openness * above * light.brightness;
    seen += light.edge_color * (pow(turned, 5.5) * light.edge_strength + pow(turned, 2.2) * light.glow) * calm * above;
    seen = mix(seen, vec3(0.45, 0.72, 0.95) * (0.25 + 0.75 * dot(seen, vec3(0.3, 0.6, 0.1)) + 0.9 * pow(turned, 2.0)), light.frost);
    return seen * (1.0 + 0.4 * light.hit_flash) + vec3(0.1, 0.085, 0.07) * light.hit_flash;
}

@if(IS_SKIN)
fn surface_of(in: Seen, normal: vec3<f32>) -> Surface {
    let place = in.rest_place;
    let sides = sides_of(in.rest_normal, 4.0);
    let flat = flat_place(in);
    let soft = fwidth(flat.x) + fwidth(flat.y);
    let openness = smoothstep(0.0, 0.45, in.shade.r);
    let skin = textureSample(photo, smooth_sampler, in.part.xy).rgb;
    let clouds = clouds_beside(place * 7.0, sides);
    let pores = 1.0 - textureSample(grain, smooth_sampler, flat * 24.0).g;
    var living = skin * look.tint * mix(vec3(0.62, 0.42, 0.38), vec3(1.0), openness);

    if look.paint > 0.0 {
        let side = abs(place.x);
        let torn = (clouds_at(place * 14.0, sides) - 0.5) * 0.02;
        let stripe = place.y + side * 0.55 + torn;
        let ribs = step(1.12, place.y) * step(place.y, 1.62) * band(fract(stripe / 0.075) * 0.075, soft, 0.0375, 0.0075) * smoothstep(0.05, 0.075, side) * step(side, 0.2);
        let thighs = step(0.45, place.y) * step(place.y, 0.9) * band(fract((place.y + torn) / 0.11) * 0.11, soft, 0.055, 0.008);
        let arms = step(0.27, side) * band(fract((side + torn) / 0.07) * 0.07, soft, 0.035, 0.0065);
        let painted = max(ribs, max(thighs, arms)) * smoothstep(0.36, 0.52, clouds_at(place * 18.0, sides)) * look.paint;
        living = mix(living, look.trim, smoothstep(0.15, 0.6, painted) * 0.85);
    }

    let is_cloth = 1.0 - smoothstep(0.35, 0.65, in.shade.a);
    let is_mail = is_cloth * step(1.5, look.pattern) * step(look.pattern, 2.5);
    let knit = textureSample(grain, smooth_sampler, flat * 14.0).b;
    let ring = chain_mail(flat, soft);
    var worn = mix(look.leg_cloth, look.upper_cloth, smoothstep(0.98, 1.02, place.y)) * (0.8 + 0.25 * knit) * (0.82 + 0.34 * clouds_beside(place * 5.0, sides));
    worn = mix(worn, vec3(0.05) + vec3(0.42, 0.41, 0.4) * ring, is_mail);

    let fold = folds_at(place, sides);
    let height = mix(dot(skin, vec3(0.3, 0.6, 0.1)) * 0.0016 - pores * 0.00004, mix(knit * 0.0004, ring * 0.0009, is_mail), is_cloth);
    let near = 1.0 - smoothstep(0.0006, 0.0018, soft);
    let far = 1.0 - smoothstep(0.006, 0.02, soft);
    let fold_right = dpdx(fold) * 0.011 * is_cloth * far;
    let fold_up = dpdy(fold) * 0.011 * is_cloth * far;
    let bent = raised_by(normal, dpdx(in.world_position.xyz), dpdy(in.world_position.xyz), fold_right + dpdx(height) * near, fold_up + dpdy(height) * near, 1.0);
    return Surface(
        mix(living, worn * mix(0.4, 1.0, openness), is_cloth),
        bent,
        normal,
        mix(0.45 + 0.05 * pores + 0.12 * clouds, mix(0.9, 0.42, is_mail), is_cloth),
        0.0,
        openness,
        0.22,
    );
}

@if(IS_HAIR)
fn surface_of(in: Seen, normal: vec3<f32>) -> Surface {
    let strand = textureSample(grain, smooth_sampler, vec2(in.part.x * 5.0, in.part.y * 0.35)).r * 0.6 + textureSample(grain, smooth_sampler, vec2(in.part.x * 15.0, in.part.y * 0.5)).r * 0.4;
    let lock = fract(floor(in.part.x / 0.137) * 0.618);
    let openness = smoothstep(0.0, 0.5, in.shade.r);
    let tips = clamp(in.part.y, 0.0, 1.0);
    let color = look.tint * (0.55 + 0.5 * lock) * (0.35 + 1.3 * strand) * mix(1.0, 1.7, tips * tips) * mix(0.3, 1.0, openness);
    return Surface(color, normal, normal, 0.42 + 0.35 * strand, 0.0, openness, 0.3);
}

@if(IS_GEAR)
fn surface_of(in: Seen, normal: vec3<f32>) -> Surface {
    let place = in.rest_place;
    let sides = sides_of(in.rest_normal, 4.0);
    let flat = flat_place(in);
    let soft = fwidth(flat.x) + fwidth(flat.y);
    var openness = smoothstep(0.0, 0.5, in.shade.r);
@if(IS_CLOTH || IS_LACE || IS_VELVET)
    openness = mix(0.5, 1.0, openness);
    let edge = border_of(in.part);
    let edge_soft = fwidth(edge.x);

    // Photographed slopes and roughness, laid on from three sides.
    let scanned = place / look.scan_size;
    let scan_sides = sides_of(in.rest_normal, 5.0);
    let from_x = textureSample(scan, smooth_sampler, scanned.zy).rgb;
    let from_y = textureSample(scan, smooth_sampler, scanned.xz).rgb;
    let from_z = textureSample(scan, smooth_sampler, scanned.xy).rgb;
    let slope_x = (from_x.xy * 2.0 - 1.0) * scan_sides.x;
    let slope_y = (from_y.xy * 2.0 - 1.0) * scan_sides.y;
    let slope_z = (from_z.xy * 2.0 - 1.0) * scan_sides.z;
    let slope = vec3(slope_y.x + slope_z.x, slope_x.y + slope_z.y, slope_x.x + slope_y.y) * 0.9;
    let bump = in.turned_x * slope.x + in.turned_y * slope.y + in.turned_z * slope.z;
    var rough = dot(vec3(from_x.b, from_y.b, from_z.b), scan_sides) * look.scan_rough;

    let cloudy = clouds_beside(place * 3.0, sides);
    let fine = textureSample(grain, smooth_sampler, flat * 17.0).r;
    var raised = 0.0;
    var drawn = 0.0;
    var fold_depth = 0.0;
@if(IS_STEEL) {
    let scroll = textureSample(ornament, smooth_sampler, vec2(edge.y / 0.05, clamp((edge.x - 0.0075) / 0.018, 0.0, 1.0))).r * step(0.0075, edge.x) * step(edge.x, 0.0255) * step(0.085, edge.z) * step(0.0001, abs(edge.y));
    let lines = band(edge.x, edge_soft, 0.006, 0.0008) + band(edge.x, edge_soft, select(0.0095, 0.0272, edge.z > 0.085), 0.0007);
    let rivet = vec2(fract(edge.y / 0.03) * 0.03 - 0.015, edge.x - 0.0135);
    let stud = select(0.0, 1.0 - smoothstep(0.0026, 0.0038, length(rivet)), edge.z < 0.085 && abs(edge.y) > 0.0001);
    let smallest = min(abs(in.part.z), 1.0 - in.part.w);
    let middle = (in.part.xy - vec2(abs(in.part.z), 1.0 + in.part.w) * 0.5) / (max(smallest, 0.01) * 0.52) + 0.5;
    let is_inside = in.part.z > 0.0 && smallest > 0.1 && all(middle > vec2(0.0)) && all(middle < vec2(1.0));
    let flourish = textureSample(ornament, smooth_sampler, middle).g * select(0.0, 1.0, is_inside);
    let is_framed = select(0.0, 1.0, edge.x > 0.0 && edge.z > 0.045);
    drawn = (clamp(scroll + lines + flourish * 0.8, 0.0, 1.0) * 0.75 + stud * 0.5) * is_framed;
    raised = (stud * 0.0012 - (lines + scroll * 0.25 + flourish * 0.2) * 0.0005) * is_framed;
}
@if(IS_LEATHER) {
    let is_framed = select(0.0, 1.0, edge.x > 0.0 && edge.z > 0.03);
    let groove = band(edge.x, edge_soft, 0.0062, 0.0013);
    let thread = groove * smoothstep(0.24, 0.32, abs(fract(edge.y / 0.0075) - 0.5)) * step(0.0001, abs(edge.y));
    let tooling = band(edge.x, edge_soft, 0.0115, 0.0005) * step(0.05, edge.z);
    drawn = (thread * 0.7 + tooling * 0.3) * is_framed;
    raised = (thread * 0.0011 - (groove - thread) * 0.0006 - tooling * 0.0005) * is_framed;
    fold_depth = 0.006;
}
@if(IS_CLOTH) {
    let stitched = select(lattice(flat, 0.022, soft), lattice(flat, 0.042, soft), look.pattern < 1.5);
    let is_mail = look.pattern > 1.5 && look.pattern < 2.5;
    let woven = select(stitched, chain_mail(flat, soft), is_mail) * step(0.5, look.pattern);
    drawn = max(woven * select(0.4, 0.55, is_mail), band(edge.x, edge_soft, 0.011, 0.0007) * 0.5 * step(0.0, edge.x));
    raised = woven * 0.0007;
    fold_depth = 0.011;
}
@if(IS_LACE) {
    raised = textureSample(grain, smooth_sampler, flat * 16.0).b * 0.0004;
    fold_depth = 0.011;
}
@if(IS_VELVET) {
    let is_framed = select(0.0, 1.0, edge.x > 0.0 && edge.z > 0.07 && abs(edge.y) > 0.0001);
    let scroll = textureSample(ornament, smooth_sampler, vec2(edge.y / 0.075, clamp((edge.x - 0.012) / 0.028, 0.0, 1.0))).r * step(0.012, edge.x) * step(edge.x, 0.04);
    let sewn = clamp(scroll + band(edge.x, edge_soft, 0.01, 0.0009) + band(edge.x, edge_soft, 0.0425, 0.0009), 0.0, 1.0) * is_framed;
    rough = mix(rough, 0.48, sewn);
    raised = sewn * 0.0009;
    drawn = sewn * 0.8;
}
    let sewn_light = drawn;
    let is_edge = smoothstep(0.56, 0.72, in.shade.g);
    drawn = max(drawn, is_edge * 0.45);
    rough += (1.0 - openness) * 0.15;
    let edge_wear = smoothstep(0.54, 0.72, in.shade.g + (fine - 0.5) * 0.25);
    let bone_color = mix(vec3(0.72, 0.6, 0.42), vec3(0.3, 0.2, 0.11), smoothstep(0.35, 0.7, clouds_beside(place * vec3(9.0, 3.0, 9.0), sides)));
    let is_bone = smoothstep(look.bone_above - 0.01, look.bone_above + 0.01, place.y);
    var color = mix(look.tint, bone_color, is_bone) * mix(0.84 + 0.3 * cloudy, 0.9 + 0.2 * cloudy, look.lacquer);
    var fuzz = 0.0;
@if(IS_STEEL) {
    color = mix(color, vec3(0.62, 0.6, 0.56), edge_wear * mix(0.4, 0.06, look.lacquer) * (1.0 - is_bone));
    color = mix(color, look.trim, smoothstep(0.1, 0.7, drawn) * 0.6 * (1.0 - is_bone)) * mix(0.8, 1.0, smoothstep(0.3, 0.6, fine)) * mix(0.82, 1.0, smoothstep(0.35, 0.6, cloudy));
    rough = mix(rough, 0.36 + 0.2 * fine + 0.14 * smoothstep(0.45, 0.7, cloudy), 0.75);
    rough = mix(mix(rough, 0.34 + 0.25 * fine, look.lacquer), 0.5, is_bone);
}
@if(IS_LEATHER) {
    color = mix(color, color * 1.9 + 0.02, edge_wear * 0.6);
    color = mix(color, look.trim * 0.8, smoothstep(0.35, 0.7, drawn) * 0.6);
}
@if(IS_CLOTH || IS_LACE || IS_VELVET) {
    color *= 0.8 + 0.3 * textureSample(grain, smooth_sampler, flat * 11.0).b;
    color = mix(color, look.trim, smoothstep(0.15, 0.6, sewn_light) * 0.42) * (1.0 + 0.35 * smoothstep(0.52, 0.7, in.shade.g));
    fuzz = 0.22;
}
    color *= mix(0.35, 1.0, openness);
    let bare_metal = clamp(drawn + smoothstep(0.6, 0.75, in.shade.g), 0.0, 1.0);
    let metal = look.metal * (1.0 - is_bone) * (1.0 - look.lacquer * (1.0 - bare_metal));

    let near = 1.0 - smoothstep(0.0006, 0.0018, soft);
    let far = 1.0 - smoothstep(0.006, 0.02, soft);
    var fold_right = 0.0;
    var fold_up = 0.0;
@if(!IS_STEEL) {
    let fold = folds_at(place, sides);
    fold_right = dpdx(fold) * fold_depth * far;
    fold_up = dpdy(fold) * fold_depth * far;
}
    let bent = raised_by(normal, dpdx(in.world_position.xyz), dpdy(in.world_position.xyz), fold_right + dpdx(raised) * near, fold_up + dpdy(raised) * near, 1.0);
    return Surface(color, normalize(bent + bump), normal, clamp(rough, 0.16, 1.0), metal, openness, fuzz);
}

@fragment
fn fragment(in: Seen, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let normal = normalize(in.world_normal) * select(-1.0, 1.0, is_front);
@if(IS_CARD)
    return vec4(stored(vec3(0.004)), textureSample(photo, smooth_sampler, in.part.xy).a);
@if(IS_EYE) {
    let seen_eye = textureSample(photo, smooth_sampler, in.part.xy);
    if seen_eye.a < 0.5 {
        discard;
    }
    let picture = mix(vec3(dot(seen_eye.rgb, vec3(0.33))), seen_eye.rgb, 0.45);
    let white = smoothstep(0.25, 0.6, dot(picture, vec3(0.3, 0.6, 0.1)));
    let color = mix(picture * 1.5, picture * vec3(0.66, 0.62, 0.6), white);
    let under_lid = mix(0.45, 1.0, smoothstep(0.75, -0.1, normal.y));
    let eye_light = lit(Surface(color, normal, normal, 0.16, 0.0, 1.0, 0.0), in) * under_lid + picture * (1.0 - white) * 0.12;
    return vec4(stored(eye_light), 1.0);
}
@if(IS_SKIN || IS_HAIR || IS_GEAR)
    return vec4(stored(lit(surface_of(in, normal), in)), 1.0);
}
