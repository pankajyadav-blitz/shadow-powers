//! Turns what happens in a fight into sounds: who shouts, what lands, who falls, and how dangerous it gets.

use super::announcer::Announcement;
use super::board::{Play, SoundBoard};
use super::cue::Cue;
use super::damage::{Ailment, Pain};
use super::elements::Act;
use super::endings::Phrase;
use super::finales::{Stage, stages_of};
use super::life::{Ambience, Floor};
use super::music::Music;
use super::voices::Utterance;
use super::weapons::{Force, swing_peak_seconds};
use crate::effects::{metres, place_of};
use bevy::math::Vec3;
use fight_core::fight::WINS_NEEDED;
use fight_core::{FightEvent, Fighter, FighterName, FighterState, HitSource, HitZone, Match, MatchPhase, PLAYERS_MAXIMUM, PowerKind, ProtectionKind, StrikeKind, Weapon, team_of};

const MIDDLE_DAMAGE: f32 = 6.0;
const BIG_DAMAGE: f32 = 11.0;
const STEP_LIFT_METRES: f32 = 0.05;
const STEP_DOWN_METRES: f32 = 0.018;
const AILMENT_REPEATS_SECONDS: f32 = 0.85;
const TICKS_PER_SECOND: f32 = 60.0;
/// Health shares between which the second layer of the music grows from nothing to full.
const DANGER_STARTS_AT: f32 = 0.65;
const DANGER_FULL_AT: f32 = 0.2;

/// A beaten fighter on the way down, at this second of the winner's finish.
#[derive(Clone, Copy)]
pub struct Downfall {
    pub winner: FighterName,
    pub victim: usize,
    pub ends_the_round: bool,
    pub seconds: f32,
}

pub struct Scene<'a> {
    pub fight: &'a Match,
    pub moments: &'a [FightEvent],
    pub downfalls: &'a [Downfall],
    pub local_player: usize,
    pub ambience: Ambience,
    pub seconds: f32,
    pub feet: [Option<[Vec3; 2]>; PLAYERS_MAXIMUM],
}

#[derive(Clone, Copy, Default)]
struct Foot {
    lowest_metres: f32,
    is_known: bool,
    is_lifted: bool,
}

/// What is remembered about one fighter between two looks.
#[derive(Clone, Copy, Default)]
struct Memory {
    voice_rests_seconds: f32,
    urgency: u8,
    urgent_for_seconds: f32,
    was_blocking: bool,
    had_ailments: [bool; 4],
    ailment_waits_seconds: f32,
    feet: [Foot; 2],
    finish_heard_until: Option<f32>,
}

#[derive(Default)]
pub struct FightListener {
    memories: [Memory; PLAYERS_MAXIMUM],
    danger: f32,
}

fn chest_of(fighter: &Fighter) -> Vec3 {
    place_of(fighter.spot, fighter.height_um) + Vec3::Y * 1.1
}

fn feet_of(fighter: &Fighter) -> Vec3 {
    place_of(fighter.spot, fighter.height_um)
}

/// 1 is a fighter of middle weight.
fn weight_of(fighter: FighterName) -> f32 {
    match fighter {
        FighterName::Brutus | FighterName::Tusk => 1.6,
        FighterName::Jonah | FighterName::Vikram | FighterName::Bagha | FighterName::Rook | FighterName::Kaal => 1.3,
        FighterName::Hana | FighterName::Mira | FighterName::Luna | FighterName::Nyra => 0.7,
        FighterName::Tara | FighterName::Ishani | FighterName::Zara | FighterName::Raven | FighterName::Kai | FighterName::Kenji => 0.85,
        _ => 1.0,
    }
}

fn pain_of(damage: f32) -> Pain {
    if damage >= BIG_DAMAGE {
        Pain::Big
    } else if damage >= MIDDLE_DAMAGE {
        Pain::Middle
    } else {
        Pain::Small
    }
}

/// These powers report where they strike; all others are heard when they hit somebody.
fn strikes_by_itself(power: PowerKind) -> bool {
    power.is_super() && !matches!(power, PowerKind::FireBeam | PowerKind::Tornado)
        || matches!(
            power,
            PowerKind::LightningStrike | PowerKind::IceTrail | PowerKind::PoisonCloud | PowerKind::TimeBomb | PowerKind::BlossomRing | PowerKind::WarDrum | PowerKind::FallingStar
        )
}

