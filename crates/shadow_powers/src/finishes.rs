//! What a victory looks like around the beaten fighter: every winner has a finish of its own.

use crate::arena::ArenaStage;
use crate::canvas::{Canvas, light, paint};
use crate::effects::{BLOOD, DUST, Effects, FIRE, ICE, SAND, SAND_DUST, SPARKS, Shape};
use crate::figures::{draw_chain, draw_crescent, draw_crow, draw_hand, draw_petal, draw_snake, draw_star};
use crate::particles::{Burst, Particles};
use crate::session::{FightRoom, Session};
use crate::view::View;
use crate::warriors::{WarriorStage, WarriorSystems};
use bevy::prelude::*;
use fight_core::{FightEvent, FighterName, FighterState, team_of};
use fight_motion::{BodyPoints, Defeat};
use std::f32::consts::{PI, TAU};

const LONGEST_FINISH_SECONDS: f32 = 2.6;
const WATER: LinearRgba = LinearRgba::rgb(0.5, 0.95, 0.95);
const VENOM_SMOKE: LinearRgba = LinearRgba::rgb(0.05, 0.22, 0.01);

/// One beaten fighter on the way down. `style` names the winner, whose finish it is.
#[derive(Clone, Copy)]
pub struct Finish {
    pub style: FighterName,
    pub winner: usize,
    pub victim: usize,
    /// The last defeat of a round plays in full; others are quicker, because friends fight on.
    pub ends_the_round: bool,
    /// Seconds of the finish, which runs slowly while the fight is in slow motion.
    pub seconds: f32,
    seconds_before: f32,
}

impl Finish {
    pub fn defeat(&self) -> Defeat {
        Defeat { winner: self.style, ends_the_round: self.ends_the_round }
    }

    pub fn has_just_started(&self) -> bool {
        self.seconds_before < 0.0
    }

    /// True in the one frame in which the finish passes this moment.
    pub fn is_passing(&self, moment: f32) -> bool {
        self.seconds_before < moment && self.seconds >= moment
    }
}

#[derive(Resource, Default)]
pub struct Finishes {
    pub running: Vec<Finish>,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Finishes>()
        // The body has to know at once how to fall.
        .add_systems(Update, notice_defeats.after(crate::session::SessionSystems).before(WarriorSystems))
        .add_systems(Update, show_finishes.after(WarriorSystems));
}

/// The one whose blow took the last health.
fn winner_over(victim: usize, moments: &[FightEvent], session: &Session) -> Option<usize> {
    moments
        .iter()
        .rev()
        .find_map(|moment| match *moment {
            FightEvent::Hit { attacker, victim: struck, is_blocked: false, .. } if struck == victim => Some(attacker),
            FightEvent::PaidBack { player, attacker } if attacker == victim => Some(player),
            _ => None,
        })
        .or_else(|| (!session.after.is_team_fight()).then_some(1 - victim))
}

fn notice_defeats(room: Res<FightRoom>, mut finishes: ResMut<Finishes>) {
    let Some(session) = &room.session else {
        finishes.running.clear();
        return;
    };
    let fighters = session.after.fighters();
    finishes.running.retain(|finish| fighters.get(finish.victim).is_some_and(|victim| victim.is_defeated() && victim.state == FighterState::Fallen));
    for fighter in fighters.iter().filter(|fighter| fighter.is_defeated() && fighter.state == FighterState::Fallen) {
        let victim = fighter.player;
        let clock = fighter.state_centiticks as f32 / 6000.0;
        if let Some(finish) = finishes.running.iter_mut().find(|finish| finish.victim == victim) {
            finish.seconds_before = finish.seconds;
            finish.seconds = clock * finish.defeat().playback_speed();
            continue;
        }
        let Some(winner) = winner_over(victim, &room.moments, session) else { continue };
        let ends_the_round = fighters.iter().filter(|other| team_of(other.player) == team_of(victim)).all(|other| other.is_defeated());
        let finish = Finish { style: fighters[winner].name, winner, victim, ends_the_round, seconds: 0.0, seconds_before: -1.0 };
        finishes.running.push(finish);
    }
}

/// Everything a finish is drawn with.
struct Scene<'a> {
    finish: Finish,
    body: BodyPoints,
    winner: BodyPoints,
    color: LinearRgba,
    /// How many small things may appear in this frame: the same number each second at any frame rate.
    puffs: usize,
    canvas: &'a mut Canvas,
    particles: &'a mut Particles,
    effects: &'a mut Effects,
    arena: &'a mut ArenaStage,
    view: &'a mut View,
}

fn show_finishes(
    time: Res<Time>,
    room: Res<FightRoom>,
    finishes: Res<Finishes>,
    stage: Res<WarriorStage>,
    mut canvas: ResMut<Canvas>,
    mut particles: ResMut<Particles>,
    mut effects: ResMut<Effects>,
    mut arena: ResMut<ArenaStage>,
    mut view: ResMut<View>,
) {
    if room.session.is_none() {
        return;
    }
    for finish in finishes.running.iter().filter(|finish| finish.seconds < LONGEST_FINISH_SECONDS) {
        let points_of = |slot: usize| stage.frames[slot].as_ref().map(|frame| frame.points);
        let Some(body) = points_of(finish.victim) else { continue };
        let puffs = usize::from(!room.is_paused() && particles.chance() < time.delta_secs() * 60.0);
        let mut scene = Scene {
            finish: *finish,
            body,
            winner: points_of(finish.winner).unwrap_or(body),
            color: stage.color_of(finish.winner),
            puffs,
            canvas: &mut canvas,
            particles: &mut particles,
            effects: &mut effects,
            arena: &mut arena,
            view: &mut view,
        };
        scene.show();
    }
}

