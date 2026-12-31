use crate::events::FightEvent;
use crate::fighter::{Fighter, FighterState, within_arena};
use crate::ground::{Ground, Heading};
use crate::hits::{Hit, HitSource, pair_of};
use crate::input::Buttons;
use crate::players::are_opponents;
use crate::units::{centiticks_from_ms, um_from_mm};

const THROW_STARTUP_CENTITICKS: i32 = centiticks_from_ms(130);
const THROW_CLOSES_CENTITICKS: i32 = centiticks_from_ms(180);
pub const THROW_MISSED_CENTITICKS: i32 = centiticks_from_ms(130 + 50 + 380);
pub const THROW_HOLD_CENTITICKS: i32 = centiticks_from_ms(620);
const THROW_ESCAPE_CENTITICKS: i32 = centiticks_from_ms(200);
const THROW_TOP_CENTITICKS: i32 = centiticks_from_ms(420);
const THROW_FOLLOW_THROUGH_CENTITICKS: i32 = centiticks_from_ms(420);
const THROW_REACH_UM: i32 = um_from_mm(950);
const THROW_ANGLE_ABOVE_PERCENT: i32 = 60;
const THROW_TOP_UM: i32 = um_from_mm(750);
const THROW_TOP_GAP_UM: i32 = um_from_mm(150);
const THROW_SLAM_GAP_UM: i32 = um_from_mm(680);
const THROW_DAMAGE_MILLI: i32 = 20_000;
const THROW_PUSH_UM_PER_S: i32 = um_from_mm(1800);
const ESCAPE_PUSH_UM_PER_S: i32 = um_from_mm(3600);
const ESCAPE_STUN_CENTITICKS: i32 = centiticks_from_ms(200);

pub(crate) fn resolve_throws(
    fighters: &mut [Fighter],
    pressed: &[Buttons],
    is_fighting: bool,
    events: &mut Vec<FightEvent>,
) -> Vec<Hit> {
    let catches: Vec<Option<usize>> = fighters
        .iter()
        .map(|thrower| {
            let caught = || fighters.iter().find(|victim| is_catching(thrower, victim));
            if is_fighting { caught() } else { None }.map(|victim| victim.player)
        })
        .collect();
    for (thrower, caught) in catches.iter().enumerate() {
        let Some(caught) = *caught else { continue };
        if catches[caught] == Some(thrower) {
            if thrower < caught {
                events.push(FightEvent::ThrowEscaped { player: thrower });
                events.push(FightEvent::ThrowEscaped { player: caught });
                spring_apart(fighters, thrower, caught);
            }
        } else if fighters[thrower].state == FighterState::Throwing
            && fighters[caught].state != FighterState::Held
            && fighters[caught].holding.is_none()
        {
            grab(fighters, thrower, caught, events);
        }
    }
    let mut slams = Vec::new();
    for holder in 0..fighters.len() {
        let Some(held) = fighters[holder].holding else {
            continue;
        };
        if fighters[held].held_by != Some(holder) {
            fighters[holder].holding = None;
            continue;
        }
        if pressed[held].contains(Buttons::THROW)
            && fighters[holder].state_centiticks <= THROW_ESCAPE_CENTITICKS
        {
            fighters[held].forget_throw_press();
            events.push(FightEvent::ThrowEscaped { player: held });
            spring_apart(fighters, holder, held);
            continue;
        }
        carry(fighters, holder, held);
        if fighters[holder].state_centiticks >= THROW_HOLD_CENTITICKS {
            slams.extend(slam(fighters, holder, held, is_fighting, events));
        }
    }
    release_dropped_fighters(fighters, events);
    slams
}

fn is_catching(thrower: &Fighter, opponent: &Fighter) -> bool {
    let is_ahead = thrower
        .spot
        .heading_to(opponent.spot)
        .is_none_or(|way| thrower.facing.agreement_percent(way) > THROW_ANGLE_ABOVE_PERCENT);
    thrower.state == FighterState::Throwing
        && thrower.holding.is_none()
        && are_opponents(thrower.player, opponent.player)
        && (THROW_STARTUP_CENTITICKS..THROW_CLOSES_CENTITICKS).contains(&thrower.state_centiticks)
        && is_ahead
        && thrower.spot.distance_um(opponent.spot) <= THROW_REACH_UM
        && opponent.is_grounded()
        && opponent.can_be_hit()
        && opponent.state != FighterState::Stunned
}