fn is_decided(fight: &Match, loser: usize) -> bool {
    fight.fighters().iter().filter(|fighter| team_of(fighter.player) == team_of(loser)).all(Fighter::is_defeated)
}

fn announce(announcement: Announcement, after_seconds: f32, board: &mut SoundBoard) {
    board.play(Play::new(Cue::Announcer(announcement)).close().after(after_seconds));
}

impl FightListener {
    pub fn hear(&mut self, scene: &Scene, board: &mut SoundBoard) {
        for memory in &mut self.memories {
            memory.voice_rests_seconds -= scene.seconds;
            memory.urgent_for_seconds -= scene.seconds;
            memory.ailment_waits_seconds -= scene.seconds;
        }
        for moment in scene.moments {
            self.hear_moment(scene, *moment, board);
        }
        self.follow_downfalls(scene, board);
        for fighter in scene.fight.fighters() {
            self.hear_ailments(fighter, board);
            self.hear_steps(scene, fighter, board);
            self.memories[fighter.player].was_blocking = fighter.is_blocking;
        }
        self.follow_danger(scene, board);
    }

    /// Voices are kept rare: a more urgent one may interrupt, all others wait until the mouth has rested.
    fn speak(&mut self, fighter: &Fighter, utterance: Utterance, chance: f32, board: &mut SoundBoard) {
        let (urgency, lasts_seconds, rests_seconds) = match utterance {
            Utterance::Effort => (1, 0.25, 1.6),
            Utterance::Strike => (1, 0.25, 1.3),
            Utterance::Shout => (2, 0.45, 1.1),
            Utterance::Hurt => (3, 0.3, 0.7),
            Utterance::Cast => (3, 0.7, 0.9),
            Utterance::BadlyHurt => (4, 0.55, 0.9),
            Utterance::Victory => (5, 1.0, 2.0),
            Utterance::Death => (6, 3.0, 4.0),
        };
        let memory = &mut self.memories[fighter.player];
        let is_resting = memory.voice_rests_seconds > 0.0 && urgency <= memory.urgency;
        let is_interrupted = memory.urgent_for_seconds > 0.0 && urgency <= memory.urgency;
        if is_resting || is_interrupted || !board.happens(chance) {
            return;
        }
        memory.voice_rests_seconds = rests_seconds;
        memory.urgent_for_seconds = lasts_seconds;
        memory.urgency = urgency;
        let play = Play::new(Cue::Voice(fighter.name, utterance)).at(chest_of(fighter) + Vec3::Y * 0.5).from_mouth(fighter.player);
        board.play(match utterance {
            Utterance::Death => play.close().after(0.14),
            Utterance::Victory => play.after(1.9),
            _ => play,
        });
    }

