use glam::Vec3;

// The largest change of speed between two frames that still looks like one movement, in metres per second.
pub const UNSEEN_CHANGE: f32 = 2.2;
// Nobody asks a limb for more on purpose, except in a blow or a roll.
pub const LARGEST_ASKED_CHANGE: f32 = 7.0;
// Not even a blow or a roll swings an elbow or knee like this: it has flipped to its other side.
pub const LARGEST_INTENDED_CHANGE: f32 = 13.0;
// A blow lands where it was aimed, unless its elbow would have to whip around like this.
const WILDEST_ELBOW_CHANGE: f32 = 25.0;
// A blow that started late still has to arrive in time.
const HURRIED_CHANGE: f32 = 6.0;
// A tool leaves the hand only 0.17 s after the throw begins.
const THROWING_CHANGE: f32 = 8.0;
const FASTEST_CALM_JOINT: f32 = 11.5;
const FASTEST_CATCHING_UP: f32 = 6.0;
const FOLLOWS_A_PLANTED_FOOT_WITHIN: f32 = 0.01;
// Only for a limb that would run into the end of its reach.
const HARDEST_BRAKE: f32 = 7.5;
const LIFT_BY_DISTANCE: f32 = 0.5;
const LOWEST_LIFT: f32 = 0.01;
const HIGHEST_LIFT: f32 = 0.03;
const FASTEST_LIFT: f32 = 1.5;
const STRAIGHTEST_SHARE: f32 = 0.999;
const PASSES: usize = 6;
const BRAKES_WITH_SHARE: f32 = 0.6;
const CAUGHT_UP_WITHIN: f32 = 0.006;

#[derive(Clone, Copy, PartialEq)]
pub enum Haste {
    Calm,
    // The speed of the movement before may still be there.
    Surprised,
    Hurried,
    Throwing,
}

#[derive(Clone, Copy)]
pub struct LimbRoom {
    pub upper: f32,
    pub lower: f32,
    pub shortest: f32,
    pub longest: f32,
    // The end of the limb stays above it.
    pub floor: f32,
}

impl LimbRoom {
    // A limb that is already bent or stretched further may stay so.
    fn including(&self, distance: f32) -> Self {
        let straight = (self.upper + self.lower) * STRAIGHTEST_SHARE;
        Self { shortest: self.shortest.min(distance), longest: self.longest.max(distance.min(straight)), ..*self }
    }
}

#[derive(Clone, Copy)]
struct ShownJoint {
    asked: Vec3,
    shown: Vec3,
    velocity: Vec3,
}

impl ShownJoint {
    // Keeps its momentum and closes the gap to the asked place without running past it.
    fn next(&self, asked: Vec3, haste: Haste, seconds: f32) -> Vec3 {
        let gap = asked - self.shown;
        let distance = gap.length();
        let asked_velocity = (asked - self.asked) / seconds;
        let is_too_fast = self.velocity.length() > FASTEST_CALM_JOINT;
        let largest_change = match haste {
            Haste::Throwing => THROWING_CHANGE,
            Haste::Hurried => HURRIED_CHANGE,
            Haste::Calm if is_too_fast => HURRIED_CHANGE,
            _ => UNSEEN_CHANGE,
        };
        let braking = largest_change / seconds * BRAKES_WITH_SHARE;
        let left_behind = self.asked - self.shown;
        let closing = (left_behind.length() / seconds).min((2.0 * braking * left_behind.length()).sqrt()).min(FASTEST_CATCHING_UP);
        let wanted = if distance < CAUGHT_UP_WITHIN { gap / seconds } else { asked_velocity + left_behind.normalize_or_zero() * closing };
        let wanted = if matches!(haste, Haste::Hurried | Haste::Throwing) { wanted } else { wanted.clamp_length_max(FASTEST_CALM_JOINT) };
        let velocity = self.velocity + (wanted - self.velocity).clamp_length_max(largest_change);
        self.shown + velocity * seconds
    }

    fn carried_on(&self, seconds: f32) -> Vec3 {
        self.shown + self.velocity * seconds
    }

    fn moved_to(&self, asked: Vec3, shown: Vec3, seconds: f32) -> Self {
        Self { asked, shown, velocity: (shown - self.shown) / seconds }
    }
}

// The last word on elbow and hand or knee and ankle. Steps before it may bend, stretch or let go of a limb at once.
#[derive(Clone, Copy, Default)]
pub struct LimbPace {
    before: Option<[ShownJoint; 2]>,
    is_catching_up: bool,
    was_end_fixed: bool,
}

impl LimbPace {
    // From now on the limb may not follow at once.
    pub fn start_catching_up(&mut self) {
        self.is_catching_up = true;
    }

    // A foot on its way to its place stays off the ground.
    pub fn lifted_floor(&self, floor: f32, asked_end: Vec3, seconds: f32) -> f32 {
        self.before.filter(|_| self.is_catching_up).map_or(floor, |[_, end]| {
            let away = ((end.shown - asked_end) * Vec3::new(1.0, 0.0, 1.0)).length();
            if away < CAUGHT_UP_WITHIN {
                return floor;
            }
            let clearance = (away * LIFT_BY_DISTANCE).clamp(LOWEST_LIFT, HIGHEST_LIFT);
            floor + clearance.min((end.shown.y - floor).max(0.0) + FASTEST_LIFT * seconds)
        })
    }

    pub fn has_to_rush(&self, asked: [Vec3; 2], seconds: f32) -> bool {
        self.before.is_some_and(|before| (0..2).any(|joint| asked[joint].distance(before[joint].shown) > FASTEST_CALM_JOINT * seconds))
    }

