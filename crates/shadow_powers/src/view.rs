use crate::effects::place_of;
use crate::session::{FightRoom, Session};
use crate::warriors::WarriorStage;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;
use fight_core::fighter::SUPER_CHARGE_CENTITICKS;
use fight_core::{Fighter, FighterState};
use std::f32::consts::{PI, TAU};

const CAMERA_RADIUS_MAXIMUM: f32 = 13.6;
const NEAR_GAP: f32 = 1.2;
const FAR_GAP: f32 = 4.5;
const FIGHT_VIEW_DEGREES: f32 = 42.0;
const MENU_VIEW_DEGREES: f32 = 33.0;

/// Which part of the stage the menus want to look at.
#[derive(Clone, Copy, PartialEq)]
pub enum Framing {
    Title,
    OneWarrior,
    Weapon,
    Wide,
    Fight,
}

#[derive(Resource)]
pub struct View {
    pub framing: Framing,
    pub place: Vec3,
    target: Vec3,
    /// The direction from the own fighter to the opponent, as a turn around the upright axis.
    fight_heading: Option<f32>,
    /// How many degrees the camera stands beside that line: more when the two are close, so nobody is hidden.
    aside: Option<f32>,
    shake: f32,
}

impl View {
    pub fn shake(&mut self, strength: f32) {
        self.shake = self.shake.max(strength);
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(View {
        framing: Framing::Title,
        place: Vec3::new(0.0, 1.3, 7.0),
        target: Vec3::new(0.0, 1.1, 0.0),
        fight_heading: None,
        aside: None,
        shake: 0.0,
    })
    .add_systems(Startup, place_camera)
    .add_systems(Update, follow_action.after(crate::session::SessionSystems));
}

fn place_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: MENU_VIEW_DEGREES.to_radians(),
            far: 400.0,
            ..default()
        }),
        Tonemapping::None,
        Msaa::Sample4,
        Bloom {
            intensity: 0.12,
            prefilter: BloomPrefilter {
                threshold: 1.0,
                threshold_softness: 0.3,
            },
            composite_mode: BloomCompositeMode::Additive,
            max_mip_dimension: 256,
            ..Bloom::OLD_SCHOOL
        },
        Transform::from_xyz(0.0, 1.3, 7.0).looking_at(Vec3::new(0.0, 1.1, 0.0), Vec3::Y),
    ));
}

fn from_above(ground: Vec3) -> Vec3 {
    Vec3::new(ground.x, 0.0, ground.z)
}

fn toward(heading: f32) -> Vec3 {
    Vec3::new(heading.sin(), 0.0, heading.cos())
}

fn turned_toward(heading: f32, wanted: f32, share: f32) -> f32 {
    heading + ((wanted - heading + PI).rem_euclid(TAU) - PI) * share
}

/// Stands behind the own fighter and a little to the right, so both that fighter and the target stay in sight.
fn watch_fight(view: &mut View, session: &Session, stage: &WarriorStage, seconds: f32) -> (Vec3, Vec3) {
    let fighters = session.after.fighters();
    let middle_of = |fighter: &Fighter| {
        stage.frames[fighter.player]
            .as_ref()
            .map_or_else(|| place_of(fighter.spot, fighter.height_um) + Vec3::Y * 0.9, |frame| frame.points.hips)
    };
    let own_fighter = &fighters[session.watched_player()];
    let (own, target) = (middle_of(own_fighter), middle_of(&fighters[own_fighter.partner()]));
    let gap = from_above(target - own).length();
    let is_team_fight = session.after.is_team_fight();
    let previous = view.fight_heading.unwrap_or(own_fighter.facing.radians());
    let wanted = if gap > 0.35 {
        let way = target - own;
        way.x.atan2(way.z)
    } else {
        previous
    };
    let heading = turned_toward(previous, wanted, 1.0 - (-5.5 * seconds).exp());
    view.fight_heading = Some(heading);
    let is_ending = session.after.is_in_slow_motion();
    let (aside_when_near, aside_when_far): (f32, f32) = match (is_team_fight, is_ending) {
        (_, true) => (68.0, 60.0),
        (true, _) => (46.0, 17.0),
        (false, _) => (64.0, 26.0),
    };
    let farness = ((gap - NEAR_GAP) / (FAR_GAP - NEAR_GAP)).clamp(0.0, 1.0);
    let aside = view.aside.unwrap_or(aside_when_far);
    let aside = aside + (aside_when_near + (aside_when_far - aside_when_near) * farness - aside) * (1.0 - (-3.0 * seconds).exp());
    view.aside = Some(aside);
    let distance = (if is_team_fight { 4.3 } else { 3.7 } + gap * 0.22).min(6.4);
    let height = if is_team_fight { 2.15 } else { 1.75 } + gap * 0.07;
    let base = from_above(own.lerp(target, 0.22));
    let lifted = (own.y - 0.9).max(0.0) * 0.4;
    let place = base - toward(heading + aside.to_radians()) * distance + Vec3::Y * (height + lifted);
    let level = place.with_y(0.0);
    let place = level.clamp_length_max(CAMERA_RADIUS_MAXIMUM).with_y(place.y + (level.length() - CAMERA_RADIUS_MAXIMUM).max(0.0) * 0.35);
    let looked_at = from_above(own.lerp(target, 0.55)) + Vec3::Y * (0.95 + (own.y.max(target.y) - 0.9).max(0.0) * 0.35);
    (place, looked_at)
}