    fn hear_moment(&mut self, scene: &Scene, moment: FightEvent, board: &mut SoundBoard) {
        let fighters = scene.fight.fighters();
        let floor = scene.ambience.floor();
        match moment {
            FightEvent::RoundStarted { round, is_sudden_death } => {
                self.memories = Default::default();
                board.play(Play::new(Cue::Phrase(Phrase::RoundBegins)));
                announce(if is_sudden_death { Announcement::SuddenDeath } else { Announcement::Round(round) }, 0.08, board);
            }
            FightEvent::FightStarted => {
                board.play(Play::new(Cue::Phrase(Phrase::FightBegins)));
                announce(Announcement::Fight, 0.0, board);
            }
            FightEvent::RoundEnded(outcome) => {
                if !outcome.is_knockout {
                    announce(if outcome.winner.is_some() { Announcement::Time } else { Announcement::Draw }, 0.0, board);
                }
                self.hear_round_end(scene, outcome.winner, board);
            }
            FightEvent::MatchEnded { winner, .. } => {
                let (phrase, announcement) = if winner == team_of(scene.local_player) { (Phrase::MatchWon, Announcement::YouWin) } else { (Phrase::MatchLost, Announcement::YouLose) };
                board.play(Play::new(Cue::Phrase(phrase)).louder(2.0).close());
                announce(announcement, 0.35, board);
            }
            FightEvent::Jumped { player } => {
                board.play(Play::new(Cue::Jump).at(feet_of(&fighters[player])));
                self.speak(&fighters[player], Utterance::Effort, 0.35, board);
            }
            FightEvent::Landed { player } => {
                let fighter = &fighters[player];
                let step = Play::new(Cue::Footstep(floor)).at(feet_of(fighter)).pace(0.8).louder(8.0 + weight_of(fighter.name) * 3.0);
                board.play(step);
                board.play(step.after(0.12).louder(-4.0));
            }
            FightEvent::StrikeStarted { player, strike } => self.hear_strike(&fighters[player], strike, board),
            FightEvent::ThrowStarted { player } => board.play(Play::new(Cue::Cloth).at(chest_of(&fighters[player])).louder(8.0)),
            FightEvent::Grabbed { player, .. } => {
                board.play(Play::new(Cue::Grab).at(chest_of(&fighters[player])));
                self.speak(&fighters[player], Utterance::Shout, 0.6, board);
            }
            FightEvent::ThrowEscaped { player } => {
                board.play(Play::new(Cue::Grab).at(chest_of(&fighters[player])).pace(1.2));
                self.speak(&fighters[player], Utterance::Effort, 0.5, board);
            }
            FightEvent::PowerStarted { player, power } => board.play(Play::new(Cue::Power(power, Act::Charge)).at(chest_of(&fighters[player]))),
            FightEvent::PowerReleased { player, power } => {
                board.play(Play::new(Cue::Power(power, Act::Release)).at(chest_of(&fighters[player])));
                self.speak(&fighters[player], Utterance::Cast, if power.is_super() { 1.0 } else { 0.6 }, board);
            }
            FightEvent::PowerImpact { power, spot, height_um, .. } => board.play(Play::new(Cue::Power(power, Act::Impact)).at(place_of(spot, height_um))),
            FightEvent::Hit { .. } => self.hear_hit(scene, moment, board),
            FightEvent::ToolThrown { player, tool } => board.play(Play::new(Cue::Toss(tool)).at(chest_of(&fighters[player]))),
            FightEvent::ToolExploded { spot, height_um, .. } => board.play(Play::new(Cue::Explosion).at(place_of(spot, height_um))),
            FightEvent::Protected { player, protection } => board.play(Play::new(Cue::Protection(protection)).at(chest_of(&fighters[player]))),
            FightEvent::Reflected { spot, height_um, .. } | FightEvent::Absorbed { spot, height_um, .. } => {
                board.play(Play::new(Cue::Reflect).at(place_of(spot, height_um)));
            }
            FightEvent::PaidBack { player, attacker } => {
                let place = chest_of(&fighters[attacker]);
                board.play(Play::new(Cue::Reflect).at(place).pace(0.85));
                if fighters[player].name.protection() == ProtectionKind::BlastVest {
                    board.play(Play::new(Cue::Explosion).at(place));
                }
                self.speak(&fighters[attacker], Utterance::Hurt, 0.5, board);
            }
            FightEvent::Dodged { player } => {
                board.play(Play::new(Cue::Dodge).at(chest_of(&fighters[player])));
                self.speak(&fighters[player], Utterance::Effort, 0.15, board);
            }
            FightEvent::DodgedPerfectly { player } => board.play(Play::new(Cue::Parry).at(chest_of(&fighters[player])).pace(1.35).louder(-7.0)),
            FightEvent::Defeated { player } => self.hear_defeat(scene, player, board),
            FightEvent::Thawed { player } => board.play(Play::new(Cue::Ailment(Ailment::Thawed)).at(chest_of(&fighters[player])).louder(7.0)),
            FightEvent::KnockedDown { player } => board.play(Play::new(Cue::Cloth).at(chest_of(&fighters[player])).louder(8.0)),
            FightEvent::HitTheGround { player } if scene.downfalls.iter().any(|downfall| downfall.victim == player) => {}
            FightEvent::HitTheGround { player } => self.hear_fall(&fighters[player], floor, board),
            FightEvent::GotUp { player } => board.play(Play::new(Cue::Cloth).at(feet_of(&fighters[player])).louder(4.0).pace(0.85)),
            FightEvent::ShadowStepped { .. } => {}
        }
    }

