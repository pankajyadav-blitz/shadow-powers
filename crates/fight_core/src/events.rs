use crate::fight::{MatchDecider, RoundOutcome};
use crate::hits::HitSource;
use crate::powers::PowerKind;
use crate::strikes::StrikeKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FightEvent {
    RoundStarted {
        round: u32,
        is_sudden_death: bool,
    },
    FightStarted,
    RoundEnded(RoundOutcome),
    MatchEnded {
        winner: usize,
        decided_by: MatchDecider,
    },
    Jumped {
        player: usize,
    },
    Landed {
        player: usize,
    },
    StrikeStarted {
        player: usize,
        strike: StrikeKind,
    },
    PowerStarted {
        player: usize,
        power: PowerKind,
    },
    PowerReleased {
        player: usize,
        power: PowerKind,
    },
    PowerImpact {
        player: usize,
        power: PowerKind,
        x_um: i32,
        height_um: i32,
    },
    ShadowStepped {
        player: usize,
        from_x_um: i32,
        to_x_um: i32,
    },
    Hit {
        attacker: usize,
        source: HitSource,
        damage_milli: i32,
        x_um: i32,
        height_um: i32,
        is_blocked: bool,
        is_parried: bool,
        is_blade: bool,
        is_weapon_clash: bool,
        combo_hits: u32,
    },
    Thawed {
        player: usize,
    },
    KnockedDown {
        player: usize,
    },
    HitTheGround {
        player: usize,
    },
    GotUp {
        player: usize,
    },
    ThrowStarted {
        player: usize,
    },
    Grabbed {
        player: usize,
    },
    ThrowEscaped {
        player: usize,
    },
}
