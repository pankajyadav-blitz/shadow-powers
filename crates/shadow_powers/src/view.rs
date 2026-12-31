use crate::session::FightRoom;
use crate::warriors::WarriorStage;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;
use fight_core::FighterState;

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
    place: Vec3,
    target: Vec3,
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
        shake: 0.0,
    })
    .add_systems(Startup, place_camera)
    .add_systems(Update, follow_action.after(crate::session::SessionSystems));
}

fn place_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 33f32.to_radians(),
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

fn follow_action(
    time: Res<Time>,
    room: Res<FightRoom>,
    stage: Res<WarriorStage>,
    mut view: ResMut<View>,
    camera: Single<(&mut Transform, &mut Projection), With<Camera3d>>,
    window: Single<&Window>,
) {
    let clock = time.elapsed_secs();
    let mut quickness = 5.0;
    let (place, target) = match (view.framing, room.session.as_ref()) {
        (Framing::Fight, Some(session)) => {
            let fighters = session.after.fighters();
            let middle_of = |slot: usize| {
                stage.frames[slot]
                    .as_ref()
                    .map_or(Vec3::new(fighters[slot].x_um as f32 / 1e6, 0.9, 0.0), |frame| frame.points.hips)
            };
            if let Some(caster) = fighters
                .iter()
                .position(|fighter| fighter.state == FighterState::Super && fighter.state_centiticks < 5700)
            {
                quickness = 9.0;
                let (x, facing) = (middle_of(caster).x, fighters[caster].facing as f32);
                (Vec3::new(x + facing * 1.25, 1.05, 2.9), Vec3::new(x + facing * 0.2, 1.15, 0.0))
            } else {
                let (first, second) = (middle_of(0), middle_of(1));
                let (middle, gap) = ((first.x + second.x) / 2.0, (first.x - second.x).abs());
                let height = fighters.iter().map(|fighter| fighter.height_um as f32 / 1e6).fold(0.0, f32::max);
                let is_knockout = session.after.is_in_slow_motion();
                let distance = if is_knockout { 3.4 } else { 3.9 } + gap * 0.62;
                (
                    Vec3::new(middle + if is_knockout { 0.8 } else { 0.0 }, 1.12 + height * 0.25, distance),
                    Vec3::new(middle, 1.02 + height * 0.3, 0.0),
                )
            }
        }
        (Framing::OneWarrior, _) => (Vec3::new(0.75, 1.25, 4.4), Vec3::new(0.62, 1.02, 0.0)),
        (Framing::Weapon, _) => (Vec3::new(0.7, 1.25, 3.9), Vec3::new(0.6, 1.02, 0.0)),
        (Framing::Wide, _) => (Vec3::new((clock * 0.3).sin() * 0.7 + 0.5, 1.2, 6.4), Vec3::new(0.5, 1.02, 0.0)),
        _ => (Vec3::new((clock * 0.12).sin() * 0.9 - 0.3, 1.15, 5.6), Vec3::new(-0.3, 1.2, 0.0)),
    };
    let seconds = time.delta_secs();
    let blend = 1.0 - (-quickness * seconds).exp();
    view.place = view.place.lerp(place, blend);
    view.target = view.target.lerp(target, blend);
    view.shake *= (-6.0 * seconds).exp();
    let jolt = Vec3::new((clock * 91.0).sin(), (clock * 117.0 + 2.0).sin(), (clock * 73.0 + 4.0).sin()) * view.shake * 0.028;
    let (mut transform, mut projection) = camera.into_inner();
    *transform = Transform::from_translation(view.place + jolt).looking_at(view.target, Vec3::Y);
    if let Projection::Perspective(perspective) = &mut *projection {
        let wanted = if window.width() / window.height().max(1.0) < 1.4 { 46f32 } else { 33.0 }.to_radians();
        if perspective.fov != wanted {
            perspective.fov = wanted;
        }
    }
}