    pub fn has_to_jump(&self, asked: [Vec3; 2], allowed_change: f32, may_end_jump: bool, seconds: f32) -> bool {
        let watched = if may_end_jump { 0..1 } else { 0..2 };
        self.before.is_some_and(|before| watched.clone().any(|joint: usize| asked[joint].distance(before[joint].carried_on(seconds)) > allowed_change * seconds))
    }

    // Returns where the middle and the end of the limb are shown.
    pub fn follow(&mut self, start: Vec3, asked: [Vec3; 2], room: &LimbRoom, haste: Haste, may_end_jump: bool, is_end_fixed: bool, bent_right: impl Fn([Vec3; 3]) -> Vec3, seconds: f32) -> Option<[Vec3; 2]> {
        if seconds < 1e-4 && let Some(before) = self.before {
            return self.is_catching_up.then(|| before.map(|joint| joint.shown));
        }
        let Some(before) = self.before else {
            self.before = Some(asked.map(|place| ShownJoint { asked: place, shown: place, velocity: Vec3::ZERO }));
            return None;
        };
        let was_end_fixed = std::mem::replace(&mut self.was_end_fixed, is_end_fixed);
        let is_end_fixed = is_end_fixed && was_end_fixed && before[1].shown.distance(before[1].asked) < FOLLOWS_A_PLANTED_FOOT_WITHIN;
        let mut shown = asked;
        self.is_catching_up &= !is_end_fixed;
        if self.is_catching_up {
            let room = &room.including(start.distance(asked[1])).including(start.distance(before[1].shown));
            let mut next = [0, 1].map(|joint: usize| before[joint].next(asked[joint], haste, seconds));
            let arrives_as_asked = may_end_jump && before[1].shown.distance(before[1].asked) < CAUGHT_UP_WITHIN;
            next[1] = braked_in_reach(start, &before[1], next[1], room, seconds);
            let bend_as_asked = nearest_bend(start, asked[1], next[0], room);
            let can_elbow_follow = bend_as_asked.distance(before[0].carried_on(seconds)) < WILDEST_ELBOW_CHANGE * seconds;
            let [middle, end] = if arrives_as_asked && can_elbow_follow { [bend_as_asked, asked[1]] } else { nearest_limb(start, next, room) };
            shown = [bent_right([start, middle, end]), end];
            let is_near = |joint: usize| shown[joint].distance(asked[joint]) < CAUGHT_UP_WITHIN;
            self.is_catching_up = !(is_near(0) && is_near(1));
        }
        self.before = Some(std::array::from_fn(|joint| before[joint].moved_to(asked[joint], shown[joint], seconds)));
        (shown != asked).then_some(shown)
    }
}

// The places nearest to the wanted ones that both bones allow.
fn nearest_limb(start: Vec3, [mut middle, mut end]: [Vec3; 2], room: &LimbRoom) -> [Vec3; 2] {
    for _ in 0..PASSES {
        middle = start + (middle - start).normalize_or(Vec3::NEG_Y) * room.upper;
        let missing = (end - middle).normalize_or(Vec3::NEG_Y) * (room.lower - end.distance(middle)) * 0.5;
        (middle, end) = (middle - missing, end + missing);
        end.y = end.y.max(room.floor);
    }
    let end = within_reach(start, end, room);
    [nearest_bend(start, end, middle, room), end]
}

fn within_reach(start: Vec3, end: Vec3, room: &LimbRoom) -> Vec3 {
    let reach = end - start;
    let distance = reach.length().clamp(room.shortest, room.longest);
    let nearest = start + reach.normalize_or(Vec3::NEG_Y) * distance;
    if nearest.y >= room.floor {
        return nearest;
    }
    let drop = room.floor - start.y;
    let aside = (distance * distance - drop * drop).max(0.0).sqrt();
    start + Vec3::Y * drop + reach.with_y(0.0).normalize_or(Vec3::X) * aside
}

// Spreads the stop at the end of the reach evenly over the way that is left.
fn braked_in_reach(start: Vec3, before: &ShownJoint, next: Vec3, room: &LimbRoom, seconds: f32) -> Vec3 {
    let outward = (before.shown - start).normalize_or(Vec3::NEG_Y);
    let distance = before.shown.distance(start);
    let speed = before.velocity.dot(outward);
    let way_left = if speed > 0.0 { room.longest - distance } else { distance - room.shortest };
    let brake = speed * speed / (2.0 * way_left.max(0.0) / seconds + speed.abs()).max(1e-4);
    if brake < UNSEEN_CHANGE {
        return next;
    }
    let velocity = (next - before.shown) / seconds;
    let slowest = speed.abs() - brake;
    let too_fast = (velocity.dot(outward) * speed.signum() - slowest).max(0.0);
    let change = velocity - outward * speed.signum() * too_fast - before.velocity;
    before.shown + (before.velocity + change.clamp_length_max(HARDEST_BRAKE)) * seconds
}

// The elbow or knee nearest to the wanted place that both bones allow.
fn nearest_bend(start: Vec3, end: Vec3, wanted: Vec3, room: &LimbRoom) -> Vec3 {
    let (line, distance) = ((end - start).normalize_or(Vec3::NEG_Y), start.distance(end));
    let along = (room.upper * room.upper - room.lower * room.lower + distance * distance) / (2.0 * distance);
    let aside = (wanted - start) - line * (wanted - start).dot(line);
    let bend = aside.try_normalize().unwrap_or_else(|| line.any_orthonormal_vector());
    start + line * along + bend * (room.upper * room.upper - along * along).max(0.0).sqrt()
}
