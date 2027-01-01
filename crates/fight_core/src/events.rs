use crate::fight::{MatchDecider, RoundOutcome};
use crate::ground::Ground;
use crate::hits::HitSource;
use crate::powers::PowerKind;
use crate::protection::ProtectionKind;
use crate::strikes::StrikeKind;
use crate::tools::ToolKind;
use crate::zones::HitZone;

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
        spot: Ground,
        height_um: i32,
    },
    ShadowStepped {
        player: usize,
        from: Ground,
        to: Ground,
    },
    Hit {
        attacker: usize,
        victim: usize,
        source: HitSource,
        zone: HitZone,
        damage_milli: i32,
        spot: Ground,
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
        caught: usize,
    },
    ThrowEscaped {
        player: usize,
    },
    ToolThrown {
        player: usize,
        tool: ToolKind,
    },
    ToolExploded {
        player: usize,
        tool: ToolKind,
        spot: Ground,
        height_um: i32,
    },
    Protected {
        player: usize,
        protection: ProtectionKind,
    },
    Reflected {
        player: usize,
        spot: Ground,
        height_um: i32,
    },
    Absorbed {
        player: usize,
        spot: Ground,
        height_um: i32,
    },
    PaidBack {
        player: usize,
        attacker: usize,
    },
    Dodged {
        player: usize,
    },
    DodgedPerfectly {
        player: usize,
    },
    Defeated {
        player: usize,
    },
}