/// In a duel the world stands still while a super is charged, so the camera can go round to the caster's face.
fn watch_caster(caster: &Fighter, hips: Vec3) -> (Vec3, Vec3) {
    let heading = caster.facing.radians();
    let place = from_above(hips) + toward(heading + 1.2) * 3.2 + Vec3::Y * 1.15;
    (place, from_above(hips) + toward(heading) * 0.2 + Vec3::Y * 1.15)
}

fn follow_action(
    time: Res<Time>,
    room: Res<FightRoom>,
    stage: Res<WarriorStage>,
    mut view: ResMut<View>,
    camera: Single<(&mut Transform, &mut Projection), With<Camera3d>>,
    window: Single<&Window>,
) {
    let clock = time.elapsed_secs();
    let seconds = time.delta_secs();
    let mut quickness = 5.0;
    let is_fighting = view.framing == Framing::Fight && room.session.is_some();
    let has_just_begun = is_fighting && view.fight_heading.is_none();
    if !is_fighting {
        view.fight_heading = None;
        view.aside = None;
    }
    let (place, target) = match (view.framing, room.session.as_ref()) {
        (Framing::Fight, Some(session)) => {
            quickness = 11.0;
            let watched = watch_fight(&mut view, session, &stage, seconds);
            let caster = session.after.fighters().iter().find(|fighter| {
                fighter.state == FighterState::Super && fighter.state_centiticks < SUPER_CHARGE_CENTITICKS && !session.after.is_team_fight()
            });
            match caster.and_then(|caster| stage.frames[caster.player].as_ref().map(|frame| (caster, frame))) {
                Some((caster, frame)) => {
                    quickness = 7.0;
                    watch_caster(caster, frame.points.hips)
                }
                None => watched,
            }
        }
        (Framing::OneWarrior, _) => (Vec3::new(0.75, 1.25, 4.4), Vec3::new(0.62, 1.02, 0.0)),
        (Framing::Weapon, _) => (Vec3::new(0.7, 1.25, 3.9), Vec3::new(0.6, 1.02, 0.0)),
        (Framing::Fight, None) => (Vec3::new(0.0, 1.2, 5.0), Vec3::new(0.0, 1.02, 0.0)),
        (Framing::Wide, _) => (Vec3::new((clock * 0.3).sin() * 0.7 + 0.5, 1.2, 6.4), Vec3::new(0.5, 1.02, 0.0)),
        (Framing::Title, _) => (Vec3::new((clock * 0.12).sin() * 0.9 - 0.3, 1.15, 5.6), Vec3::new(-0.3, 1.2, 0.0)),
    };
    let blend = if has_just_begun { 1.0 } else { 1.0 - (-quickness * seconds).exp() };
    view.place = view.place.lerp(place, blend);
    view.target = view.target.lerp(target, blend);
    view.shake *= (-6.0 * seconds).exp();
    let jolt = Vec3::new((clock * 91.0).sin(), (clock * 117.0 + 2.0).sin(), (clock * 73.0 + 4.0).sin()) * view.shake * 0.028;
    let (mut transform, mut projection) = camera.into_inner();
    *transform = Transform::from_translation(view.place + jolt).looking_at(view.target, Vec3::Y);
    if let Projection::Perspective(perspective) = &mut *projection {
        let is_narrow = window.width() / window.height().max(1.0) < 1.4;
        let degrees = if is_fighting { FIGHT_VIEW_DEGREES } else { MENU_VIEW_DEGREES } + if is_narrow { 13.0 } else { 0.0 };
        let wanted = perspective.fov + (degrees.to_radians() - perspective.fov) * blend;
        if (perspective.fov - wanted).abs() > 1e-4 {
            perspective.fov = wanted;
        }
    }
}