    fn hear_strike(&mut self, fighter: &Fighter, strike: StrikeKind, board: &mut SoundBoard) {
        let (cue, peak_seconds, utterance, chance) = match strike {
            StrikeKind::HeavyAttack => (Cue::Swing(fighter.weapon, Force::Heavy), swing_peak_seconds(fighter.weapon, Force::Heavy), Utterance::Shout, 0.7),
            StrikeKind::Attack { .. } => (Cue::Swing(fighter.weapon, Force::Light), swing_peak_seconds(fighter.weapon, Force::Light), Utterance::Strike, 0.3),
            StrikeKind::FrontKick => (Cue::KickSwing, 0.1, Utterance::Shout, 0.45),
            StrikeKind::Kick { .. } => (Cue::KickSwing, 0.1, Utterance::Strike, 0.25),
        };
        // The air is loudest just before the blow lands.
        let contact_seconds = fighter.ticks_to_contact().map_or(0.0, |ticks| ticks as f32 / TICKS_PER_SECOND);
        let wait_seconds = (contact_seconds - peak_seconds).clamp(0.0, 0.5);
        board.play(Play::new(cue).at(chest_of(fighter)).after(wait_seconds));
        board.play(Play::new(Cue::Cloth).at(chest_of(fighter)).after(wait_seconds * 0.5));
        self.speak(fighter, utterance, chance, board);
    }

    fn hear_hit(&mut self, scene: &Scene, moment: FightEvent, board: &mut SoundBoard) {
        let FightEvent::Hit {
            attacker,
            victim,
            source,
            zone,
            damage_milli,
            spot,
            height_um,
            is_blocked,
            is_parried,
            is_weapon_clash,
            ..
        } = moment
        else {
            return;
        };
        let fighters = scene.fight.fighters();
        let (striker, sufferer) = (&fighters[attacker], &fighters[victim]);
        let place = place_of(spot, height_um);
        let damage = damage_milli as f32 / 1000.0;
        let own_weapon = if let HitSource::Weapon(weapon) = source { weapon } else { Weapon::Fists };
        if is_blocked || is_parried {
            if is_parried {
                board.play(Play::new(Cue::Parry).at(place));
            }
            if is_weapon_clash {
                board.play(Play::new(Cue::Clash(own_weapon)).at(place));
                board.play(Play::new(Cue::Clash(sufferer.weapon)).at(place).louder(-3.5).after(0.006));
            } else {
                if !matches!(source, HitSource::Power(_) | HitSource::Tool(_)) {
                    board.play(Play::new(Cue::Blocked(own_weapon)).at(place));
                }
                board.play(Play::new(Cue::Blocked(sufferer.weapon)).at(place).louder(-5.0).after(0.008));
            }
            return;
        }
        let pain = pain_of(damage);
        let force = if pain == Pain::Big { Force::Heavy } else { Force::Light };
        // Between the steps of pain the loudness follows the damage.
        let louder = (damage - 8.0).clamp(-6.0, 10.0) * 0.22;
        match source {
            HitSource::Weapon(_) | HitSource::Body | HitSource::Throw => board.play(Play::new(Cue::WeaponHit(own_weapon, force)).at(place).louder(louder)),
            HitSource::Tool(tool) => board.play(Play::new(Cue::ToolHit(tool)).at(place)),
            HitSource::Power(power) if !strikes_by_itself(power) => board.play(Play::new(Cue::Power(power, Act::Impact)).at(place)),
            HitSource::Power(_) => {}
        }
        board.play(Play::new(Cue::BodyHit(zone, pain)).at(place).louder(louder));
        let is_through_guard = self.memories[victim].was_blocking && striker.strike_spec().is_some_and(|strike| strike.breaks_block);
        if is_through_guard && matches!(source, HitSource::Weapon(_) | HitSource::Body) {
            board.play(Play::new(Cue::GuardBreak).at(place));
        }
        if sufferer.is_defeated() {
            return;
        }
        match pain {
            Pain::Big => self.speak(sufferer, Utterance::BadlyHurt, 0.9, board),
            Pain::Middle => self.speak(sufferer, Utterance::Hurt, 0.6, board),
            Pain::Small => self.speak(sufferer, Utterance::Hurt, if zone == HitZone::Head { 0.4 } else { 0.22 }, board),
        }
    }

