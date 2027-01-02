use std::f32::consts::PI;

use glam::{Quat, Vec3};

use crate::skeleton::Skeleton;

const LONGEST_STEP_SECONDS: f32 = 1.0 / 120.0;
const LONGEST_STEPPED_SECONDS: f32 = 0.1;
const TELEPORT_DISTANCE: f32 = 0.8;
const GRAVITY: f32 = 9.8;
const STRONGEST_PULL: f32 = 16.0;
const LOWEST_POINT: f32 = 0.015;
// How near the axis of a leg cloth may come, thickness of leg and armour included.
const LEG_COVER: std::ops::RangeInclusive<f32> = 0.075..=0.15;
// Below a skirt there may be wide trousers and straps, so it stays clear of them.
const THIGH_COVER_BELOW_SKIRTS: f32 = 0.145;
const CALF_COVER_BELOW_SKIRTS: f32 = 0.105;
const WIDEST_COVER_BELOW_SKIRTS: f32 = 0.19;
const WIDEST_LEAN: f32 = 0.85 * PI;
const EDGE_OF_COVER: f32 = 0.05;
// How far cloth hangs toward the body and away from it when it is pulled there.
const HANGS_INWARD: f32 = -1.2;
const HANGS_OUTWARD: f32 = 1.9;

// Two joints of the body with cloth around them.
#[derive(Clone, Copy)]
pub struct LimbLine {
    pub bones: [usize; 2],
}

// How a garment swings. Angles are in radians.
#[derive(Clone, Copy)]
struct Fabric {
    swings_per_second: f32,
    damping: f32,
    wind_share: f32,
    // How strongly the movement of the body throws it about. Steel hardly moves.
    thrown_share: f32,
    // How far a strip may lean toward the body from where it was cut, and to the side.
    inward: f32,
    sideways: f32,
    // The largest difference in lean between two neighbours, and between a part of a strip and the one above it.
    fold: f32,
    bend: f32,
}

fn fabric_of(garment: &str) -> Fabric {
    match garment {
        "plates" => Fabric { swings_per_second: 2.1, damping: 0.85, wind_share: 0.05, thrown_share: 0.12, inward: 0.26, sideways: 0.05, fold: 0.45, bend: 0.1 },
        "strips" => Fabric { swings_per_second: 1.9, damping: 0.6, wind_share: 0.15, thrown_share: 0.35, inward: 0.22, sideways: 0.1, fold: 0.75, bend: 0.3 },
        "leaves" => Fabric { swings_per_second: 1.7, damping: 0.6, wind_share: 0.3, thrown_share: 0.45, inward: 0.3, sideways: 0.12, fold: 0.3, bend: 0.25 },
        "cape" => Fabric { swings_per_second: 0.95, damping: 0.42, wind_share: 1.0, thrown_share: 1.0, inward: 0.06, sideways: 0.3, fold: 0.3, bend: 0.5 },
        _ => Fabric { swings_per_second: 1.25, damping: 0.48, wind_share: 0.6, thrown_share: 0.6, inward: 0.36, sideways: 0.2, fold: 0.3, bend: 0.42 },
    }
}

// A strip of cloth swings like a row of pendulums: each part leans away from the body by an angle of its own.
struct Chain {
    bones: Vec<usize>,
    fabric: Fabric,
    neighbours: Vec<usize>,
    lengths: Vec<f32>,
    // As the model is built: away from the body, and from which bone the strip hangs.
    outward_at_rest: Vec3,
    hangs_from: usize,
    cut_leans: Vec<f32>,
    cut_sides: Vec<f32>,
    leans: Vec<f32>,
    lean_speeds: Vec<f32>,
    side: f32,
    side_speed: f32,
    outward: Vec3,
    down: Vec3,
    anchor: Vec3,
    anchor_velocity: Vec3,
    pull: Vec3,
    needed: Vec<f32>,
}

impl Chain {
    fn direction(&self, row: usize, lean: f32) -> Vec3 {
        let sideways = self.outward.cross(self.down);
        (self.outward * lean.sin() + self.down * lean.cos() + sideways * (self.cut_sides[row] + self.side)).normalize_or(Vec3::NEG_Y)
    }

    // The least lean with which each part stays outside the legs.
    fn find_needed(&mut self, limbs: &[PlacedLimb]) {
        let mut top = self.anchor;
        for row in 0..self.lengths.len() {
            let length = self.lengths[row];
            let mut lean = self.cut_leans[row] - self.fabric.inward;
            for _ in 0..5 {
                let point = top + self.direction(row, lean) * length;
                let pushed = limbs.iter().fold(point, |point, limb| limb.push_out(point, self.outward));
                let missing = (pushed - point).length();
                if missing == 0.0 {
                    break;
                }
                lean = (lean + (missing / length).min(0.6)).min(WIDEST_LEAN);
            }
            self.needed[row] = lean;
            top += self.direction(row, lean.max(self.leans[row])) * length;
        }
        for row in (1..self.needed.len()).rev() {
            self.needed[row - 1] = self.needed[row - 1].max(self.needed[row] - self.fabric.bend * 2.0);
        }
    }

