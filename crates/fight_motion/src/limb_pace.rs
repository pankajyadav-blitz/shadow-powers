use glam::{Quat, Vec3};

use crate::body::forward_turn;
use crate::filters::smooth;

const SECONDS_TOO_SHORT: f32 = 1e-4;
const FOLLOWS_A_PLANTED_FOOT_WITHIN: f32 = 0.01;
const LIFT_BY_DISTANCE: f32 = 0.5;
const LOWEST_LIFT: f32 = 0.01;
const HIGHEST_LIFT: f32 = 0.03;
const FASTEST_LIFT: f32 = 1.5;
const BRAKES_WITH_SHARE: f32 = 0.55;
// The share of its speed that a fast limb can lose in a frame; slow ones have the pace of their move.
const BRAKES_EACH_FRAME: f32 = 0.18;
const CAUGHT_UP_WITHIN: f32 = 0.006;
const FASTEST_CATCHING_UP: f32 = 6.0;
const LONGEST_STRETCH: f32 = 0.998;
// Metres per second squared for a stop at the end of the reach or at the ground.
const STOPS_WITH: f32 = 130.0;
const STANDS_WITHIN: f32 = 0.004;
const DEEPEST_STEP: f32 = 0.0005;
const SHARPEST_TURN_OF_A_START: f32 = 0.7;
const LEVEL_ENOUGH_TO_LIFT: f32 = 0.35;
const STRAIGHT_ENOUGH: f32 = 0.02;
// Radians per second.
const SLOWEST_CARRYING_SPIN: f32 = 6.0;
const SHARE_STEPS: usize = 6;

// How fast both joints of a limb may change their movement: metres per second squared and metres per second.
#[derive(Clone, Copy)]
pub struct Pace {
    pub acceleration: f32,
    pub speed: f32,
    // How hard elbow and knee brake before they are closed.
    pub folding: f32,
}

#[derive(Clone, Copy)]
pub struct LimbRoom {
    pub upper: f32,
    pub lower: f32,
    pub shortest: f32,
    // Radians.
    pub most_bent: f32,
    // A straight limb keeps this much of a bend, so that its elbow or knee does not change sides at once.
    pub least_bent: f32,
    // What the middle and the end stay above.
    pub floors: [f32; 2],
    // The axis the joint bends around, when the body decides it.
    pub hinge: Option<Vec3>,
}

impl LimbRoom {
    fn lengths(&self) -> [f32; 2] {
        [self.upper, self.lower]
    }

    // The swing of a shin that comes to its stop goes over into the whole leg, so that knee and foot feel it alike.
    fn share_given_on(&self) -> f32 {
        self.lower / (2.0 * self.upper + self.lower)
    }

}

// How far a limb is bent when start and end are this close.
pub fn bend_of([upper, lower]: [f32; 2], shortest: f32) -> f32 {
    ((shortest.powi(2) - upper.powi(2) - lower.powi(2)) / (2.0 * upper * lower)).clamp(-1.0, 1.0).acos()
}

// Directions of both bones and how they turn, in radians per second.
#[derive(Clone, Copy)]
struct ShownLimb {
    start: Vec3,
    start_velocity: Vec3,
    // A shoulder or hip that goes around with the trunk keeps going around.
    start_turn: Quat,
    bones: [Vec3; 2],
    spins: [Vec3; 2],
    asked: [Vec3; 2],
    asked_end: Vec3,
    hinge: Vec3,
    trunk_spin: Vec3,
}

impl ShownLimb {
    fn places(&self, lengths: [f32; 2]) -> [Vec3; 2] {
        let middle = self.start + self.bones[0] * lengths[0];
        [middle, middle + self.bones[1] * lengths[1]]
    }

    fn velocities(&self, lengths: [f32; 2]) -> [Vec3; 2] {
        let middle = self.start_velocity + self.spins[0].cross(self.bones[0]) * lengths[0];
        [middle, middle + self.spins[1].cross(self.bones[1]) * lengths[1]]
    }
}

// The last word on elbow and hand or knee and ankle. Steps before it may bend, stretch or let go of a limb at once; here every
// bone keeps turning as it did, and only so much of a change is added in each frame.
#[derive(Clone, Copy, Default)]
pub struct LimbPace {
    before: Option<ShownLimb>,
    is_catching_up: bool,
    was_end_fixed: bool,
}

impl LimbPace {
    pub fn stands_still(&self, room: &LimbRoom) -> bool {
        self.was_end_fixed && self.before.is_some_and(|before| before.places(room.lengths())[1].distance(before.asked_end) < STANDS_WITHIN)
    }

