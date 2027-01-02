use crate::canvas::{Canvas, light, paint};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const INK: LinearRgba = LinearRgba::rgb(0.006, 0.006, 0.01);
pub const STEEL: LinearRgba = LinearRgba::rgb(0.24, 0.245, 0.26);
pub const STONE: LinearRgba = LinearRgba::rgb(0.25, 0.2, 0.15);
const SNAKE_SKIN: LinearRgba = LinearRgba::rgb(0.03, 0.09, 0.045);
const LASH_LEATHER: LinearRgba = LinearRgba::rgb(0.11, 0.05, 0.022);

/// A bird made of shadow with a glowing edge: two beating wings, a body and a tail.
pub fn draw_crow(canvas: &mut Canvas, place: Vec3, along: Vec3, wing_beat: f32, size: f32, color: LinearRgba, strength: f32) {
    let across = along.cross(Vec3::Y).normalize_or(Vec3::X);
    let lift = wing_beat.sin() * 0.75;
    for (width, shade) in [(1.5, light(color, 0.55 * strength)), (1.0, paint(INK, strength))] {
        for side in [-1.0, 1.0] {
            let elbow = place + (across * side * 0.45 + Vec3::Y * lift * 0.5 + along * 0.1) * size;
            let tip = place + (across * side + Vec3::Y * lift * 0.9 - along * 0.28) * size;
            canvas.ribbon(&[(place, 0.15 * size * width, shade), (elbow, 0.13 * size * width, shade), (tip, 0.0, shade)]);
        }
        let (beak, tail) = (place + along * 0.42 * size, place - along * 0.5 * size);
        canvas.ribbon(&[(beak, 0.0, shade), (place + along * 0.16 * size, 0.09 * size * width, shade), (place - along * 0.2 * size, 0.08 * size * width, shade), (tail, 0.12 * size * width, shade)]);
    }
}

/// A crescent that opens toward `inward`.
pub fn draw_crescent(canvas: &mut Canvas, place: Vec3, inward: Vec3, upward: Vec3, reach: f32, color: LinearRgba, strength: f32) {
    let core = LinearRgba::rgb(color.red * 0.4 + 1.0, color.green * 0.4 + 1.0, color.blue * 0.4 + 1.0);
    for (swell, shade) in [(1.18, light(color, 0.55 * strength)), (1.0, light(core, strength))] {
        let edges: Vec<_> = (0..=20)
            .map(|step| {
                let angle = (step as f32 / 20.0 - 0.5) * PI * 1.15;
                let thickness = 0.34 * angle.cos().max(0.0) * swell;
                let outer = upward * angle.sin() * reach * swell - inward * angle.cos() * reach * swell;
                (place + outer, place + outer + inward * reach * thickness, shade)
            })
            .collect();
        canvas.sheet(&edges);
    }
    canvas.disc(place, reach * 1.5, light(color, 0.22 * strength));
}

/// An open hand of light, seen from the front.
pub fn draw_hand(canvas: &mut Canvas, palm: Vec3, right: Vec3, up: Vec3, reach: f32, color: LinearRgba, strength: f32) {
    let core = LinearRgba::rgb(1.5, 1.3, 0.9);
    for (width, shade) in [(1.7, light(color, 0.4 * strength)), (1.0, light(core, 0.75 * strength))] {
        canvas.ribbon(&[
            (palm - up * 0.5 * reach, 0.2 * reach * width, shade),
            (palm - up * 0.1 * reach, 0.3 * reach * width, shade),
            (palm + up * 0.22 * reach, 0.28 * reach * width, shade),
        ]);
        for (finger, length) in [0.66, 0.8, 0.84, 0.7].into_iter().enumerate() {
            let aside = (finger as f32 - 1.5) * 0.17;
            let (root, tip) = (palm + (right * aside + up * 0.2) * reach, palm + (right * aside * 1.35 + up * (0.2 + length * 0.75)) * reach);
            canvas.ribbon(&[(root, 0.075 * reach * width, shade), (tip, 0.045 * reach * width, shade)]);
        }
        let (root, tip) = (palm + (-right * 0.24 - up * 0.12) * reach, palm + (-right * 0.62 + up * 0.3) * reach);
        canvas.ribbon(&[(root, 0.085 * reach * width, shade), (tip, 0.045 * reach * width, shade)]);
    }
}

