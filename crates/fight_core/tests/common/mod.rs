use fight_core::fighter::{ARENA_HALF_WIDTH_UM, FULL_ENERGY_MILLI, MINIMUM_GAP_UM};
use fight_core::{FightEvent, Fighter, FighterState, Match};

pub const MOST_MOVED_PER_TICK_UM: i32 = 160_000;
const ROUNDING_UM: i32 = 2;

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
        let context = || format!("tick {}: {:?}", fight.tick(), fight.fighters());
        let is_new_round = fight.round() != self.before.round();
        for (fighter, before) in fight.fighters().iter().zip(self.before.fighters()) {
            assert!(
                fighter.x_um.abs() <= ARENA_HALF_WIDTH_UM,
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
            assert!(fighter.facing.abs() == 1, "facing, {}", context());
            assert!(
                !fighter.is_ducking
                    || (fighter.state == FighterState::Stand
                        && fighter.is_grounded()
                        && !fighter.is_blocking),
                "duck, {}",
                context()
            );
            let opponent = &fight.fighters()[1 - fighter.player];
            assert!(
                !fighter.is_holding_opponent
                    || fighter.state == FighterState::Throwing
                        && opponent.state == FighterState::Held,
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
                    (fighter.x_um - before.x_um).abs() <= MOST_MOVED_PER_TICK_UM,
                    "jumped from {}, {}",
                    before.x_um,
                    context()
                );
                assert!(
                    (fighter.height_um - before.height_um).abs() <= MOST_MOVED_PER_TICK_UM,
                    "leapt from {}, {}",
                    before.height_um,
                    context()
                );
                assert!(
                    fighter.health_milli <= before.health_milli,
                    "healed, {}",
                    context()
                );
            }
        }
        let gap_um = gap_between(fight);
        let were_solid = self
            .before
            .fighters()
            .iter()
            .chain(fight.fighters())
            .all(|fighter| !fighter.can_be_passed());
        if were_solid && !is_new_round {
            assert!(
                gap_um >= gap_between(&self.before).min(MINIMUM_GAP_UM) - ROUNDING_UM,
                "overlap grew from {}, {}",
                gap_between(&self.before),
                context()
            );
        }
        self.before = fight.clone();
    }
}

fn gap_between(fight: &Match) -> i32 {
    (fight.fighters()[0].x_um - fight.fighters()[1].x_um).abs()
}

fn longest_stay_centiticks(fighter: &Fighter) -> i32 {
    match fighter.state {
        FighterState::Stand | FighterState::Victory => i32::MAX,
        FighterState::Fallen if fighter.is_defeated() => i32::MAX,
        FighterState::Strike => 6000,
        FighterState::Cast => 4500,
        FighterState::Super => 15_100,
        FighterState::Charging => 4000,
        FighterState::Stunned => 6500,
        FighterState::Throwing => 3800,
        FighterState::Held => 3800,
        FighterState::Lifted => 11_000,
        FighterState::Fallen => 12_000,
        FighterState::GettingUp => 5100,
    }
}