    // A foot on its way to its place stays off the ground.
    pub fn lifted_floor(&self, floor: f32, asked_end: Vec3, room: &LimbRoom, seconds: f32) -> f32 {
        self.before.filter(|_| self.is_catching_up).map_or(floor, |before| {
            let [_, end] = before.places(room.lengths());
            let away = (end - asked_end).with_y(0.0).length();
            if away < CAUGHT_UP_WITHIN {
                return floor;
            }
            let clearance = (away * LIFT_BY_DISTANCE).clamp(LOWEST_LIFT, HIGHEST_LIFT);
            floor + clearance.min((end.y - floor).max(0.0) + FASTEST_LIFT * seconds)
        })
    }

    // Returns where the middle and the end of the limb are shown, if not as asked.
    pub fn follow(&mut self, start: Vec3, asked: [Vec3; 2], room: &LimbRoom, pace: Pace, trunk_turn: Vec3, is_end_fixed: bool, seconds: f32) -> Option<[Vec3; 2]> {
        let asked_bones = [(asked[0] - start).normalize_or(Vec3::NEG_Y), (asked[1] - asked[0]).normalize_or(Vec3::NEG_Y)];
        let Some(before) = self.before else {
            let hinge = asked_bones[0].cross(asked_bones[1]).normalize_or_zero();
            self.before = Some(ShownLimb { start, start_velocity: Vec3::ZERO, start_turn: Quat::IDENTITY, bones: asked_bones, spins: [Vec3::ZERO; 2], asked: asked_bones, asked_end: asked[1], hinge, trunk_spin: Vec3::ZERO });
            return None;
        };
        let lengths = room.lengths();
        if seconds < SECONDS_TOO_SHORT {
            return self.is_catching_up.then(|| ShownLimb { start, ..before }.places(lengths));
        }
        let was_end_fixed = std::mem::replace(&mut self.was_end_fixed, is_end_fixed);
        let is_end_fixed = is_end_fixed && was_end_fixed && before.places(room.lengths())[1].distance(before.asked_end) < FOLLOWS_A_PLANTED_FOOT_WITHIN;
        let (bones_before, trunk_spin) = (before.bones, trunk_spin(trunk_turn, seconds));
        let before = before.going_around(trunk_spin, seconds);
        let carried = [0, 1].map(|bone: usize| turned(before.bones[bone], before.spins[bone] * seconds));
        let start_jump = start - before.start - before.start_turn * before.start_velocity * seconds;
        let shown_before = before.places(lengths);
        let allowed = before.velocities(lengths).map(|velocity| (pace.acceleration * seconds).max(velocity.length() * BRAKES_EACH_FRAME) * seconds);
        let elbow_jump = start_jump + (asked_bones[0] - carried[0]) * lengths[0];
        let end_jump = elbow_jump + (asked_bones[1] - carried[1]) * lengths[1];
        let mut bones = asked_bones;
        let is_too_fast = (0..2).any(|joint| asked[joint].distance(shown_before[joint]) > pace.speed * seconds);
        self.is_catching_up = elbow_jump.length() > allowed[0] || asked[0].y < room.floors[0] || (!is_end_fixed && (is_too_fast || asked[1].y < room.floors[1] - DEEPEST_STEP || end_jump.length() > allowed[1]));
        let most_bent = before.most_bent_next(room, pace, seconds);
        self.is_catching_up |= !is_end_fixed && asked_bones[0].angle_between(asked_bones[1]) > most_bent;
        if self.is_catching_up {
            let wanted = [0, 1].map(|bone: usize| before.wanted_spin(bone, asked_bones[bone], lengths[bone], pace, seconds));
            let mut change = SpinChange { spins: before.spins, jumps: [start_jump; 2], metres_per_spin: [0, 1].map(|bone: usize| (carried[bone], lengths[bone] * seconds)), allowed };
            // Stopping in time comes before going where the limb is asked to be.
            change.go_toward(before.slowed_before_the_end(before.spins, room, pace, seconds));
            change.go_toward(before.slowed_before_the_end(wanted, room, pace, seconds));
            bones = [0, 1].map(|bone: usize| turned(before.bones[bone], change.spins[bone] * seconds));
            bones = if is_end_fixed { with_end_at(start, asked[1], bones, room) } else { within_room(start, bones, asked_bones, before.hinge, &LimbRoom { most_bent, ..*room }) };
        }
        let hinge = bones[0].cross(bones[1]);
        let start_velocity = (start - before.start) / seconds;
        self.before = Some(ShownLimb {
            start,
            start_velocity,
            start_turn: turn_of_a_start(before.start_velocity, start_velocity),
            bones,
            spins: [0, 1].map(|bone: usize| turn_between(bones_before[bone], bones[bone]) / seconds),
            asked: asked_bones,
            asked_end: asked[1],
            hinge: if hinge.length() > room.least_bent * 0.9 { hinge.normalize() } else { before.hinge },
            trunk_spin,
        });
        self.is_catching_up.then(|| self.before.map(|shown| shown.places(lengths))).flatten()
    }
}