    fn hear_defeat(&mut self, scene: &Scene, loser: usize, board: &mut SoundBoard) {
        let fighters = scene.fight.fighters();
        let fallen = &fighters[loser];
        let place = chest_of(fallen);
        if !is_decided(scene.fight, loser) {
            board.hush(0.12, 0.7);
            board.play(Play::new(Cue::FinalBlow).at(place).close().louder(-6.0).after(0.04));
            self.speak(fallen, Utterance::Death, 1.0, board);
            return;
        }
        // A breath of silence, the deep blow, and then only the heart is left.
        board.hush(0.75, 2.2);
        board.play(Play::new(Cue::FinalBlow).at(place).close().after(0.05));
        self.speak(fallen, Utterance::Death, 1.0, board);
        for (beat, fainter) in [(0.95, 0.0), (1.75, -3.0), (2.65, -7.0)] {
            board.play(Play::new(Cue::Heartbeat).close().after(beat).louder(fainter));
        }
    }

    /// The finish runs slowly while the fight does, so every part waits for its own moment.
    fn follow_downfalls(&mut self, scene: &Scene, board: &mut SoundBoard) {
        for (player, memory) in self.memories.iter_mut().enumerate() {
            let Some(downfall) = scene.downfalls.iter().find(|downfall| downfall.victim == player) else {
                memory.finish_heard_until = None;
                continue;
            };
            let heard_until = memory.finish_heard_until.replace(downfall.seconds);
            let fallen = &scene.fight.fighters()[player];
            let weight = weight_of(fallen.name);
            let floor = scene.ambience.floor();
            let fainter = if downfall.ends_the_round { 0.0 } else { -6.0 };
            let stages = stages_of(downfall.winner);
            for (number, (moment, stage)) in stages.iter().enumerate() {
                if *moment > downfall.seconds || heard_until.is_some_and(|heard| *moment <= heard) {
                    continue;
                }
                match stage {
                    Stage::Plays(part) => board.play(Play::new(Cue::Finish(downfall.winner, *part)).at(chest_of(fallen)).close().louder(fainter)),
                    Stage::Lands(strength) => {
                        let louder = fainter + strength * 7.0 - 4.0 + (weight - 1.0) * 4.0;
                        board.play(Play::new(Cue::BodyFall(floor)).at(feet_of(fallen)).close().pace(1.12 - weight * 0.14).louder(louder));
                        if number + 1 == stages.len() {
                            board.play(Play::new(Cue::WeaponDrop(fallen.weapon, floor)).at(feet_of(fallen)).close().after(0.2).louder(fainter));
                        }
                    }
                }
            }
        }
    }

    fn hear_fall(&mut self, fighter: &Fighter, floor: Floor, board: &mut SoundBoard) {
        let weight = weight_of(fighter.name);
        let fall = Play::new(Cue::BodyFall(floor)).at(feet_of(fighter)).pace(1.12 - weight * 0.14).louder((weight - 1.0) * 4.0);
        if fighter.is_defeated() {
            board.play(fall.close().louder(1.5));
            board.play(Play::new(Cue::WeaponDrop(fighter.weapon, floor)).at(feet_of(fighter)).close().after(0.2));
        } else {
            board.play(fall);
        }
    }

    fn hear_round_end(&mut self, scene: &Scene, winner: Option<usize>, board: &mut SoundBoard) {
        let Some(winner) = winner else {
            board.play(Play::new(Cue::Phrase(Phrase::RoundBegins)).after(0.4));
            return;
        };
        for fighter in scene.fight.fighters().iter().filter(|fighter| team_of(fighter.player) == winner && !fighter.is_defeated()).take(1) {
            self.speak(fighter, Utterance::Victory, 1.0, board);
        }
        // The end of the whole match has its own phrase, and it comes soon.
        if scene.fight.wins(winner) < WINS_NEEDED {
            let phrase = if winner == team_of(scene.local_player) { Phrase::RoundWon } else { Phrase::RoundLost };
            board.play(Play::new(Cue::Phrase(phrase)).close().after(2.1));
        }
    }