pub fn draw_petal(canvas: &mut Canvas, place: Vec3, turn: f32, size: f32, color: LinearRgba, strength: f32) {
    let (sine, cosine) = turn.sin_cos();
    let along = (canvas.right * cosine + canvas.up * sine) * size;
    let across = (canvas.up * cosine - canvas.right * sine) * size * 0.45 * (turn * 1.7).cos().abs().max(0.25);
    let (root, tip) = (place - along, place + along);
    canvas.sheet(&[
        (root, root, light(color, 0.5 * strength)),
        (place - across, place + across, light(color, strength)),
        (tip, tip, light(LinearRgba::rgb(1.2, 0.9, 1.0), strength)),
    ]);
}

/// Links of a chain from one place to another, hanging a little in the middle.
pub fn draw_chain(canvas: &mut Canvas, from: Vec3, to: Vec3, slack: f32, color: LinearRgba) {
    const LINK_LENGTH: f32 = 0.09;
    let count = ((from.distance(to) / LINK_LENGTH) as usize).clamp(2, 90);
    let point = |step: usize| {
        let share = step as f32 / count as f32;
        from.lerp(to, share) - Vec3::Y * slack * (share * PI).sin()
    };
    for step in 0..count {
        let (start, end) = (point(step), point(step + 1));
        let width = if step % 2 == 0 { 0.026 } else { 0.011 };
        canvas.streak(start, end, width * 1.6, light(color, 0.15));
        canvas.streak(start, end, width, paint(STEEL, 1.0));
    }
}

/// A leather lash that gets thinner toward its tip.
pub fn draw_whip_lash(canvas: &mut Canvas, points: &[Vec3], color: LinearRgba) {
    let line = |thick: f32, thin: f32, shade: [f32; 4]| -> Vec<_> {
        let last = (points.len() - 1) as f32;
        points.iter().enumerate().map(|(index, point)| (*point, thick + (thin - thick) * index as f32 / last, shade)).collect()
    };
    canvas.ribbon(&line(0.026, 0.012, light(color, 0.16)));
    canvas.ribbon(&line(0.016, 0.005, paint(LASH_LEATHER, 1.0)));
    canvas.ribbon(&line(0.005, 0.0015, paint(LASH_LEATHER * 2.4, 1.0)));
}

/// Iron links along these points, with a pointed weight at the end.
pub fn draw_chain_links(canvas: &mut Canvas, points: &[Vec3], color: LinearRgba) {
    const LSTEELS_PER_PART: usize = 2;
    let glow: Vec<_> = points.iter().map(|point| (*point, 0.028, light(color, 0.14))).collect();
    canvas.ribbon(&glow);
    for (index, pair) in points.windows(2).enumerate() {
        for link in 0..LSTEELS_PER_PART {
            let [start, end] = [link, link + 1].map(|step| pair[0].lerp(pair[1], step as f32 / LSTEELS_PER_PART as f32));
            let overlap = (end - start) * 0.15;
            if (index * LSTEELS_PER_PART + link).is_multiple_of(2) {
                let side = (end - start).cross(canvas.eye - start).normalize_or_zero() * 0.014;
                let (from, to) = (start - overlap, end + overlap);
                for [near, far] in [[from, from.midpoint(to) + side], [from.midpoint(to) + side, to], [from, from.midpoint(to) - side], [from.midpoint(to) - side, to]] {
                    canvas.ribbon(&[(near, 0.006, paint(STEEL, 1.0)), (far, 0.006, paint(STEEL, 1.0))]);
                }
            } else {
                canvas.ribbon(&[(start - overlap, 0.008, paint(STEEL, 1.0)), (end + overlap, 0.008, paint(STEEL, 1.0))]);
            }
        }
    }
    if let [.., before, tip] = *points {
        let along = (tip - before).normalize_or(Vec3::NEG_Y) * 0.05;
        canvas.ribbon(&[(tip - along, 0.014, light(color, 0.2)), (tip, 0.045, light(color, 0.2)), (tip + along * 1.6, 0.008, light(color, 0.2))]);
        canvas.ribbon(&[(tip - along, 0.008, paint(STEEL, 1.0)), (tip, 0.03, paint(STEEL, 1.0)), (tip + along * 1.6, 0.0, paint(STEEL, 1.0))]);
    }
}