impl ShownLimb {
    // Closes the gap to the asked direction without turning past it.
    fn wanted_spin(&self, bone: usize, asked: Vec3, length: f32, pace: Pace, seconds: f32) -> Vec3 {
        let fastest = pace.speed / length;
        let asked_spin = turn_between(self.asked[bone], asked) / seconds;
        let asked_spin = if asked_spin.length() > fastest { Vec3::ZERO } else { asked_spin };
        let gap = turn_between(turned(self.bones[bone], asked_spin * seconds), asked);
        let angle = gap.length();
        let braking = pace.acceleration * BRAKES_WITH_SHARE / length;
        let closing = (angle / seconds).min((2.0 * braking * angle).sqrt()).min(FASTEST_CATCHING_UP / length);
        (asked_spin + gap.normalize_or_zero() * closing).clamp_length_max(fastest)
    }
}

// Arms and legs go around with a trunk that spins; a slow turn of it leaves them where they are.
fn trunk_spin(turn: Vec3, seconds: f32) -> Vec3 {
    let spin = turn / seconds;
    spin * smooth((spin.length() - SLOWEST_CARRYING_SPIN) / SLOWEST_CARRYING_SPIN)
}

// How fast a joint may still turn when it has to stop over the way that is left.
fn fastest_before_a_stop(way_left: f32, metres: f32, pace: Pace, seconds: f32) -> f32 {
    let way_left = way_left.max(0.0);
    (2.0 * pace.acceleration.min(STOPS_WITH) * BRAKES_WITH_SHARE / metres * way_left).sqrt().min(way_left / seconds)
}

impl ShownLimb {
    // The limb as the spinning trunk takes it along, and how it turns besides that.
    fn going_around(&self, trunk_spin: Vec3, seconds: f32) -> Self {
        let around = Quat::from_scaled_axis(trunk_spin * seconds);
        Self {
            bones: self.bones.map(|bone| (around * bone).normalize()),
            asked: self.asked.map(|bone| (around * bone).normalize()),
            spins: self.spins.map(|spin| around * (spin - self.trunk_spin)),
            hinge: around * self.hinge,
            ..*self
        }
    }

    fn bend_axis(&self) -> Vec3 {
        self.bones[0].cross(self.bones[1]).normalize_or(self.hinge)
    }

    // A limb that folds fast slows down before elbow or knee are closed.
    fn most_bent_next(&self, room: &LimbRoom, pace: Pace, seconds: f32) -> f32 {
        let bent = self.bones[0].angle_between(self.bones[1]);
        let way_left = (room.most_bent - bent).max(0.0);
        bent + (way_left / seconds).min((2.0 * pace.folding / room.lower * way_left).sqrt()) * seconds
    }

    // A limb that runs into the end of its room or into the ground stops over the way that is left.
    fn slowed_before_the_end(&self, [mut upper, mut lower]: [Vec3; 2], room: &LimbRoom, pace: Pace, seconds: f32) -> [Vec3; 2] {
        let fastest_within = |way_left: f32, metres: f32| fastest_before_a_stop(way_left, metres, pace, seconds);
        let axis = self.bend_axis();
        let bent = self.bones[0].angle_between(self.bones[1]);
        let bending = (lower - upper).dot(axis);
        let way_left = if bending > 0.0 { room.most_bent - bent } else { bent - room.least_bent };
        let fastest = fastest_within(way_left, room.lower);
        let too_fast = axis * (bending - bending.clamp(-fastest, fastest));
        let given_on = if bending < 0.0 { room.share_given_on() } else { 0.0 };
        upper += too_fast * given_on;
        lower -= too_fast * (1.0 - given_on);

        let forward = room.hinge.unwrap_or_default().cross(self.bones[0]).normalize_or_zero();
        let straightening = -(lower - upper).cross(self.bones[1]).dot(forward);
        let too_fast = straightening - fastest_within(self.bones[1].dot(forward), room.lower);
        if too_fast > 0.0 {
            let slower = self.bones[1].cross(forward) * too_fast;
            upper -= slower * room.share_given_on();
            lower += slower * (1.0 - room.share_given_on());
        }

        let [_, end] = self.places(room.lengths());
        let falling = -(self.start_velocity + upper.cross(self.bones[0]) * room.upper + lower.cross(self.bones[1]) * room.lower).y;
        let too_fast = falling - fastest_within(end.y - room.floors[1], 1.0);
        let lifting = self.bones[1].cross(Vec3::Y);
        if too_fast > 0.0 && lifting.length() > LEVEL_ENOUGH_TO_LIFT {
            lower += lifting / lifting.length_squared() * (too_fast / room.lower);
        }
        let middle = self.start_velocity + upper.cross(self.bones[0]) * room.upper;
        let speed = middle.length().max((middle + lower.cross(self.bones[1]) * room.lower).length());
        let slowed = (pace.speed / speed.max(1e-3)).min(1.0);
        [upper * slowed, lower * slowed]
    }
}