fn grab(fighters: &mut [Fighter], thrower: usize, caught: usize, events: &mut Vec<FightEvent>) {
    let (thrower_fighter, held) = pair_of(fighters, thrower, caught);
    let grab_gap_um = thrower_fighter.spot.distance_um(held.spot);
    let facing = thrower_fighter
        .spot
        .heading_to(held.spot)
        .unwrap_or(thrower_fighter.facing);
    held.enter(FighterState::Held);
    held.held_by = Some(thrower);
    held.facing = -facing;
    held.velocity = Ground::CENTRE;
    held.protection = None;
    thrower_fighter.enter(FighterState::Throwing);
    thrower_fighter.facing = facing;
    thrower_fighter.velocity = Ground::CENTRE;
    thrower_fighter.holding = Some(caught);
    thrower_fighter.grab_gap_um = grab_gap_um;
    events.push(FightEvent::Grabbed {
        player: thrower,
        caught,
    });
}

fn release_dropped_fighters(fighters: &mut [Fighter], events: &mut Vec<FightEvent>) {
    for player in 0..fighters.len() {
        let is_still_held = fighters[player]
            .held_by
            .is_some_and(|holder| fighters[holder].holding == Some(player));
        let fighter = &mut fighters[player];
        if fighter.state != FighterState::Held || is_still_held {
            continue;
        }
        if fighter.is_grounded() {
            fighter.become_free(Buttons::NONE);
        } else {
            fighter.fall_down(-fighter.facing, 0, 0, events);
        }
    }
}

fn spring_apart(fighters: &mut [Fighter], first: usize, second: usize) {
    let (first, second) = pair_of(fighters, first, second);
    let away = first.spot.heading_to(second.spot).unwrap_or(first.facing);
    for (fighter, heading) in [(first, -away), (second, away)] {
        fighter.height_um = 0;
        fighter.stun_completely(ESCAPE_STUN_CENTITICKS);
        fighter.velocity = heading.times(ESCAPE_PUSH_UM_PER_S);
    }
}

fn carry(fighters: &mut [Fighter], holder: usize, held: usize) {
    let (holder, held) = pair_of(fighters, holder, held);
    let facing: Heading = holder.facing;
    let held_for = holder.state_centiticks.min(THROW_HOLD_CENTITICKS);
    let (gap_um, height_um) = if held_for <= THROW_TOP_CENTITICKS {
        (
            between(
                holder.grab_gap_um,
                THROW_TOP_GAP_UM,
                held_for,
                THROW_TOP_CENTITICKS,
            ),
            between(
                0,
                THROW_TOP_UM,
                (held_for - THROW_ESCAPE_CENTITICKS).max(0),
                THROW_TOP_CENTITICKS - THROW_ESCAPE_CENTITICKS,
            ),
        )
    } else {
        let (falling_for, fall_centiticks) = (
            held_for - THROW_TOP_CENTITICKS,
            THROW_HOLD_CENTITICKS - THROW_TOP_CENTITICKS,
        );
        (
            between(
                THROW_TOP_GAP_UM,
                THROW_SLAM_GAP_UM,
                falling_for,
                fall_centiticks,
            ),
            between(THROW_TOP_UM, 0, falling_for, fall_centiticks),
        )
    };
    let wanted_spot = holder.spot + facing.times(gap_um);
    let past_the_wall = wanted_spot - within_arena(wanted_spot);
    holder.spot = holder.spot - past_the_wall;
    held.spot = wanted_spot - past_the_wall;
    held.height_um = height_um;
}

fn between(from_um: i32, to_um: i32, elapsed: i32, total: i32) -> i32 {
    from_um + (i64::from(to_um - from_um) * i64::from(elapsed) / i64::from(total)) as i32
}

fn slam(
    fighters: &mut [Fighter],
    holder: usize,
    held: usize,
    is_fighting: bool,
    events: &mut Vec<FightEvent>,
) -> Option<Hit> {
    let (thrower, victim) = pair_of(fighters, holder, held);
    let facing = thrower.facing;
    thrower.holding = None;
    thrower.state_centiticks = THROW_MISSED_CENTITICKS - THROW_FOLLOW_THROUGH_CENTITICKS;
    if !is_fighting {
        victim.fall_down(facing, 0, 0, events);
        return None;
    }
    victim.become_free(Buttons::NONE);
    Some(Hit {
        source: HitSource::Throw,
        knocks_down: true,
        breaks_block: true,
        ..Hit::new(
            holder,
            held,
            THROW_DAMAGE_MILLI,
            THROW_PUSH_UM_PER_S,
            facing,
            victim.spot,
            um_from_mm(100),
        )
    })
}