    fn swing(&mut self, lean_beside: &[Option<f32>], wind: Vec3, phase: f32, seconds: f32) {
        let fabric = self.fabric;
        let sideways = self.outward.cross(self.down);
        for row in 0..self.leans.len() {
            let gust = 1.0 + 0.6 * (phase * 2.1 + row as f32 * 0.7).sin();
            let pull = self.pull + wind * (gust * fabric.wind_share);
            let hanging = hanging_lean(pull.dot(self.outward), pull.dot(self.down));
            let mut wanted = self.cut_leans[row] + hanging;
            if row > 0 {
                wanted = wanted.clamp(self.leans[row - 1] - fabric.bend, self.leans[row - 1] + fabric.bend);
            }
            if let Some(beside) = lean_beside[row] {
                wanted += (beside - self.leans[row]) * 0.5;
            }
            // The lower a part hangs, the later it follows.
            let rate = fabric.swings_per_second * PI * 2.0 * (1.0 - 0.1 * row as f32);
            self.lean_speeds[row] += ((wanted - self.leans[row]) * rate * rate - self.lean_speeds[row] * 2.0 * fabric.damping * rate) * seconds;
            self.leans[row] += self.lean_speeds[row] * seconds;
            if self.leans[row] < self.needed[row] {
                self.leans[row] = self.needed[row];
                self.lean_speeds[row] = self.lean_speeds[row].max(0.0) * 0.5;
            }
            if self.leans[row] > WIDEST_LEAN {
                self.leans[row] = WIDEST_LEAN;
                self.lean_speeds[row] = 0.0;
            }
        }
        let rate = fabric.swings_per_second * PI * 2.0;
        let wanted = (self.pull + wind * fabric.wind_share).dot(sideways) / GRAVITY;
        self.side_speed += ((wanted.clamp(-fabric.sideways, fabric.sideways) - self.side) * rate * rate - self.side_speed * 2.0 * fabric.damping * rate) * seconds;
        self.side = (self.side + self.side_speed * seconds).clamp(-fabric.sideways * 1.3, fabric.sideways * 1.3);
    }
}

// Skirts, coat tails, capes and hanging plates: each has joints of its own, called Hang_<garment>_<column>_<row>.
pub struct HangingCloth {
    chains: Vec<Chain>,
    limbs: Vec<LimbLine>,
    covers: Vec<f32>,
    phase: f32,
    is_placed: bool,
}

struct PlacedLimb {
    start: Vec3,
    along: Vec3,
    length: f32,
    cover: f32,
}

impl PlacedLimb {
    // Moves a point that is in the leg, or behind it, to its outer side. Sideways it stays where it is.
    fn push_out(&self, point: Vec3, outward: Vec3) -> Vec3 {
        let share = (point - self.start).dot(self.along) / self.length;
        if !(-0.05..1.1).contains(&share) {
            return point;
        }
        let across = |way: Vec3| way - self.along * way.dot(self.along);
        let way = across(outward) + across(Vec3::Y) * outward.dot(self.along).max(0.0);
        let room = smooth_share(way.length() * 2.5) * smooth_share((share + 0.05) * 8.0) * smooth_share((1.1 - share) * 8.0);
        let way = way.normalize_or_zero();
        let away = across(point - self.start);
        let out = away.dot(way);
        let beside = (away - way * out).length();
        if beside >= self.cover {
            return point;
        }
        let needed = (self.cover * self.cover - beside * beside).sqrt();
        // A point just beside the leg must not jump when it comes into its way.
        let room = room * smooth_share((self.cover - beside) / EDGE_OF_COVER);
        point + way * ((needed - out).max(0.0) * room)
    }
}

// Cloth that is pulled upward turns over to its outer side, without a jump where the angle wraps around.
fn hanging_lean(outward_pull: f32, downward_pull: f32) -> f32 {
    let angle = outward_pull.atan2(downward_pull);
    if angle < HANGS_INWARD {
        let turned_over = (HANGS_INWARD - angle) / (PI + HANGS_INWARD);
        return HANGS_INWARD + (HANGS_OUTWARD - HANGS_INWARD) * smooth_share(turned_over);
    }
    angle.min(HANGS_OUTWARD)
}