// Changes how both bones turn, as long as neither joint leaves its carried-on way by more than allowed.
struct SpinChange {
    spins: [Vec3; 2],
    jumps: [Vec3; 2],
    metres_per_spin: [(Vec3, f32); 2],
    allowed: [f32; 2],
}

impl SpinChange {
    fn go_toward(&mut self, wanted: [Vec3; 2]) {
        let missing = [0, 1].map(|bone: usize| wanted[bone] - self.spins[bone]);
        let [upper, lower] = [0, 1].map(|bone: usize| {
            let (direction, metres) = self.metres_per_spin[bone];
            missing[bone].cross(direction) * metres
        });
        let both = largest_share(self.jumps[0], upper, self.allowed[0]).min(largest_share(self.jumps[1], upper + lower, self.allowed[1]));
        self.jumps = [self.jumps[0] + upper * both, self.jumps[1] + (upper + lower) * both];
        let only_lower = largest_share(self.jumps[1], lower * (1.0 - both), self.allowed[1]) * (1.0 - both);
        self.jumps[1] += lower * only_lower;
        self.spins = [self.spins[0] + missing[0] * both, self.spins[1] + missing[1] * (both + only_lower)];
    }
}

fn turn_of_a_start(before: Vec3, now: Vec3) -> Quat {
    match (before.try_normalize(), now.try_normalize()) {
        (Some(before), Some(now)) if before.angle_between(now) < SHARPEST_TURN_OF_A_START => Quat::from_rotation_arc(before, now),
        _ => Quat::IDENTITY,
    }
}

fn turned(direction: Vec3, turn: Vec3) -> Vec3 {
    (Quat::from_scaled_axis(turn) * direction).normalize()
}

fn turn_between(from: Vec3, to: Vec3) -> Vec3 {
    Quat::from_rotation_arc(from, to).to_scaled_axis()
}

// The most of `added` that keeps `start` + its share within `allowed`, or the share that comes nearest.
fn largest_share(start: Vec3, added: Vec3, allowed: f32) -> f32 {
    let (square, along) = (added.length_squared(), start.dot(added));
    if square < 1e-12 {
        return 1.0;
    }
    let under_root = along * along - square * (start.length_squared() - allowed * allowed);
    let share = if under_root > 0.0 { (under_root.sqrt() - along) / square } else { -along / square };
    share.clamp(0.0, 1.0)
}

// A planted foot stays, so the knee goes where both bones meet.
fn with_end_at(start: Vec3, end: Vec3, bones: [Vec3; 2], room: &LimbRoom) -> [Vec3; 2] {
    let middle = nearest_bend(start, end, start + bones[0] * room.upper, room);
    let middle = room.hinge.and_then(|hinge| forward_turn([start, middle, end], hinge)).map_or(middle, |turn| start + turn * (middle - start));
    [(middle - start).normalize_or(bones[0]), (end - middle).normalize_or(bones[1])]
}

// Bends the limb no further than its joint goes, and keeps it out of the ground.
fn within_room(start: Vec3, bones: [Vec3; 2], asked: [Vec3; 2], hinge_before: Vec3, room: &LimbRoom) -> [Vec3; 2] {
    let [upper, lower] = nearest_allowed_bend([raised(bones[0], start.y, room.upper, room.floors[0]), bones[1]], asked, hinge_before, room);
    let middle = start + upper * room.upper;
    let end = middle + lower * room.lower;
    if end.y >= room.floors[1] {
        let turn = room.hinge.and_then(|hinge| forward_turn([start, middle, end], hinge)).unwrap_or(Quat::IDENTITY);
        return [(turn * upper).normalize(), (turn * lower).normalize()];
    }
    with_end_at(start, on_the_floor(start, end, room), [upper, lower], room)
}

