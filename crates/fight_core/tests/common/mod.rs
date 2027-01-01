use fight_core::fighter::{ARENA_RADIUS_UM, FULL_ENERGY_MILLI, MINIMUM_GAP_UM};
use fight_core::{FightEvent, Fighter, FighterState, Match};

pub const MOST_MOVED_PER_TICK_UM: i32 = 280_000;
const ROUNDING_UM: i32 = 1000;
const SQUEEZED_AT_THE_EDGE_UM: i32 = 60_000;

pub struct InvariantChecker {
    before: Match,
}

impl InvariantChecker {
    pub fn new(fight: &Match) -> Self {
        Self {
            before: fight.clone(),
        }
    }

    pub fn check(&mut self, fight: &Match, events: &[FightEvent]) {
        let context = || {
            let summaries: Vec<_> = fight
                .fighters()
                .iter()
                .map(|fighter| {
                    let (name, state, spot) = (fighter.name, fighter.state, fighter.spot);
                    format!(
                        "{name:?} {state:?} for {} at {spot:?}",
                        fighter.state_centiticks
                    )
                })
                .collect();
            format!("tick {}: {summaries:?}", fight.tick())
        };
        let is_new_round = fight.round() != self.before.round();
        for (fighter, before) in fight.fighters().iter().zip(self.before.fighters()) {
            assert!(
                fighter.spot.length_um() <= ARENA_RADIUS_UM,
                "outside the arena, {}",
                context()
            );
            assert!(
                (0..=3_500_000).contains(&fighter.height_um),
                "impossible height, {}",
                context()
            );
            assert!(
                (0..=fighter.full_health_milli()).contains(&fighter.health_milli),
                "health, {}",
                context()
            );
            assert!(
                (0..=FULL_ENERGY_MILLI).contains(&fighter.energy_milli),
                "energy, {}",
                context()
            );
            assert!(
                fighter.facing.agreement_percent(fighter.facing) >= 98,
                "facing, {}",
                context()
            );
            assert!(
                !fighter.is_ducking
                    || (fighter.state == FighterState::Stand
                        && fighter.is_grounded()
                        && !fighter.is_blocking),
                "duck, {}",
                context()
            );
            assert!(
                fighter.holding.is_none_or(|held| {
                    fighter.state == FighterState::Throwing
                        && fight.fighters()[held].state == FighterState::Held
                        && fight.fighters()[held].held_by == Some(fighter.player)
                }),
                "holding nobody, {}",
                context()
            );
            assert!(
                fighter.state_centiticks <= longest_stay_centiticks(fighter),
                "stuck, {}",
                context()
            );
            let has_stepped_through_shadow = events.iter().any(|event| matches!(event, FightEvent::ShadowStepped { player, .. } if *player == fighter.player));
            if !is_new_round && !has_stepped_through_shadow {
                assert!(
                    fighter.spot.distance_um(before.spot) <= MOST_MOVED_PER_TICK_UM,
                    "jumped from {:?}, {}",
                    before.spot,
                    context()
                );
                assert!(
                    (fighter.height_um - before.height_um).abs() <= MOST_MOVED_PER_TICK_UM,
                    "leapt from {}, {}",
                    before.height_um,
                    context()
                );
                let is_healing = events
                    .iter()
                    .any(|event| matches!(event, FightEvent::Protected { .. }));
                let damage_dealt_milli: i32 = events
                    .iter()
                    .map(|event| match event {
                        FightEvent::Hit {
                            attacker,
                            damage_milli,
                            is_blocked: false,
                            ..
                        } if *attacker == fighter.player => *damage_milli,
                        _ => 0,
                    })
                    .sum();
                assert!(
                    is_healing
                        || fighter.health_milli - before.health_milli <= damage_dealt_milli * 2 / 5,
                    "healed, {}",
                    context()
                );
            }
        }
        let has_teleported = events
            .iter()
            .any(|event| matches!(event, FightEvent::ShadowStepped { .. }));
        for first in 0..fight.fighters().len() {
            for second in first + 1..fight.fighters().len() {
                let [gap_before_um, gap_um] = [&self.before, fight].map(|moment| {
                    let fighters = moment.fighters();
                    fighters[first].spot.distance_um(fighters[second].spot)
                });
                let were_solid = [&self.before, fight].iter().all(|moment| {
                    [first, second]
                        .iter()
                        .all(|player| !moment.fighters()[*player].can_be_passed())
                });
                let is_at_the_edge = [first, second].iter().any(|player| {
                    fight.fighters()[*player].spot.length_um() > ARENA_RADIUS_UM - 700_000
                });
                let allowed_um = if is_at_the_edge {
                    SQUEEZED_AT_THE_EDGE_UM
                } else if fight.is_team_fight() {
                    60_000
                } else {
                    ROUNDING_UM
                };
                assert!(
                    !were_solid
                        || is_new_round
                        || has_teleported
                        || gap_um >= gap_before_um.min(MINIMUM_GAP_UM) - allowed_um,
                    "overlap grew from {gap_before_um} to {gap_um}, before: {:?}, {}",
                    [first, second].map(|player| self.before.fighters()[player].state),
                    context()
                );
            }
        }
        self.before = fight.clone();
    }
}

fn longest_stay_centiticks(fighter: &Fighter) -> i32 {
    match fighter.state {
        FighterState::Stand | FighterState::Victory => i32::MAX,
        FighterState::Fallen if fighter.is_defeated() => i32::MAX,
        FighterState::Strike => 6000,
        FighterState::Cast => 4500,
        FighterState::Super => 15_100,
        FighterState::Charging => 4000,
        FighterState::Dodging => 2700,
        FighterState::Tossing => 2500,
        FighterState::Protecting => 2100,
        FighterState::Stunned => 6500,
        FighterState::Throwing => 3800,
        FighterState::Held => 5200,
        FighterState::Lifted => 11_000,
        FighterState::Fallen => 12_000,
        FighterState::GettingUp => 5100,
    }
}