/// A snake that rises from `root` and bends over to its open mouth at `head`.
pub fn draw_snake(canvas: &mut Canvas, root: Vec3, head: Vec3, wave: f32, color: LinearRgba, strength: f32) {
    let way = head - root;
    let aside = way.cross(Vec3::Y).normalize_or(Vec3::X);
    let body = |share: f32| root + way * share.powf(1.4) + Vec3::Y * (share * PI).sin() * 0.45 + aside * (share * 9.0 + wave).sin() * 0.1 * (1.0 - share * 0.6);
    for (width, shade) in [(1.8, light(color, 0.45 * strength)), (1.0, paint(SNAKE_SKIN, strength))] {
        let skin: Vec<_> = (0..=14)
            .map(|step| {
                let share = step as f32 / 14.0;
                let hood = if (0.72..0.95).contains(&share) { 1.9 } else { 1.0 };
                (body(share), 0.055 * (0.45 + share * 0.55) * hood * width, shade)
            })
            .collect();
        canvas.ribbon(&skin);
    }
    let bite = (head - body(0.9)).normalize_or(Vec3::NEG_Y);
    for side in [-1.0, 1.0] {
        canvas.streak(head, head + (bite + aside * side * 0.5 + Vec3::Y * 0.1) * 0.12, 0.014, light(color, 1.2 * strength));
    }
}

/// Dark bars in a circle that stand `share` of their full height.
pub fn draw_cage(canvas: &mut Canvas, floor: Vec3, reach: f32, share: f32, color: LinearRgba, strength: f32) {
    const HEIGHT: f32 = 2.35;
    let top = HEIGHT * share;
    let foot = |bar: f32| floor + Vec3::new((bar / 9.0 * TAU).cos(), 0.0, (bar / 9.0 * TAU).sin()) * reach;
    for bar in 0..9 {
        let (root, tip) = (foot(bar as f32), foot(bar as f32) + Vec3::Y * top);
        canvas.streak(root, tip, 0.06, light(color, 0.4 * strength));
        canvas.streak(root, tip, 0.03, paint(STEEL, strength));
    }
    for height in [0.35, 0.95] {
        let hoop: Vec<_> = (0..=36).map(|step| (foot(step as f32 / 4.0) + Vec3::Y * top * height, 0.022, paint(STEEL, strength))).collect();
        canvas.ribbon(&hoop);
    }
}

pub fn draw_star(canvas: &mut Canvas, place: Vec3, reach: f32, turn: f32, color: LinearRgba, strength: f32) {
    for ray in 0..8 {
        let (sine, cosine) = (ray as f32 / 8.0 * TAU + turn).sin_cos();
        let length = reach * if ray % 2 == 0 { 1.0 } else { 0.45 };
        let tip = place + (canvas.right * cosine + canvas.up * sine) * length;
        canvas.ribbon(&[(place, reach * 0.13, light(LinearRgba::rgb(1.5, 1.5, 1.6), strength)), (tip, 0.0, light(color, strength))]);
    }
    canvas.disc(place, reach * 0.9, light(color, 0.7 * strength));
}

/// An uneven rock that the sun lights from above.
pub fn draw_rock(canvas: &mut Canvas, place: Vec3, size: f32, number: usize, turn: f32, color: LinearRgba, strength: f32) {
    const SIDES: usize = 7;
    const RINGS: [(f32, f32); 5] = [(-0.9, 0.0), (-0.5, 0.8), (0.1, 1.0), (0.6, 0.7), (0.85, 0.0)];
    let to_the_eye = canvas.right.cross(canvas.up);
    let to_the_sun = Vec3::new(0.45, 0.8, 0.4);
    let corner = |ring: usize, side: usize| {
        let side = side % SIDES;
        let uneven = ((number * 31 + ring * 17 + side * 7) as f32 * 12.9898).sin() * 0.22;
        let (sine, cosine) = (turn + (side as f32 + uneven) / SIDES as f32 * TAU).sin_cos();
        let (height, reach) = RINGS[ring];
        place + Vec3::new(cosine * reach, height, sine * reach) * size * (1.0 + uneven)
    };
    for ring in 0..RINGS.len() - 1 {
        for side in 0..SIDES {
            let [low, low_next, high, high_next] = [corner(ring, side), corner(ring, side + 1), corner(ring + 1, side), corner(ring + 1, side + 1)];
            let outward = ((low + low_next + high + high_next) * 0.25 - place).normalize_or(Vec3::Y);
            if outward.dot(to_the_eye) > 0.0 {
                let brightness = 0.35 + 0.95 * outward.dot(to_the_sun).max(0.0);
                let shade = paint(LinearRgba::rgb(color.red * brightness, color.green * brightness, color.blue * brightness), strength);
                canvas.sheet(&[(low, low_next, shade), (high, high_next, shade)]);
            }
        }
    }
}