fn nearest_allowed_bend(bones: [Vec3; 2], asked: [Vec3; 2], hinge_before: Vec3, room: &LimbRoom) -> [Vec3; 2] {
    let stopped = stopped_at_the_joint(bones, hinge_before, room);
    let [upper, lower] = [bones[0] * room.upper, bones[1] * room.lower];
    let Some((hinge, turn)) = room.hinge.and_then(|hinge| Some((hinge, forward_turn([Vec3::ZERO, upper, upper + lower], hinge)?))) else {
        return stopped;
    };
    // A bent knee can also turn forward around the line from hip to ankle, which leaves the foot where it is.
    let knee = turn * upper;
    let farthest = |[upper, lower]: [Vec3; 2]| {
        let middle = upper - bones[0];
        (middle * room.upper).length().max((middle * room.upper + (lower - bones[1]) * room.lower).length())
    };
    // Or the leg goes the rest of the way to where it is asked to be.
    let hurried = share_toward(bones, asked, |[upper, lower]| forward_turn([Vec3::ZERO, upper * room.upper, upper * room.upper + lower * room.lower], hinge).is_none());
    let turned = [knee.normalize(), (upper + lower - knee).normalize()];
    [turned, hurried].into_iter().fold(stopped, |nearest, other| if farthest(other) < farthest(nearest) { other } else { nearest })
}

// The first place on the way to the asked one that is allowed.
fn share_toward(bones: [Vec3; 2], asked: [Vec3; 2], is_allowed: impl Fn([Vec3; 2]) -> bool) -> [Vec3; 2] {
    let at = |share: f32| [0, 1].map(|bone: usize| turned(bones[bone], turn_between(bones[bone], asked[bone]) * share));
    let (mut too_little, mut enough) = (0.0, 1.0);
    for _ in 0..SHARE_STEPS {
        let middle = (too_little + enough) * 0.5;
        if is_allowed(at(middle)) { enough = middle } else { too_little = middle }
    }
    at(enough)
}

fn stopped_at_the_joint([mut upper, mut lower]: [Vec3; 2], hinge_before: Vec3, room: &LimbRoom) -> [Vec3; 2] {
    let free = lower;
    let side = room.hinge.unwrap_or(hinge_before).cross(upper).normalize_or_zero();
    // A shoulder turns an elbow to any side, a hip does not do that with a knee.
    if room.hinge.is_some() {
        lower = (lower - side * (lower.dot(side) + STRAIGHT_ENOUGH).min(0.0)).normalize_or(upper);
    }
    let bent = upper.angle_between(lower);
    let is_overstretched = bent < room.least_bent || free != lower;
    if bent < room.least_bent || bent > room.most_bent {
        let axis = upper.cross(if bent < room.least_bent { side } else { lower }).try_normalize().unwrap_or_else(|| upper.any_orthonormal_vector());
        lower = turned(upper, axis * bent.clamp(room.least_bent, room.most_bent));
    }
    if is_overstretched {
        let given_on = turn_between(lower, free) * room.share_given_on();
        upper = turned(upper, given_on);
        lower = turned(lower, given_on);
    }
    [upper, lower]
}

// Straight above the place where the end is, as far as the limb reaches.
fn on_the_floor(start: Vec3, end: Vec3, room: &LimbRoom) -> Vec3 {
    let drop = room.floors[1] - start.y;
    let level = (end - start).with_y(0.0);
    let [nearest, farthest] = [room.shortest, (room.upper + room.lower) * LONGEST_STRETCH].map(|reach| (reach * reach - drop * drop).max(0.0).sqrt());
    start + Vec3::Y * drop + level.normalize_or(Vec3::X) * level.length().clamp(nearest, farthest)
}

// The nearest direction in which a bone that begins at this height ends above the floor.
fn raised(bone: Vec3, height: f32, length: f32, floor: f32) -> Vec3 {
    let lowest = ((floor - height) / length).min(1.0);
    if bone.y >= lowest {
        return bone;
    }
    let level = bone.with_y(0.0).normalize_or(Vec3::X);
    level * (1.0 - lowest * lowest).max(0.0).sqrt() + Vec3::Y * lowest
}

// The elbow or knee nearest to the wanted place that both bones allow.
fn nearest_bend(start: Vec3, end: Vec3, wanted: Vec3, room: &LimbRoom) -> Vec3 {
    let (line, distance) = ((end - start).normalize_or(Vec3::NEG_Y), start.distance(end));
    let along = (room.upper * room.upper - room.lower * room.lower + distance * distance) / (2.0 * distance);
    let aside = (wanted - start) - line * (wanted - start).dot(line);
    let bend = aside.try_normalize().unwrap_or_else(|| line.any_orthonormal_vector());
    start + line * along + bend * (room.upper * room.upper - along * along).max(0.0).sqrt()
}
