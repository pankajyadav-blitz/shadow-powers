use fight_core::{Fighter, FighterName, FighterState, PowerKind, StrikeKind, StrikeSpec};

const CENTITICKS_PER_SECOND: f32 = 6000.0;
const CENTITICKS_PER_TICK: i32 = 100;
const CLIP_POSITION_PER_SECOND: f32 = 600_000.0;
const TELEPORT_UM: i32 = 250_000;

#[derive(Clone, Copy)]
pub(crate) struct StrikeView {
    pub kind: StrikeKind,
    pub spec: &'static StrikeSpec,
    pub clip_seconds: f32,
}

// Position before and after the tick being shown, to tell a rollback correction from normal movement.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct TickPath {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub share: f32,
    pub is_teleport: bool,
}

#[derive(Clone, Copy)]
pub struct FighterView {
    pub(crate) name: FighterName,
    pub(crate) x: f32,
    pub(crate) height: f32,
    pub(crate) speed: f32,
    pub(crate) lift_speed: f32,
    pub(crate) facing: f32,
    pub(crate) state: FighterState,
    pub(crate) state_seconds: f32,
    pub(crate) strike: Option<StrikeView>,
    pub(crate) power: PowerKind,
    pub(crate) health: f32,
    pub(crate) is_blocking: bool,
    pub(crate) is_parrying: bool,
    pub(crate) is_ducking: bool,
    pub(crate) is_holding_opponent: bool,
    pub(crate) is_frozen: bool,
    pub(crate) is_grounded: bool,
    // How fast the fight runs compared with real time; None while a change of state hides it.
    pub(crate) fight_rate: Option<f32>,
    pub(crate) path: TickPath,
}

fn metres(micrometres: i32) -> f32 {
    micrometres as f32 * 1e-6
}

fn between(from: i32, to: i32, share: f32) -> f32 {
    from as f32 + (to - from) as f32 * share
}

impl FighterView {
    pub fn between(before: &Fighter, after: &Fighter, share: f32) -> Self {
        let share = if share.is_finite() { share.clamp(0.0, 1.0) } else { 1.0 };
        let shown = if share >= 1.0 { after } else { before };
        let has_teleported = (after.x_um - before.x_um).abs() > TELEPORT_UM;
        let position_share = if has_teleported && share < 1.0 { 0.0 } else { share };
        let elapsed = after.state_centiticks - before.state_centiticks;
        let is_same_state = before.state == after.state
            && before.is_holding_opponent == after.is_holding_opponent
            && (0..=CENTITICKS_PER_TICK).contains(&elapsed);
        let same_strike = before.strike.zip(after.strike).filter(|(earlier, later)| {
            is_same_state && earlier.kind == later.kind && later.clip_position >= earlier.clip_position
        });
        let is_steady = is_same_state && before.strike.is_some() == same_strike.is_some();
        let state_centiticks = if is_steady {
            between(before.state_centiticks, after.state_centiticks, share)
        } else {
            shown.state_centiticks as f32
        };
        let clip_position = match same_strike {
            Some((earlier, later)) => between(earlier.clip_position, later.clip_position, share),
            None => shown.strike.map_or(0.0, |strike| strike.clip_position as f32),
        };
        Self {
            name: shown.name,
            x: metres(before.x_um) + metres(after.x_um - before.x_um) * position_share,
            height: metres(before.height_um) + metres(after.height_um - before.height_um) * position_share,
            speed: metres(shown.speed_um_per_s),
            lift_speed: if before.is_grounded() || after.is_grounded() {
                metres(shown.lift_speed_um_per_s)
            } else {
                between(before.lift_speed_um_per_s, after.lift_speed_um_per_s, share) * 1e-6
            },
            facing: shown.facing as f32,
            state: shown.state,
            state_seconds: state_centiticks / CENTITICKS_PER_SECOND,
            strike: shown.strike.map(|strike| StrikeView {
                kind: strike.kind,
                spec: strike.kind.spec(shown.weapon),
                clip_seconds: clip_position / CLIP_POSITION_PER_SECOND,
            }),
            power: if shown.state == FighterState::Super { shown.name.super_power() } else { shown.name.power() },
            health: shown.health_milli as f32 / 1000.0,
            is_blocking: shown.is_blocking,
            is_parrying: shown.is_parrying(),
            is_ducking: shown.is_ducking,
            is_holding_opponent: shown.is_holding_opponent,
            is_frozen: shown.frozen_centiticks > 0,
            is_grounded: shown.is_grounded(),
            fight_rate: is_steady.then_some(elapsed as f32 / CENTITICKS_PER_TICK as f32),
            path: TickPath {
                from: [metres(before.x_um), metres(before.height_um)],
                to: [metres(after.x_um), metres(after.height_um)],
                share: position_share,
                is_teleport: has_teleported,
            },
        }
    }

    pub(crate) fn standing() -> Self {
        Self {
            name: FighterName::Leo,
            x: 0.0,
            height: 0.0,
            speed: 0.0,
            lift_speed: 0.0,
            facing: 1.0,
            state: FighterState::Stand,
            state_seconds: 0.0,
            strike: None,
            power: PowerKind::Fireball,
            health: 100.0,
            is_blocking: false,
            is_parrying: false,
            is_ducking: false,
            is_holding_opponent: false,
            is_frozen: false,
            is_grounded: true,
            fight_rate: Some(1.0),
            path: TickPath { from: [0.0; 2], to: [0.0; 2], share: 0.0, is_teleport: false },
        }
    }

    pub fn of(fighter: &Fighter) -> Self {
        Self {
            fight_rate: None,
            ..Self::between(fighter, fighter, 1.0)
        }
    }
}