/// 0 before `from`, 1 between `from` and `until`, and a soft way in and out.
fn presence(seconds: f32, from: f32, until: f32, fade: f32) -> f32 {
    let share = ((seconds - from) / fade).min((until - seconds) / fade).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

fn around(turn: f32) -> Vec3 {
    Vec3::new(turn.cos(), 0.0, turn.sin())
}

fn chance_of(number: f32) -> f32 {
    ((number * 12.9898).sin() * 43_758.547).fract().abs()
}

impl Scene<'_> {
    fn clock(&self) -> f32 {
        self.finish.seconds
    }

    fn floor(&self) -> Vec3 {
        self.body.hips.with_y(0.03)
    }

    fn joints(&self) -> [Vec3; 7] {
        let BodyPoints { head, chest, hips, hands, feet } = self.body;
        [head, chest, hips, hands[0], hands[1], feet[0], feet[1]]
    }

    fn random_joint(&mut self) -> Vec3 {
        let index = (self.particles.chance() * 6.99) as usize;
        self.joints()[index]
    }

    fn jolt(&mut self, strength: f32) {
        if self.finish.ends_the_round {
            self.view.shake(strength);
        }
    }

    fn land(&mut self, moment: f32, strength: f32) {
        if self.finish.is_passing(moment) {
            let floor = self.floor();
            self.effects.add(Shape::FloorRing { reach: 0.8 + strength }, floor, DUST, 0.4);
            self.particles.smoke(floor + Vec3::Y * 0.08, DUST, 0.3 + strength * 0.3, 8 + (strength * 10.0) as usize);
            self.jolt(strength * 0.6);
        }
    }

    fn break_ground(&mut self, reach: f32, rocks: usize, color: LinearRgba) {
        let floor = self.floor();
        let seed = self.particles.chance() * 100.0;
        self.effects.add(Shape::Cracks { seed, reach }, floor, color, 1.0);
        self.effects.add(Shape::FloorRing { reach: reach * 1.3 }, floor, color, 0.4);
        self.particles.smoke(floor + Vec3::Y * 0.1, DUST, 0.45, 9);
        for _ in 0..rocks {
            let velocity = Vec3::new(self.particles.spread() * 2.0, 2.2 + self.particles.chance() * 1.6, self.particles.spread() * 2.0);
            let radius = 0.04 + self.particles.chance() * 0.06;
            self.effects.add(Shape::Rock { velocity, radius }, floor, FIRE, 0.8);
        }
    }

    /// Ribbons that wind up around the body.
    fn swirl(&mut self, height: f32, reach: f32, turns_per_second: f32, color: LinearRgba, strength: f32) {
        let (middle, clock) = (self.body.hips.with_y(0.0), self.clock());
        for strand in 0..4 {
            let line: Vec<_> = (0..=18)
                .map(|step| {
                    let share = step as f32 / 18.0;
                    let turn = clock * turns_per_second * TAU + strand as f32 / 4.0 * TAU + share * 5.5;
                    let edge = (share * PI).sin();
                    let place = middle + around(turn) * reach * (0.55 + share * 0.6) + Vec3::Y * (0.05 + share * height);
                    (place, 0.012 + 0.03 * edge, light(color, strength * edge))
                })
                .collect();
            self.canvas.ribbon(&line);
        }
    }

    fn beam(&mut self, top: f32, width: f32, color: LinearRgba, strength: f32) {
        let floor = self.floor();
        self.canvas.ribbon(&[(floor, width, light(color, strength)), (floor + Vec3::Y * top * 0.6, width * 0.9, light(color, strength * 0.7)), (floor + Vec3::Y * top, width * 0.7, light(color, 0.0))]);
        self.canvas.floor_ring(floor, width * 1.3, width * 0.7, light(color, strength * 0.5));
    }

    /// Jagged lines of light from joint to joint.
    fn arcs(&mut self, color: LinearRgba, strength: f32) {
        let joints = self.joints();
        let flicker = (self.clock() * 28.0).floor();
        for (arc, [from, to]) in [[0, 3], [1, 4], [2, 5], [2, 6], [0, 2], [3, 5]].into_iter().enumerate() {
            let wander = |step: usize| chance_of(flicker * 3.7 + arc as f32 * 17.1 + step as f32 * 5.3) - 0.5;
            if wander(50) < -0.1 {
                continue;
            }
            let (from, to) = (joints[from], joints[to]);
            let points: Vec<Vec3> = (0..=7)
                .map(|step| {
                    let share = step as f32 / 7.0;
                    from.lerp(to, share) + (self.canvas.right * wander(step) + self.canvas.up * wander(step + 20)) * 0.3 * (share * PI).sin()
                })
                .collect();
            for (width, shade, brightness) in [(0.05, color, 0.5), (0.011, LinearRgba::rgb(1.6, 1.8, 2.2), 1.2)] {
                let line: Vec<_> = points.iter().map(|point| (*point, width, light(shade, brightness * strength))).collect();
                self.canvas.ribbon(&line);
            }
        }
    }

    fn sparkle(&mut self, place: Vec3, color: LinearRgba, count: usize, rising: f32) {
        self.particles.burst(place, color, Burst { count: count * self.puffs, speed: 0.9, gravity: -rising, upward: rising * 0.4, radius: 0.02, lifetime_seconds: 0.7, ..default() });
    }

    fn show(&mut self) {
        match self.finish.style {
            FighterName::Leo => self.burn(),
            FighterName::Kai => self.electrify(),
            FighterName::Axel => self.freeze(),
            FighterName::Jonah => self.drive_into_ground(),
            FighterName::Mira => self.spin_in_gust(),
            FighterName::Kenji => self.cut_late(),
            FighterName::Tara => self.poison(),
            FighterName::Brutus => self.fling(),
            FighterName::Veer => self.raise_into_light(),
            FighterName::Ishani => self.pin_with_trident(),
            FighterName::Morgan => self.wash_away(),
            FighterName::Kaal => self.fold_into_void(),
            FighterName::Zara => self.screw_into_sand(),
            FighterName::Bagha => self.maul(),
            FighterName::Nyra => self.drain(),
            FighterName::Otto => self.blow_up(),
            FighterName::Hana => self.cover_in_petals(),
            FighterName::Vikram => self.drum_down(),
            FighterName::Dhruv => self.press_with_star(),
            FighterName::Rook => self.pull_by_chains(),
            FighterName::Raven => self.lift_by_crows(),
            FighterName::Tusk => self.toss(),
            FighterName::Djinn => self.wrap_in_smoke(),
            FighterName::Naga => self.bite(),
            FighterName::Luna => self.lay_in_moonlight(),
            FighterName::Tenzin => self.push_with_palm(),
        }
    }

    fn burn(&mut self) {
        let clock = self.clock();
        let heat = presence(clock, 0.02, 2.3, 0.3);
        for _ in 0..3 {
            let joint = self.random_joint();
            let size = 0.1 + 0.16 * heat;
            self.particles.flame(joint, FIRE, size, if clock < 1.7 { self.puffs } else { self.puffs * usize::from(clock < 2.3) });
        }
        self.particles.smoke(self.body.chest + Vec3::Y * 0.3, LinearRgba::rgb(0.012, 0.008, 0.006), 0.3, self.puffs * usize::from(clock > 0.5));
        self.sparkle(self.body.hips, FIRE, usize::from(clock < 2.0), 2.2);
        self.canvas.floor_ring(self.floor(), 0.5, 0.35, light(FIRE, 0.35 * heat));
        self.arena.shine(self.body.chest, FIRE, 9.0 * heat);
        if self.finish.is_passing(0.45) {
            self.effects.add(Shape::Pillar { width: 0.35 }, self.floor(), FIRE, 0.4);
            self.particles.flame(self.body.chest, FIRE, 0.5, 20);
        }
        self.land(1.62, 0.3);
    }

    fn electrify(&mut self) {
        let clock = self.clock();
        let strength = presence(clock, 0.0, 1.0, 0.06) + 0.35 * presence(clock, 1.0, 2.0, 0.2);
        self.arcs(self.color, strength);
        for strike in [0.02, 0.24, 0.5, 0.78] {
            if self.finish.is_passing(strike) {
                let seed = self.particles.chance() * 100.0;
                self.effects.add(Shape::Bolt { seed }, self.body.head, self.color, 0.16);
                self.effects.add(Shape::FloorRing { reach: 1.0 }, self.floor(), self.color, 0.25);
                self.particles.burst(self.body.hips, self.color, Burst { count: 16, speed: 4.5, radius: 0.02, ..default() });
                self.arena.shine(self.body.chest, self.color, 24.0);
                self.jolt(0.25);
            }
        }
        self.land(1.55, 0.25);
    }

    fn freeze(&mut self) {
        let clock = self.clock();
        if self.finish.is_passing(0.04) {
            for spike in 0..10 {
                let place = self.floor() + around(spike as f32 / 10.0 * TAU) * (0.22 + 0.2 * chance_of(spike as f32));
                let tilt = around(spike as f32 / 10.0 * TAU) * 0.25;
                self.effects.add(Shape::Spike { height: 0.3 + 0.45 * chance_of(spike as f32 + 9.0), tilt }, place, ICE, 1.0);
            }
            self.particles.smoke(self.body.hips, LinearRgba::rgb(0.06, 0.12, 0.16), 0.6, 10);
        }
        let frozen = presence(clock, 0.0, 1.34, 0.1);
        let joints = self.joints();
        for (index, joint) in joints.into_iter().enumerate() {
            for needle in 0..3 {
                let number = (index * 3 + needle) as f32;
                let way = (around(number * 2.4) + Vec3::Y * (chance_of(number) - 0.3)).normalize();
                let grown = frozen * (clock * 5.0 - chance_of(number + 4.0)).clamp(0.0, 1.0);
                self.canvas.ribbon(&[(joint, 0.035 * grown, [0.1, 0.4, 0.6, 0.7 * grown]), (joint + way * 0.24 * grown, 0.0, [0.5, 0.95, 1.2, 0.8 * grown])]);
            }
            self.canvas.disc(joint, 0.2, light(ICE, 0.1 * frozen));
        }
        if self.finish.is_passing(1.34) {
            for joint in joints {
                self.particles.burst(joint, ICE, Burst { count: 14, speed: 3.4, upward: 1.2, radius: 0.03, lifetime_seconds: 0.8, ..default() });
            }
            self.effects.add(Shape::Splinters { push: Vec3::Y * 0.3, seed: 3.0, reach: 1.2 }, self.body.hips, ICE, 0.3);
            self.arena.shine(self.body.hips, ICE, 18.0);
        }
        self.land(1.34, 0.6);
    }

    fn drive_into_ground(&mut self) {
        for (moment, reach, rocks) in [(0.2, 1.1, 3), (0.72, 1.5, 4), (1.2, 2.1, 7)] {
            if self.finish.is_passing(moment) {
                self.break_ground(reach, rocks, self.color);
                let above = self.body.chest + Vec3::Y * 1.4;
                self.effects.add(Shape::Pillar { width: 0.22 }, self.floor(), self.color, 0.22);
                self.particles.burst(above, self.color, Burst { count: 18, speed: 1.2, push: Vec3::NEG_Y * 9.0, ..default() });
                self.jolt(0.3 + reach * 0.25);
            }
        }
    }

    fn spin_in_gust(&mut self) {
        let strength = presence(self.clock(), 0.04, 1.35, 0.25);
        self.swirl(2.3, 0.75, 1.9, self.color, 0.75 * strength);
        self.swirl(1.5, 1.1, 1.3, LinearRgba::rgb(0.6, 0.8, 0.75), 0.3 * strength);
        if strength > 0.3 {
            let turn = self.particles.chance() * TAU;
            let place = self.floor() + around(turn) * 0.9;
            self.particles.burst(place, self.color, Burst { count: 2 * self.puffs, speed: 0.6, gravity: -6.0, radius: 0.018, push: around(turn + PI * 0.5) * 4.0, ..default() });
            self.particles.smoke(place, DUST, 0.25, self.puffs);
        }
        self.land(1.5, 0.4);
    }

    fn cut_late(&mut self) {
        let clock = self.clock();
        let (right, up) = (self.canvas.right, self.canvas.up);
        let along = (right + up * 0.45).normalize();
        let shown = presence(clock, 0.3, 0.72, 0.09);
        let grown = ((clock - 0.3) / 0.22).clamp(0.0, 1.0);
        let middle = self.body.chest.lerp(self.body.hips, 0.3) + (self.canvas.eye - self.body.chest).normalize_or_zero() * 0.25;
        let (from, to) = (middle - along * 0.95, middle - along * 0.95 + along * 1.9 * grown);
        for (width, shade, brightness) in [(0.06, self.color, 0.7), (0.012, LinearRgba::rgb(1.6, 1.5, 1.9), 1.4)] {
            self.canvas.ribbon(&[(from, 0.0, light(shade, brightness * shown)), (from.midpoint(to), width, light(shade, brightness * shown)), (to, 0.0, light(shade, brightness * shown))]);
        }
        if self.finish.is_passing(0.62) {
            self.effects.add(Shape::Slash { tilt: 0.45 }, middle, self.color, 0.25);
            self.particles.spray(middle, BLOOD, Burst { count: 26, speed: 2.4, upward: 1.0, gravity: 9.0, radius: 0.026, lifetime_seconds: 0.6, push: along * 3.0 });
            self.particles.smoke(self.body.hips, LinearRgba::BLACK, 0.5, 10);
            self.arena.shine(middle, self.color, 16.0);
            self.jolt(0.35);
        }
        self.land(1.66, 0.2);
    }

    fn poison(&mut self) {
        let clock = self.clock();
        let strength = presence(clock, 0.05, 2.2, 0.3);
        let mouth = self.body.head;
        if clock < 2.0 {
            self.particles.smoke(mouth, VENOM_SMOKE, 0.28, self.puffs);
            self.sparkle(self.body.chest, self.color, 1, 1.4);
        }
        for bubble in 0..12 {
            let number = bubble as f32;
            let rise = (clock * (0.5 + chance_of(number) * 0.5) + chance_of(number + 3.0)).fract();
            let place = self.body.hips.with_y(0.1) + around(number * 2.4) * (0.15 + 0.3 * chance_of(number + 7.0)) + Vec3::Y * rise * 1.7;
            self.canvas.disc(place, 0.05 + 0.04 * chance_of(number + 1.0), light(self.color, 0.8 * strength * (rise * PI).sin()));
        }
        self.canvas.floor_ring(self.floor(), 0.55, 0.45, light(self.color, 0.16 * strength));
        self.land(1.78, 0.2);
    }

    fn fling(&mut self) {
        let clock = self.clock();
        if self.finish.is_passing(0.03) {
            self.effects.add(Shape::Ring { reach: 1.5 }, self.body.hips, SPARKS, 0.3);
            self.particles.burst(self.body.hips, SPARKS, Burst { count: 50, speed: 7.0, ..default() });
            self.jolt(1.0);
        }
        if clock < 1.2 && clock > 0.1 {
            self.particles.smoke(self.body.hips, DUST, 0.3, self.puffs * 2);
        }
        for (moment, reach, rocks) in [(0.74, 1.5, 7), (1.16, 0.8, 3)] {
            if self.finish.is_passing(moment) {
                self.break_ground(reach, rocks, SPARKS);
                self.jolt(reach * 0.6);
            }
        }
    }

    fn raise_into_light(&mut self) {
        let strength = presence(self.clock(), 0.05, 1.9, 0.35);
        self.beam(6.0, 0.62, self.color, 0.32 * strength);
        self.beam(6.0, 0.22, LinearRgba::rgb(1.2, 1.0, 0.6), 0.4 * strength);
        draw_star(self.canvas, self.body.chest, 0.75 * strength, self.clock() * 0.9, self.color, 0.6 * strength);
        if strength > 0.2 {
            let place = self.floor() + around(self.particles.chance() * TAU) * 0.5;
            self.sparkle(place, LinearRgba::rgb(1.2, 0.8, 0.3), 2, 3.0);
        }
        self.arena.shine(self.body.chest, self.color, 16.0 * strength);
        self.land(1.85, 0.15);
    }

    fn pin_with_trident(&mut self) {
        let clock = self.clock();
        if self.finish.is_passing(0.24) {
            self.effects.add(Shape::Trident { from_height: 4.5 }, self.floor() + self.canvas.right * 0.12, self.color, 0.75);
        }
        if self.finish.is_passing(0.36) {
            self.break_ground(1.1, 2, self.color);
            self.particles.burst(self.body.hips, self.color, Burst { count: 40, speed: 4.0, ..default() });
            self.arena.shine(self.body.chest, self.color, 20.0);
            self.jolt(0.5);
        }
        let opened = presence(clock, 0.9, 2.55, 0.45);
        let middle = self.floor();
        for ring in 0..2 {
            let petals = 7 + ring * 3;
            for petal in 0..petals {
                let way = around(petal as f32 / petals as f32 * TAU + ring as f32 * 0.3);
                let reach = (0.62 + ring as f32 * 0.3) * opened;
                let (root, tip) = (middle + way * reach * 0.55, middle + way * reach + Vec3::Y * (0.3 - ring as f32 * 0.12) * opened);
                let side = way.cross(Vec3::Y) * 0.14 * opened;
                let belly = root.lerp(tip, 0.5) + Vec3::Y * 0.02;
                self.canvas.sheet(&[(root, root, light(self.color, 0.25 * opened)), (belly - side, belly + side, light(self.color, 0.5 * opened)), (tip, tip, light(LinearRgba::rgb(1.2, 0.8, 0.9), 0.9 * opened))]);
            }
        }
        self.land(1.72, 0.15);
    }

    fn wash_away(&mut self) {
        let clock = self.clock();
        let strength = presence(clock, 0.0, 1.75, 0.22);
        let way = (self.body.hips - self.winner.hips).with_y(0.0).normalize_or(Vec3::X);
        let aside = way.cross(Vec3::Y);
        let middle = self.floor() - way * 0.35;
        let height = 0.55 + 0.5 * presence(clock, 0.1, 0.9, 0.3);
        for layer in 0..5 {
            let behind = layer as f32 * 0.2;
            let crest: Vec<_> = (0..=16)
                .map(|step| {
                    let across = step as f32 / 8.0 - 1.0;
                    let rise = (1.0 - across * across) * height * (1.0 - behind * 0.5) + 0.05 * (clock * 9.0 + across * 7.0 + layer as f32).sin();
                    let root = middle + aside * across * 1.25 - way * (behind + across * across * 0.35);
                    let tip = root + Vec3::Y * rise.max(0.02) + way * rise * 0.55;
                    (root, tip, light(self.color, 0.16 * strength * (1.0 - across.abs() * 0.5)))
                })
                .collect();
            self.canvas.sheet(&crest);
            let foam: Vec<_> = crest.iter().map(|(_, tip, _)| (*tip, 0.028, light(WATER, 0.5 * strength / (1.0 + layer as f32)))).collect();
            self.canvas.ribbon(&foam);
        }
        if strength > 0.2 {
            let place = middle + aside * self.particles.spread() * 1.1 + Vec3::Y * height * 0.8;
            self.particles.burst(place, WATER, Burst { count: 4 * self.puffs, speed: 1.6, upward: 1.6, gravity: 9.0, radius: 0.022, push: way * 2.0, ..default() });
        }
        if self.finish.is_passing(1.6) {
            self.effects.add(Shape::FloorRing { reach: 1.9 }, self.floor(), self.color, 0.7);
        }
    }

    fn fold_into_void(&mut self) {
        let clock = self.clock();
        let strength = presence(clock, 0.05, 1.24, 0.3);
        let middle = self.body.hips.lerp(self.body.chest, 0.4);
        let back = (middle - self.canvas.eye).normalize_or_zero() * 0.45;
        let reach = 0.85 * strength;
        self.canvas.disc(middle + back, reach * 1.6, light(self.color, 0.7 * strength));
        self.canvas.disc(middle + back, reach * 1.25, paint(LinearRgba::BLACK, strength));
        for ray in 0..16 {
            let number = ray as f32;
            let travel = (clock * 1.7 + chance_of(number)).fract();
            let turn = number / 16.0 * TAU + travel * 1.4;
            let way = self.canvas.right * turn.cos() + self.canvas.up * turn.sin();
            let distance = (1.0 - travel) * 1.9 + 0.35;
            self.canvas.ribbon(&[(middle + way * (distance + 0.3), 0.0, light(self.color, 0.0)), (middle + way * distance, 0.02, light(self.color, 1.1 * strength * travel))]);
        }
        if self.finish.is_passing(1.22) {
            self.effects.add(Shape::Ring { reach: 1.7 }, middle, self.color, 0.3);
            self.particles.smoke(middle, LinearRgba::BLACK, 0.8, 16);
            self.particles.burst(middle, self.color, Burst { count: 50, speed: 6.0, gravity: 2.0, ..default() });
            self.jolt(0.6);
        }
        self.land(1.52, 0.5);
    }

    fn screw_into_sand(&mut self) {
        let clock = self.clock();
        let strength = presence(clock, 0.03, 1.7, 0.25);
        self.swirl(1.3, 0.8, 2.2, SAND, 0.55 * strength);
        let middle = self.floor();
        for arm in 0..5 {
            let line: Vec<_> = (0..=12)
                .map(|step| {
                    let share = step as f32 / 12.0;
                    let turn = arm as f32 / 5.0 * TAU + clock * 5.0 + share * 2.6;
                    (middle + around(turn) * (1.5 * (1.0 - share) + 0.1), 0.05 * (1.0 - share * 0.5), light(SAND, 0.5 * strength * (share * PI).sin()))
                })
                .collect();
            self.canvas.ribbon(&line);
        }
        if clock < 1.6 {
            let turn = self.particles.chance() * TAU;
            self.particles.smoke(middle + around(turn) * 0.7, SAND_DUST, 0.4, self.puffs * 2);
            self.particles.burst(middle + around(turn) * 0.8, SAND, Burst { count: 3 * self.puffs, speed: 0.8, gravity: 2.0, upward: 1.2, radius: 0.018, push: around(turn + 1.9) * 3.5, ..default() });
        }
        self.land(1.72, 0.2);
    }

    fn maul(&mut self) {
        self.land(0.36, 0.6);
        for (slash, moment) in [0.06, 0.52, 0.76, 0.98].into_iter().enumerate() {
            if self.finish.is_passing(moment) {
                let tilt = if slash % 2 == 0 { 0.7 } else { -0.7 };
                let place = self.body.chest + (self.canvas.eye - self.body.chest).normalize_or_zero() * 0.3 + Vec3::Y * 0.15;
                self.effects.add(Shape::ClawMarks { tilt }, place, self.color, 0.26);
                self.effects.add(Shape::Slash { tilt }, place, self.color, 0.18);
                let push = self.canvas.right * if slash % 2 == 0 { 4.0 } else { -4.0 };
                self.particles.spray(place, BLOOD, Burst { count: 16, speed: 2.0, gravity: 9.0, upward: 1.0, radius: 0.024, lifetime_seconds: 0.5, push });
                self.particles.smoke(place.with_y(0.1), DUST, 0.35, 6);
                self.jolt(0.4);
            }
        }
        self.land(1.28, 0.3);
    }

    fn drain(&mut self) {
        let clock = self.clock();
        let strength = presence(clock, 0.08, 1.15, 0.15);
        let (from, to) = (self.body.chest, self.winner.hands[0]);
        let way = to - from;
        let aside = way.cross(Vec3::Y).normalize_or(Vec3::X);
        for strand in 0..3 {
            let line: Vec<_> = (0..=16)
                .map(|step| {
                    let share = step as f32 / 16.0;
                    let wave = (share * 9.0 - clock * 14.0 + strand as f32 * 2.1).sin() * 0.1;
                    let place = from + way * share + (aside * wave + Vec3::Y * (0.25 - strand as f32 * 0.14)) * (share * PI).sin();
                    (place, 0.012 + 0.02 * (share * 12.0 - clock * 16.0).sin().max(0.0), light(BLOOD, 1.7 * strength))
                })
                .collect();
            self.canvas.ribbon(&line);
        }
        self.canvas.disc(from, 0.35, light(BLOOD, 0.9 * strength));
        self.canvas.disc(to, 0.3, light(self.color, 0.9 * strength));
        if strength > 0.3 {
            self.particles.spray(self.body.chest, BLOOD, Burst { count: self.puffs * 2, speed: 0.6, gravity: 6.0, radius: 0.018, ..default() });
        }
        self.land(1.24, 0.15);
        self.land(1.78, 0.2);
    }

    fn blow_up(&mut self) {
        let clock = self.clock();
        if clock < 0.42 {
            let fuse = self.body.chest + Vec3::Y * 0.1 + (self.canvas.eye - self.body.chest).normalize_or_zero() * 0.3;
            draw_star(self.canvas, fuse, 0.16 + 0.05 * (clock * 90.0).sin(), clock * 20.0, SPARKS, 1.2);
            self.particles.burst(fuse, SPARKS, Burst { count: self.puffs * 3, speed: 2.2, radius: 0.014, lifetime_seconds: 0.25, ..default() });
        }
        if self.finish.is_passing(0.42) {
            let place = self.body.hips;
            self.effects.add(Shape::Ring { reach: 1.9 }, place, LinearRgba::rgb(1.6, 1.0, 0.5), 0.25);
            self.effects.add(Shape::Splinters { push: Vec3::Y * 0.4, seed: 5.0, reach: 1.8 }, place, SPARKS, 0.28);
            self.particles.flame(place, FIRE, 0.8, 36);
            self.particles.smoke(place, LinearRgba::rgb(0.02, 0.016, 0.015), 0.8, 20);
            self.particles.burst(place, FIRE, Burst { count: 70, speed: 8.0, upward: 1.5, gravity: 8.0, ..default() });
            self.arena.shine(place, FIRE, 45.0);
            self.break_ground(1.5, 5, FIRE);
            self.jolt(1.2);
        }
        if clock > 0.42 && clock < 1.5 {
            self.particles.smoke(self.body.hips, LinearRgba::rgb(0.02, 0.016, 0.015), 0.28, self.puffs * 2);
            self.particles.flame(self.body.hips, FIRE, 0.14, self.puffs);
        }
        self.land(1.4, 0.7);
    }

    fn cover_in_petals(&mut self) {
        let clock = self.clock();
        let strength = presence(clock, 0.05, 2.6, 0.35);
        let middle = self.body.hips.with_y(0.0);
        for petal in 0..44 {
            let number = petal as f32;
            let sinking = ((clock - 0.9) / 1.3 - chance_of(number) * 0.25).clamp(0.0, 1.0);
            let turn = number * 2.4 + clock * (3.4 - sinking * 2.4) + chance_of(number + 5.0);
            let high = 0.2 + chance_of(number + 9.0) * 1.7;
            let height = high * (1.0 - sinking * sinking) + 0.03;
            let place = middle + around(turn) * (0.45 + chance_of(number + 2.0) * (0.45 + sinking * 0.5)) + Vec3::Y * (height + 0.06 * (clock * 5.0 + number).sin() * (1.0 - sinking));
            draw_petal(self.canvas, place, clock * (5.0 - sinking * 4.6) + number, 0.075, self.color, strength);
        }
        if self.finish.is_passing(1.9) {
            self.effects.add(Shape::Petals { seed: 2.0, reach: 1.3 }, self.floor() + Vec3::Y * 0.15, self.color, 0.7);
        }
    }

    fn drum_down(&mut self) {
        for (beat, moment) in [0.06, 0.44, 0.84].into_iter().enumerate() {
            if self.finish.is_passing(moment) {
                let (floor, size) = (self.floor(), 1.0 + beat as f32 * 0.45);
                for (share, lasts) in [(1.0, 0.45), (0.7, 0.36), (0.42, 0.28)] {
                    self.effects.add(Shape::FloorRing { reach: 1.5 * size * share }, floor, self.color, lasts);
                }
                self.effects.add(Shape::Ring { reach: 0.8 * size }, self.body.chest, self.color, 0.25);
                for side in 0..8 {
                    self.particles.smoke(floor + around(side as f32 / 8.0 * TAU) * size * 0.8, DUST, 0.3, 2);
                }
                self.arena.shine(self.body.chest, self.color, 18.0);
                self.jolt(0.45 * size);
            }
        }
        self.land(1.52, 0.3);
    }

    fn press_with_star(&mut self) {
        let clock = self.clock();
        let sunk = (clock / 1.36).clamp(0.0, 1.0).powf(1.6);
        let strength = presence(clock, 0.0, 1.75, 0.16);
        let top = self.floor() + Vec3::Y * (4.2 + (0.35 - 4.2) * sunk);
        let star = top.with_y(top.y.max(self.body.head.y.max(self.body.chest.y) + 0.22));
        self.canvas.ribbon(&[(star + Vec3::Y * 2.2, 0.0, light(self.color, 0.0)), (star, 0.34, light(self.color, 0.7 * strength))]);
        draw_star(self.canvas, star, 0.8, clock * 2.0, self.color, strength);
        self.canvas.floor_ring(self.floor(), 0.9 - 0.4 * sunk, 0.1, light(self.color, 0.7 * strength));
        self.sparkle(star, self.color, 2, -3.0);
        self.arena.shine(star, self.color, 22.0 * strength);
        if self.finish.is_passing(1.36) {
            self.break_ground(1.9, 7, self.color);
            self.particles.burst(self.body.hips, self.color, Burst { count: 70, speed: 6.0, upward: 2.0, ..default() });
            self.jolt(0.9);
        }
    }

    fn pull_by_chains(&mut self) {
        let clock = self.clock();
        let tight = ((clock - 0.02) / 0.16).clamp(0.0, 1.0) * (1.0 - ((clock - 1.65) / 0.3).clamp(0.0, 1.0));
        if tight > 0.02 {
            let middle = self.floor();
            let across = (self.body.hands[0] - self.body.hands[1]).with_y(0.0).normalize_or(self.canvas.right);
            for (index, hand) in self.body.hands.into_iter().enumerate() {
                let outward = across * if index == 0 { 1.0 } else { -1.0 };
                for turn in [-0.5, 0.35] {
                    let anchor = middle + Quat::from_rotation_y(turn) * outward * 1.25;
                    draw_chain(self.canvas, anchor, anchor.lerp(hand, tight), 0.2 * (1.0 - presence(clock, 0.15, 1.5, 0.2)), self.color);
                    self.canvas.disc(anchor, 0.12, light(SPARKS, 0.5 * tight));
                }
            }
        }
        for moment in [0.16, 0.5, 1.48] {
            if self.finish.is_passing(moment) {
                for hand in self.body.hands {
                    self.particles.burst(hand, SPARKS, Burst { count: 14, speed: 3.0, radius: 0.018, lifetime_seconds: 0.3, ..default() });
                }
                self.jolt(0.35);
            }
        }
        self.land(0.5, 0.25);
        self.land(1.5, 0.5);
    }

    fn lift_by_crows(&mut self) {
        let clock = self.clock();
        let gathered = (clock / 0.22).clamp(0.0, 1.0);
        let left = ((clock - 1.08) / 0.7).max(0.0);
        let strength = 1.0 - (left / 1.1).clamp(0.0, 1.0);
        if strength > 0.0 {
            let shoulders = [self.body.hands[0].lerp(self.body.head, 0.45), self.body.hands[1].lerp(self.body.head, 0.45)];
            for crow in 0..9 {
                let number = crow as f32;
                let way = (around(number * 2.4) + Vec3::Y * (0.5 + chance_of(number))).normalize();
                let holds = shoulders[crow % 2] + around(number * 1.7) * 0.18 + Vec3::Y * (0.14 + 0.18 * chance_of(number + 2.0));
                let place = holds + way * ((1.0 - gathered) * 2.4 + left * 3.2);
                let along = if left > 0.0 { way } else { (Vec3::Y * 0.5 + around(number * 2.4 + clock * 2.0)).normalize() };
                draw_crow(self.canvas, place, along, clock * 30.0 + number * 1.9, 0.27, self.color, strength.sqrt() * gathered);
            }
        }
        for feather in 0..12 {
            let number = feather as f32;
            let fallen = (clock - 0.5 - chance_of(number) * 0.9).max(0.0);
            let place = self.body.hips.with_y(0.0) + around(number * 2.4 + fallen) * (0.3 + chance_of(number + 3.0) * 0.7) + Vec3::Y * (2.1 - fallen * 1.1).max(0.03);
            if fallen > 0.0 {
                draw_petal(self.canvas, place, clock * 3.0 + number, 0.07, self.color * 0.5, presence(clock, 0.4, 2.6, 0.3) * 0.6);
            }
        }
        self.land(1.6, 0.6);
    }

    fn toss(&mut self) {
        let clock = self.clock();
        let strength = presence(clock, 0.0, 0.5, 0.12);
        if strength > 0.0 {
            let middle = self.floor() + Vec3::Y * (0.5 + clock * 2.2);
            for side in [-1.0, 1.0] {
                let place = middle + self.canvas.right * side * 0.42;
                draw_crescent(self.canvas, place, -self.canvas.right * side, Vec3::Y, 0.7, self.color, 0.8 * strength);
            }
        }
        if self.finish.is_passing(0.04) {
            self.break_ground(1.3, 4, self.color);
            self.jolt(0.9);
        }
        if (0.1..1.1).contains(&clock) {
            self.particles.smoke(self.body.hips, DUST, 0.2, self.puffs);
        }
        if self.finish.is_passing(1.4) {
            self.break_ground(1.6, 6, DUST);
            self.jolt(0.9);
        }
    }

    fn wrap_in_smoke(&mut self) {
        let clock = self.clock();
        let strength = presence(clock, 0.03, 1.9, 0.3);
        let middle = self.body.hips.with_y(0.0);
        for strand in 0..3 {
            let line: Vec<_> = (0..=26)
                .map(|step| {
                    let share = step as f32 / 26.0;
                    let turn = -clock * 6.0 + strand as f32 / 3.0 * TAU + share * 9.0;
                    let place = middle + around(turn) * (0.12 + 0.62 * share) + Vec3::Y * share * (0.6 + self.body.hips.y * 1.1);
                    (place, 0.03 + 0.1 * share, paint(LinearRgba::rgb(self.color.red * 0.12, self.color.green * 0.12, self.color.blue * 0.12), 0.5 * strength * (share * PI).sin()))
                })
                .collect();
            self.canvas.ribbon(&line);
            let edge: Vec<_> = line.iter().map(|(place, width, _)| (*place + Vec3::Y * width * 0.7, 0.012, light(self.color, 0.55 * strength))).collect();
            self.canvas.ribbon(&edge);
        }
        if clock < 1.8 {
            self.particles.smoke(self.body.hips, LinearRgba::rgb(0.02, 0.015, 0.03), 0.5, self.puffs * 2);
            self.sparkle(self.body.hips, self.color, 2, 1.0);
        }
        if self.finish.is_passing(1.95) {
            self.particles.smoke(self.floor() + Vec3::Y * 0.1, LinearRgba::rgb(0.02, 0.015, 0.03), 0.8, 14);
        }
    }

    fn bite(&mut self) {
        let clock = self.clock();
        let risen = (clock / 0.14).clamp(0.0, 1.0) * (1.0 - ((clock - 0.72) / 0.3).clamp(0.0, 1.0));
        if risen > 0.02 {
            let root = self.floor() + (self.canvas.right * 0.95 + (self.winner.hips - self.body.hips).with_y(0.0).normalize_or_zero() * 0.3);
            let neck = self.body.head.lerp(self.body.chest, 0.4);
            draw_snake(self.canvas, root, root.lerp(neck, risen), clock * 10.0, self.color, risen.sqrt());
        }
        if self.finish.is_passing(0.14) {
            self.particles.burst(self.body.head, self.color, Burst { count: 24, speed: 2.4, ..default() });
            self.arena.shine(self.body.head, self.color, 12.0);
        }
        let spread = presence(clock, 0.2, 2.2, 0.5);
        for (index, joint) in self.joints().into_iter().enumerate() {
            let pulse = 0.5 + 0.5 * (clock * 9.0 - index as f32).sin();
            self.canvas.disc(joint, 0.2, light(self.color, 0.3 * spread * pulse));
        }
        if clock < 1.6 {
            self.particles.smoke(self.body.head, VENOM_SMOKE, 0.2, self.puffs * usize::from(clock > 0.2));
        }
        self.land(1.52, 0.4);
    }

    fn lay_in_moonlight(&mut self) {
        let clock = self.clock();
        let strength = presence(clock, 0.05, 2.6, 0.45);
        self.beam(5.0, 0.75, self.color, 0.2 * strength);
        let (right, up) = (self.canvas.right, self.canvas.up);
        let moon = self.floor() + Vec3::Y * 2.55;
        let (sine, cosine) = 0.5f32.sin_cos();
        draw_crescent(self.canvas, moon, right * cosine + up * sine, up * cosine - right * sine, 0.55, self.color, strength);
        if clock < 2.3 {
            let place = self.floor() + around(self.particles.chance() * TAU) * 0.6 + Vec3::Y * 2.0;
            self.particles.burst(place, LinearRgba::rgb(0.8, 0.9, 1.2), Burst { count: 2 * self.puffs, speed: 0.3, gravity: 1.4, radius: 0.016, lifetime_seconds: 1.3, ..default() });
        }
        self.arena.shine(self.body.chest, self.color, 9.0 * strength);
        if self.finish.is_passing(1.98) {
            self.effects.add(Shape::FloorRing { reach: 1.4 }, self.floor(), self.color, 0.8);
        }
    }

    fn push_with_palm(&mut self) {
        let clock = self.clock();
        let way = (self.body.hips - self.winner.hips).with_y(0.0).normalize_or(Vec3::X);
        let strength = presence(clock, 0.0, 0.55, 0.14);
        if strength > 0.0 {
            let place = self.body.chest - way * (0.35 - clock * 0.25);
            let right = (self.canvas.right - way * self.canvas.right.dot(way) * 0.5).normalize_or(self.canvas.right);
            draw_hand(self.canvas, place, right, Vec3::Y, 0.6 + clock * 0.4, self.color, strength);
        }
        if self.finish.is_passing(0.04) {
            self.effects.add(Shape::Ring { reach: 1.3 }, self.body.chest, self.color, 0.4);
            self.arena.shine(self.body.chest, self.color, 20.0);
            self.jolt(0.4);
        }
        if (0.1..0.5).contains(&clock) {
            for foot in self.body.feet {
                self.particles.smoke(foot.with_y(0.05), DUST, 0.22, self.puffs);
            }
        }
        self.land(0.8, 0.25);
        self.land(1.7, 0.15);
    }
}