fn smooth_share(amount: f32) -> f32 {
    let amount = amount.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

impl HangingCloth {
    pub fn worn_on(skeleton: &Skeleton, limbs: Vec<LimbLine>) -> Self {
        let bones = skeleton.bones();
        let mut named: Vec<(&str, usize, usize, usize)> = bones
            .iter()
            .enumerate()
            .filter_map(|(index, bone)| {
                let mut parts = bone.name.strip_prefix("Hang_")?.split('_');
                Some((parts.next()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, index))
            })
            .collect();
        named.sort_unstable();
        let mut chains: Vec<Chain> = Vec::new();
        let mut columns: Vec<(&str, usize)> = Vec::new();
        let mut strips: Vec<Vec<Vec3>> = Vec::new();
        for column in named.chunk_by(|first, second| (first.0, first.1) == (second.0, second.1)) {
            let chain_bones: Vec<usize> = column.iter().map(|part| part.3).collect();
            let mut points: Vec<Vec3> = chain_bones.iter().map(|&bone| bones[bone].world_translation).collect();
            let last = points.len() - 1;
            points.push(points[last] + if last > 0 { points[last] - points[last - 1] } else { Vec3::NEG_Y * 0.1 });
            let hangs_from = bones[chain_bones[0]].parent.unwrap_or(0);
            let middle = bones[hangs_from].world_translation;
            let outward_at_rest = if column[0].0 == "cape" { Vec3::NEG_Z } else { (points[0] - middle).with_y(0.0).normalize_or(Vec3::Z) };
            let sideways = outward_at_rest.cross(Vec3::NEG_Y);
            let lines: Vec<Vec3> = points.windows(2).map(|pair| pair[1] - pair[0]).collect();
            let cut_leans: Vec<f32> = lines.iter().map(|line| line.dot(outward_at_rest).atan2(-line.y)).collect();
            columns.push((column[0].0, column[0].1));
            chains.push(Chain {
                fabric: fabric_of(column[0].0),
                neighbours: Vec::new(),
                lengths: lines.iter().map(|line| line.length()).collect(),
                cut_sides: lines.iter().map(|line| line.normalize_or_zero().dot(sideways)).collect(),
                leans: cut_leans.clone(),
                needed: cut_leans.clone(),
                lean_speeds: vec![0.0; cut_leans.len()],
                cut_leans,
                side: 0.0,
                side_speed: 0.0,
                outward_at_rest,
                hangs_from,
                outward: outward_at_rest,
                down: Vec3::NEG_Y,
                anchor: points[0],
                anchor_velocity: Vec3::ZERO,
                pull: Vec3::NEG_Y * GRAVITY,
                bones: chain_bones,
            });
            strips.push(points);
        }
        for index in 0..chains.len() {
            let (garment, column) = columns[index];
            let last_column = columns.iter().filter(|other| other.0 == garment).map(|other| other.1).max().unwrap_or(0);
            let next = columns.iter().position(|&other| other == (garment, column + 1)).or_else(|| {
                let goes_around = garment != "cape" && column == last_column && last_column > 6;
                columns.iter().position(|&other| goes_around && other == (garment, 0))
            });
            if let Some(next) = next {
                chains[index].neighbours.push(next);
                chains[next].neighbours.push(index);
            }
        }
        let wears_skirt = columns.iter().any(|(garment, _)| *garment == "skirt");
        let covers = limbs
            .iter()
            .map(|limb| {
                let [start, end] = limb.bones.map(|bone| bones[bone].world_translation);
                let line = end - start;
                let nearest = strips.iter().flat_map(|points| &points[1..]).filter_map(|&point| {
                    let share = (point - start).dot(line) / line.length_squared();
                    (0.1..0.95).contains(&share).then(|| point.distance(start + line * share))
                });
                let widest_cover = if wears_skirt { WIDEST_COVER_BELOW_SKIRTS } else { *LEG_COVER.end() };
                let measured = (nearest.fold(f32::INFINITY, f32::min) * 0.95).clamp(*LEG_COVER.start(), widest_cover);
                let below_skirt = match (wears_skirt, bones[limb.bones[0]].name.ends_with("Thigh")) {
                    (false, _) => 0.0,
                    (true, true) => THIGH_COVER_BELOW_SKIRTS,
                    (true, false) => CALF_COVER_BELOW_SKIRTS,
                };
                measured.max(below_skirt)
            })
            .collect();
        Self { chains, limbs, covers, phase: 0.0, is_placed: false }
    }

    pub fn is_worn(&self) -> bool {
        !self.chains.is_empty()
    }

    // `positions` and `turns` are those of a body whose cloth hangs as it was cut. Afterwards the joints of the cloth hang as they fell.
    // `body_turn` says how a bone is turned away from the model at rest.
    pub fn update(&mut self, positions: &mut [Vec3], turns: &mut [Quat], body_turn: impl Fn(usize, Quat) -> Quat, place: impl Fn(Vec3) -> Vec3, root_turn: Quat, wind: Vec3, seconds: f32) {
        self.phase += seconds;
        let stepped = seconds.min(LONGEST_STEPPED_SECONDS);
        let mut has_jumped = !self.is_placed;
        for chain in &mut self.chains {
            let turn = root_turn * body_turn(chain.hangs_from, turns[chain.hangs_from]);
            (chain.outward, chain.down) = (turn * chain.outward_at_rest, turn * Vec3::NEG_Y);
            let anchor = place(positions[chain.bones[0]]);
            let moved = anchor - chain.anchor;
            has_jumped |= moved.length() > TELEPORT_DISTANCE;
            chain.anchor = anchor;
            if stepped > 1e-5 {
                // Whatever is carried along stays behind at first: it is pulled against the acceleration.
                let velocity = moved / stepped;
                let share = 1.0 - (-18.0 * stepped).exp();
                let smoothed = chain.anchor_velocity.lerp(velocity, share);
                let left_behind = ((chain.anchor_velocity - smoothed) / stepped - smoothed * 0.9).clamp_length_max(STRONGEST_PULL);
                chain.anchor_velocity = smoothed;
                chain.pull = chain.pull.lerp(Vec3::NEG_Y * GRAVITY + left_behind * chain.fabric.thrown_share, share);
            }
        }
        if has_jumped {
            self.is_placed = true;
            for chain in &mut self.chains {
                chain.leans.clone_from(&chain.cut_leans);
                chain.lean_speeds.fill(0.0);
                (chain.side, chain.side_speed, chain.anchor_velocity, chain.pull) = (0.0, 0.0, Vec3::ZERO, Vec3::NEG_Y * GRAVITY);
            }
        }
        if stepped > 1e-5 {
            let limbs: Vec<PlacedLimb> = self
                .limbs
                .iter()
                .zip(&self.covers)
                .map(|(limb, &cover)| {
                    let [start, end] = limb.bones.map(|bone| place(positions[bone]));
                    PlacedLimb { start, along: (end - start).normalize_or(Vec3::NEG_Y), length: start.distance(end).max(0.01), cover }
                })
                .collect();
            for chain in &mut self.chains {
                chain.find_needed(&limbs);
            }
            self.lift_neighbours();
            let steps = (stepped / LONGEST_STEP_SECONDS).ceil();
            for _ in 0..steps as usize {
                let leans: Vec<Vec<f32>> = self.chains.iter().map(|chain| chain.leans.clone()).collect();
                for (number, chain) in self.chains.iter_mut().enumerate() {
                    let beside: Vec<Option<f32>> = (0..chain.leans.len())
                        .map(|row| {
                            let found: Vec<f32> = chain.neighbours.iter().filter_map(|&next| leans[next].get(row).copied()).collect();
                            (!found.is_empty()).then(|| found.iter().sum::<f32>() / found.len() as f32)
                        })
                        .collect();
                    chain.swing(&beside, wind, self.phase + number as f32 * 0.4, stepped / steps);
                }
            }
        }
        for chain in &self.chains {
            let mut top = chain.anchor;
            for (row, &bone) in chain.bones.iter().enumerate() {
                let cut = chain.outward * chain.cut_leans[row].sin() + chain.down * chain.cut_leans[row].cos() + chain.outward.cross(chain.down) * chain.cut_sides[row];
                let mut end = top + chain.direction(row, chain.leans[row]) * chain.lengths[row];
                end.y = end.y.max(LOWEST_POINT);
                let fallen = (end - top).normalize_or(cut);
                turns[bone] = (root_turn.inverse() * Quat::from_rotation_arc(cut.normalize_or(Vec3::NEG_Y), fallen) * root_turn * turns[bone]).normalize();
                top += fallen * chain.lengths[row];
            }
        }
    }

    // A strip that a leg lifts also lifts the ones beside it, so that the garment stays one piece.
    fn lift_neighbours(&mut self) {
        for _ in 0..self.chains.len() / 2 {
            for index in 0..self.chains.len() {
                for row in 0..self.chains[index].needed.len() {
                    let lifted = self.chains[index].needed[row] - self.chains[index].cut_leans[row] - self.chains[index].fabric.fold;
                    for neighbour in 0..self.chains[index].neighbours.len() {
                        let next = self.chains[index].neighbours[neighbour];
                        let chain = &mut self.chains[next];
                        if let Some(needed) = chain.needed.get_mut(row) {
                            *needed = needed.max(chain.cut_leans[row] + lifted);
                        }
                    }
                }
            }
        }
    }
}
