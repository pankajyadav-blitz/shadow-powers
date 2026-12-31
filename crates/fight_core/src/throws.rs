use crate::events::FightEvent;
use crate::fighter::{Fighter, FighterState, within_arena};
use crate::hits::{Hit, HitSource};
use crate::input::Buttons;
use crate::units::{centiticks_from_ms, um_from_mm};

const THROW_STARTUP_CENTITICKS: i32 = centiticks_from_ms(130);
const THROW_CLOSES_CENTITICKS: i32 = centiticks_from_ms(180);
pub const THROW_MISSED_CENTITICKS: i32 = centiticks_from_ms(130 + 50 + 380);
pub const THROW_HOLD_CENTITICKS: i32 = centiticks_from_ms(620);
const THROW_ESCAPE_CENTITICKS: i32 = centiticks_from_ms(200);
const THROW_TOP_CENTITICKS: i32 = centiticks_from_ms(420);
const THROW_FOLLOW_THROUGH_CENTITICKS: i32 = centiticks_from_ms(420);
const THROW_REACH_UM: i32 = um_from_mm(950);
const THROW_TOP_UM: i32 = um_from_mm(750);
const THROW_TOP_GAP_UM: i32 = um_from_mm(150);
const THROW_SLAM_GAP_UM: i32 = um_from_mm(680);
const THROW_DAMAGE_MILLI: i32 = 20_000;
const THROW_PUSH_UM_PER_S: i32 = um_from_mm(1800);
const ESCAPE_PUSH_UM_PER_S: i32 = um_from_mm(3600);
const ESCAPE_STUN_CENTITICKS: i32 = centiticks_from_ms(200);

pub(crate) fn resolve_throws(
    fighters: &mut [Fighter; 2],
    pressed: [Buttons; 2],
    is_fighting: bool,
    events: &mut Vec<FightEvent>,
) -> Option<Hit> {
    let catches = [0, 1]
        .map(|player: usize| is_fighting && is_catching(&fighters[player], &fighters[1 - player]));
    if catches == [true, true] {
        for player in 0..2 {
            events.push(FightEvent::ThrowEscaped { player });
        }
        spring_apart(fighters);
        return None;
    }
    if let Some(thrower) = catches.iter().position(|catches| *catches) {
        grab(fighters, thrower, events);
    }
    let holder = (0..2).find(|player| fighters[*player].is_holding_opponent);
    let Some(holder) = holder.filter(|holder| fighters[1 - holder].state == FighterState::Held)
    else {
        release_dropped_fighters(fighters, events);
        return None;
    };
    let held = 1 - holder;
    if pressed[held].contains(Buttons::THROW)
        && fighters[holder].state_centiticks <= THROW_ESCAPE_CENTITICKS
    {
        fighters[held].forget_throw_press();
        events.push(FightEvent::ThrowEscaped { player: held });
        spring_apart(fighters);
        return None;
    }
    carry(fighters, holder);
    if fighters[holder].state_centiticks < THROW_HOLD_CENTITICKS {
        return None;
    }
    slam(fighters, holder, is_fighting, events)
}

fn is_catching(thrower: &Fighter, opponent: &Fighter) -> bool {
    let distance_ahead_um = (opponent.x_um - thrower.x_um) * thrower.facing;
    thrower.state == FighterState::Throwing
        && !thrower.is_holding_opponent
        && (THROW_STARTUP_CENTITICKS..THROW_CLOSES_CENTITICKS).contains(&thrower.state_centiticks)
        && (0..=THROW_REACH_UM).contains(&distance_ahead_um)
        && opponent.is_grounded()
        && opponent.can_be_hit()
        && opponent.state != FighterState::Stunned
}

fn grab(fighters: &mut [Fighter; 2], thrower: usize, events: &mut Vec<FightEvent>) {
    let grab_gap_um = (fighters[1].x_um - fighters[0].x_um).abs();
    let facing = fighters[thrower].facing;
    let held = &mut fighters[1 - thrower];
    held.enter(FighterState::Held);
    held.facing = -facing;
    held.speed_um_per_s = 0;
    let thrower_fighter = &mut fighters[thrower];
    thrower_fighter.enter(FighterState::Throwing);
    thrower_fighter.is_holding_opponent = true;
    thrower_fighter.grab_gap_um = grab_gap_um;
    events.push(FightEvent::Grabbed { player: thrower });
}

fn release_dropped_fighters(fighters: &mut [Fighter; 2], events: &mut Vec<FightEvent>) {
    for fighter in fighters {
        if fighter.state != FighterState::Held {
            continue;
        }
        if fighter.is_grounded() {
            fighter.become_free(Buttons::NONE);
        } else {
            fighter.fall_down(-fighter.facing, 0, 0, events);
        }
    }
}

fn spring_apart(fighters: &mut [Fighter; 2]) {
    let side_of_second = if fighters[1].x_um == fighters[0].x_um {
        fighters[0].facing
    } else {
        (fighters[1].x_um - fighters[0].x_um).signum()
    };
    for (fighter, away) in fighters.iter_mut().zip([-side_of_second, side_of_second]) {
        fighter.stun_completely(ESCAPE_STUN_CENTITICKS);
        fighter.speed_um_per_s = away * ESCAPE_PUSH_UM_PER_S;
    }
}

fn carry(fighters: &mut [Fighter; 2], holder: usize) {
    let (thrower_x_um, facing) = (fighters[holder].x_um, fighters[holder].facing);
    let held_for = fighters[holder].state_centiticks.min(THROW_HOLD_CENTITICKS);
    let (gap_um, height_um) = if held_for <= THROW_TOP_CENTITICKS {
        (
            between(
                fighters[holder].grab_gap_um,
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
    let wanted_x_um = thrower_x_um + facing * gap_um;
    let past_the_wall_um = wanted_x_um - within_arena(wanted_x_um);
    fighters[holder].x_um -= past_the_wall_um;
    let held = &mut fighters[1 - holder];
    held.x_um = wanted_x_um - past_the_wall_um;
    held.height_um = height_um;
}

fn between(from_um: i32, to_um: i32, elapsed: i32, total: i32) -> i32 {
    from_um + (i64::from(to_um - from_um) * i64::from(elapsed) / i64::from(total)) as i32
}

fn slam(
    fighters: &mut [Fighter; 2],
    holder: usize,
    is_fighting: bool,
    events: &mut Vec<FightEvent>,
) -> Option<Hit> {
    let facing = fighters[holder].facing;
    let thrower = &mut fighters[holder];
    thrower.is_holding_opponent = false;
    thrower.state_centiticks = THROW_MISSED_CENTITICKS - THROW_FOLLOW_THROUGH_CENTITICKS;
    let held = &mut fighters[1 - holder];
    if !is_fighting {
        held.fall_down(facing, 0, 0, events);
        return None;
    }
    held.become_free(Buttons::NONE);
    Some(Hit {
        source: HitSource::Throw,
        knocks_down: true,
        breaks_block: true,
        ..Hit::new(
            holder,
            THROW_DAMAGE_MILLI,
            THROW_PUSH_UM_PER_S,
            held.x_um,
            um_from_mm(100),
        )
    })
}
