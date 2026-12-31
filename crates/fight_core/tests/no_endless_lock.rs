use fight_core::random::SeededRandom;
use fight_core::{
    Bot, BotLevel, Buttons, FighterChoice, FighterName, FighterState, Match, MatchPhase,
    MatchSetup, PlayerInput, Weapon,
};

const LONGEST_LOCK_BY_STRIKES_TICKS: u32 = 90;
const LONGEST_LOCK_WITH_THROWS_TICKS: u32 = 250;
const LONGEST_LOCK_WITH_POWERS_TICKS: u32 = 330;
const LONGEST_WITHOUT_A_COUNTER_TICKS: u32 = 100;

#[derive(Default)]
struct Longest {
    by_strikes: u32,
    with_powers: u32,
    with_throws: u32,
    without_counter: u32,
}

fn attacker_input(
    random: &mut SeededRandom,
    bot: &mut Bot,
    fight: &Match,
    is_masher: bool,
    held: &mut Buttons,
    may_use_powers: bool,
) -> PlayerInput {
    let powers = Buttons::POWER;
    let mut input = bot.next_input(fight);
    if is_masher {
        let toward = if fight.fighters()[1].x_um > fight.fighters()[0].x_um {
            Buttons::RIGHT
        } else {
            Buttons::LEFT
        };
        if random.happens(25) {
            *held = Buttons::from_bits(random.next_u64() as u16 & random.next_u64() as u16)
                | if random.happens(60) {
                    toward
                } else {
                    Buttons::NONE
                };
        }
        input = PlayerInput {
            held: *held,
            pressed_since_last_tick: if random.happens(30) {
                Buttons::ATTACK
            } else {
                Buttons::NONE
            },
        };
    }
    if !may_use_powers {
        input.held = input.held.without(powers);
        input.pressed_since_last_tick = input.pressed_since_last_tick.without(powers);
    }
    input
}

#[test]
fn a_passive_defender_is_never_locked_for_long() {
    let mut random = SeededRandom::new(4);
    let mut longest = Longest::default();
    for attempt in 0..6720usize {
        let attacker = FighterChoice::new(
            FighterName::ALL[attempt % 12],
            Weapon::ALL[attempt / 12 % 14],
        );
        let defender = FighterChoice::new(FighterName::Leo, Weapon::Fists);
        let may_use_powers = attempt / 168 % 2 == 0;
        let is_masher = attempt / 336 % 2 == 0;
        let mut fight = Match::new(&MatchSetup {
            choices: [attacker, defender],
            seed: attempt as u64,
        });
        let mut bot = Bot::new(0, BotLevel::Hard, attempt as u64);
        let mut held = Buttons::NONE;
        let (mut locked_ticks, mut countless_ticks) = (0, 0);
        while fight.phase() != MatchPhase::Intro || fight.round() == 1 {
            let input = attacker_input(
                &mut random,
                &mut bot,
                &fight,
                is_masher,
                &mut held,
                may_use_powers,
            );
            fight.advance([input, PlayerInput::NONE], &mut Vec::new());
            if matches!(fight.phase(), MatchPhase::RoundOver(_)) {
                break;
            }
            let defender = &fight.fighters()[1];
            locked_ticks = if defender.is_unable_to_act() {
                locked_ticks + 1
            } else {
                0
            };
            let is_knocked_down = matches!(
                defender.state,
                FighterState::Held | FighterState::Fallen | FighterState::GettingUp
            );
            countless_ticks = if defender.state == FighterState::Stunned {
                countless_ticks + 1
            } else {
                0
            };
            if may_use_powers {
                longest.with_powers = longest.with_powers.max(locked_ticks);
            } else {
                longest.with_throws = longest.with_throws.max(locked_ticks);
                longest.without_counter = longest.without_counter.max(countless_ticks);
                if !is_knocked_down {
                    longest.by_strikes = longest.by_strikes.max(locked_ticks);
                }
            }
        }
    }
    println!(
        "longest lock: {} ticks by strikes, {} with throws and knockdowns, {} with powers and knockdowns; longest stun without a chance to counter: {}",
        longest.by_strikes, longest.with_throws, longest.with_powers, longest.without_counter
    );
    assert!(longest.by_strikes <= LONGEST_LOCK_BY_STRIKES_TICKS);
    assert!(longest.with_throws <= LONGEST_LOCK_WITH_THROWS_TICKS);
    assert!(longest.without_counter <= LONGEST_WITHOUT_A_COUNTER_TICKS);
    assert!(longest.with_powers <= LONGEST_LOCK_WITH_POWERS_TICKS);
}