    fn hear_ailments(&mut self, fighter: &Fighter, board: &mut SoundBoard) {
        let memory = &mut self.memories[fighter.player];
        let has_ailments = [
            (Ailment::Burning, fighter.burning_centiticks),
            (Ailment::Poisoned, fighter.poisoned_centiticks),
            (Ailment::Bleeding, fighter.bleeding_centiticks),
            (Ailment::Slowed, fighter.slowed_centiticks),
        ]
        .map(|(ailment, left)| (ailment, left > 0 && !fighter.is_defeated()));
        let chest = chest_of(fighter);
        for (had, (ailment, has)) in memory.had_ailments.iter_mut().zip(has_ailments) {
            if has && !*had {
                board.play(Play::new(Cue::Ailment(ailment)).at(chest).louder(4.0));
                memory.ailment_waits_seconds = AILMENT_REPEATS_SECONDS;
            }
            *had = has;
        }
        if memory.ailment_waits_seconds <= 0.0
            && let Some((ailment, _)) = has_ailments.into_iter().find(|(ailment, has)| *has && *ailment != Ailment::Slowed)
        {
            board.play(Play::new(Cue::Ailment(ailment)).at(chest).louder(-4.0));
            memory.ailment_waits_seconds = AILMENT_REPEATS_SECONDS;
        }
    }

    fn hear_steps(&mut self, scene: &Scene, fighter: &Fighter, board: &mut SoundBoard) {
        let Some(feet) = scene.feet[fighter.player] else { return };
        let is_walking = fighter.is_grounded() && !matches!(fighter.state, FighterState::Fallen | FighterState::Lifted | FighterState::Held);
        let metres_per_second = metres(fighter.velocity.length_um());
        for (foot, place) in self.memories[fighter.player].feet.iter_mut().zip(feet) {
            if !foot.is_known || !is_walking {
                *foot = Foot {
                    lowest_metres: if foot.is_known { foot.lowest_metres.min(place.y) } else { place.y },
                    is_known: true,
                    is_lifted: false,
                };
                continue;
            }
            // Floors are flat, but the lowest point of a foot changes a little with the stance.
            foot.lowest_metres = (foot.lowest_metres + 0.02 * scene.seconds).min(place.y);
            let height = place.y - foot.lowest_metres;
            if height > STEP_LIFT_METRES {
                foot.is_lifted = true;
            } else if foot.is_lifted && height < STEP_DOWN_METRES {
                foot.is_lifted = false;
                let weight = weight_of(fighter.name);
                let louder = (metres_per_second - 1.5).clamp(-1.5, 3.0) * 1.5 + (weight - 1.0) * 6.0;
                board.play(Play::new(Cue::Footstep(scene.ambience.floor())).at(place).louder(louder).pace(1.25 - weight * 0.25));
            }
        }
    }

    /// The fight music is always there; the second layer comes with low health.
    fn follow_danger(&mut self, scene: &Scene, board: &mut SoundBoard) {
        let (fight_share, danger_share) = match scene.fight.phase() {
            MatchPhase::MatchOver { .. } => (0.0, 0.0),
            MatchPhase::RoundOver(_) => (0.55, 0.0),
            MatchPhase::Intro => (0.8, 0.0),
            MatchPhase::Fight => {
                let lowest_health = scene
                    .fight
                    .fighters()
                    .iter()
                    .filter(|fighter| !fighter.is_defeated())
                    .map(|fighter| fighter.health_milli as f32 / fighter.full_health_milli() as f32)
                    .fold(1.0, f32::min);
                let danger = ((DANGER_STARTS_AT - lowest_health) / (DANGER_STARTS_AT - DANGER_FULL_AT)).clamp(0.0, 1.0);
                (1.0, if scene.fight.is_sudden_death() { 1.0 } else { danger })
            }
        };
        self.danger += (danger_share - self.danger) * (1.0 - (-scene.seconds / 1.5).exp());
        board.lay_beds(&[
            (Cue::Ambience(scene.ambience), 1.0),
            (Cue::Music(Music::Fight), fight_share),
            (Cue::Music(Music::Danger), if self.danger > 0.02 { self.danger } else { 0.0 }),
        ]);
    }
}
