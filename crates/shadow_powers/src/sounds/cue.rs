//! Every sound of the game by name, how loud it is, and how many of its kind may be heard at once.

use super::announcer::{Announcement, announcement_sound};
use super::damage::{Ailment, Pain, ailment_sound, body_sound, guard_break_sound, kick_swing, parry_sound, reflect_sound};
use super::elements::{Act, explosion_sound, power_sound, protection_sound, tool_hit_sound, toss_sound};
use super::endings::{MenuSound, Phrase, body_fall_sound, final_blow_sound, heartbeat_sound, menu_sound, phrase_sound, weapon_drop_sound};
use super::finales::{FinishPart, finish_sound, parts_of};
use super::life::{Ambience, Floor, LOOP_OVERLAP_SECONDS, ambience_sound, cloth_sound, dodge_sound, footstep_sound, grab_sound, jump_sound};
use super::music::{Music, music_sound};
use super::tape::Clip;
use super::voices::{Utterance, voice_sound};
use super::weapons::{Force, blocked_sound, clash_sound, hit_sound, swing_sound};
use fight_core::{FighterName, HitZone, PowerKind, ProtectionKind, ToolKind, Weapon};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    Swing(Weapon, Force),
    WeaponHit(Weapon, Force),
    Blocked(Weapon),
    Clash(Weapon),
    KickSwing,
    BodyHit(HitZone, Pain),
    Parry,
    GuardBreak,
    Reflect,
    Ailment(Ailment),
    Voice(FighterName, Utterance),
    Power(PowerKind, Act),
    Toss(ToolKind),
    ToolHit(ToolKind),
    Explosion,
    Protection(ProtectionKind),
    Finish(FighterName, FinishPart),
    FinalBlow,
    Heartbeat,
    BodyFall(Floor),
    WeaponDrop(Weapon, Floor),
    Phrase(Phrase),
    Announcer(Announcement),
    Menu(MenuSound),
    Footstep(Floor),
    Cloth,
    Jump,
    Dodge,
    Grab,
    Ambience(Ambience),
    Music(Music),
}

/// Sounds of one kind share the places they may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Swing,
    Strike,
    Body,
    Voice,
    Power,
    Tool,
    Ailment,
    Life,
    Ending,
    Menu,
    Bed,
}

impl Kind {
    pub fn most_at_once(self) -> usize {
        match self {
            Self::Swing | Self::Voice | Self::Tool | Self::Life => 4,
            Self::Strike | Self::Power => 6,
            Self::Body => 3,
            Self::Ailment | Self::Menu => 2,
            Self::Ending => 8,
            Self::Bed => 4,
        }
    }
}

impl Cue {
    pub fn kind(self) -> Kind {
        match self {
            Self::Swing(..) | Self::KickSwing => Kind::Swing,
            Self::WeaponHit(..) | Self::Blocked(_) | Self::Clash(_) | Self::Parry | Self::GuardBreak | Self::Reflect => Kind::Strike,
            Self::BodyHit(..) => Kind::Body,
            Self::Ailment(_) => Kind::Ailment,
            Self::Voice(..) => Kind::Voice,
            Self::Power(..) | Self::Explosion | Self::Protection(_) => Kind::Power,
            Self::Toss(_) | Self::ToolHit(_) => Kind::Tool,
            Self::Finish(..) | Self::FinalBlow | Self::Heartbeat | Self::BodyFall(_) | Self::WeaponDrop(..) | Self::Phrase(_) | Self::Announcer(_) => Kind::Ending,
            Self::Menu(_) => Kind::Menu,
            Self::Footstep(_) | Self::Cloth | Self::Jump | Self::Dodge | Self::Grab => Kind::Life,
            Self::Ambience(_) | Self::Music(_) => Kind::Bed,
        }
    }

    pub fn level_decibels(self) -> f32 {
        match self {
            Self::Swing(_, Force::Light) => -9.0,
            Self::Swing(_, Force::Heavy) => -5.0,
            Self::KickSwing => -11.0,
            Self::WeaponHit(_, Force::Light) => -1.0,
            Self::WeaponHit(_, Force::Heavy) => 2.0,
            Self::Blocked(_) => -3.0,
            Self::Clash(_) => -2.0,
            Self::BodyHit(_, Pain::Small) => -7.0,
            Self::BodyHit(_, Pain::Middle) => -2.0,
            Self::BodyHit(_, Pain::Big) => 2.5,
            Self::Parry => 1.0,
            Self::GuardBreak => 2.0,
            Self::Reflect => -4.0,
            Self::Ailment(_) => -9.0,
            Self::Voice(_, Utterance::Strike | Utterance::Effort) => -9.0,
            Self::Voice(_, Utterance::Shout | Utterance::Hurt) => -5.0,
            Self::Voice(_, Utterance::Cast | Utterance::Victory) => -4.5,
            Self::Voice(_, Utterance::BadlyHurt) => -2.5,
            Self::Voice(_, Utterance::Death) => 1.0,
            Self::Power(_, Act::Charge) => -6.0,
            Self::Power(power, Act::Release) => if power.is_super() { 1.0 } else { -1.5 },
            Self::Power(PowerKind::IceTrail, Act::Impact) => -8.0,
            Self::Power(PowerKind::WarDrum, Act::Impact) => 1.5,
            Self::Power(power, Act::Impact) => if power.is_super() { -1.5 } else { 0.0 },
            Self::Explosion => 1.5,
            Self::Toss(_) => -6.0,
            Self::ToolHit(_) => -2.0,
            Self::Protection(_) => -4.0,
            Self::Finish(_, FinishPart::Opening) => -3.0,
            Self::Finish(_, FinishPart::Blow) => 0.0,
            Self::Finish(_, FinishPart::Last) => 2.0,
            Self::FinalBlow => 5.0,
            Self::Heartbeat => -3.0,
            Self::BodyFall(_) => -1.0,
            Self::WeaponDrop(..) => -7.0,
            Self::Phrase(_) => -4.0,
            Self::Announcer(_) => 0.0,
            Self::Menu(_) => -13.0,
            Self::Footstep(_) => -20.0,
            Self::Cloth => -24.0,
            Self::Jump | Self::Dodge => -12.0,
            Self::Grab => -6.0,
            Self::Ambience(_) => -21.0,
            Self::Music(Music::Menu) => -17.0,
            Self::Music(_) => -19.0,
        }
    }

    /// Variants keep a repeated sound from being heard as the same one.
    pub fn variants(self) -> u8 {
        match self {
            Self::Swing(_, Force::Light) | Self::WeaponHit(_, Force::Light) | Self::BodyHit(..) | Self::KickSwing => 3,
            Self::Swing(_, Force::Heavy) | Self::WeaponHit(_, Force::Heavy) | Self::Blocked(_) | Self::Clash(_) | Self::Parry | Self::Explosion | Self::Dodge | Self::BodyFall(_) | Self::Ailment(_) => 2,
            Self::Voice(_, utterance) => utterance.variants(),
            Self::Power(PowerKind::WarDrum | PowerKind::ThunderDrums | PowerKind::IceTrail | PowerKind::CrowStorm, Act::Impact) => 3,
            Self::Power(power, Act::Impact) => if power.is_super() { 2 } else { 1 },
            Self::Footstep(_) => 5,
            Self::Cloth => 3,
            _ => 1,
        }
    }

    /// The same sound again sooner than this would only be louder, not richer.
    pub fn shortest_gap_seconds(self) -> f32 {
        match self {
            Self::Power(_, Act::Impact) => 0.07,
            Self::Footstep(_) | Self::Cloth => 0.11,
            Self::Ailment(_) => 0.3,
            Self::FinalBlow | Self::Phrase(_) | Self::Announcer(_) => 1.0,
            _ => 0.03,
        }
    }

    /// How far music and ambience step back for it.
    pub fn duck(self) -> f32 {
        match self {
            Self::FinalBlow | Self::Finish(..) => 0.85,
            Self::Phrase(Phrase::RoundBegins | Phrase::FightBegins) => 0.3,
            Self::Phrase(_) => 0.75,
            Self::Power(power, Act::Release) if power.is_super() => 0.6,
            Self::Announcer(_) | Self::Explosion | Self::GuardBreak | Self::BodyHit(_, Pain::Big) | Self::Voice(_, Utterance::Death) => 0.5,
            Self::Power(..) | Self::Parry | Self::WeaponHit(_, Force::Heavy) => 0.3,
            _ => 0.0,
        }
    }

    /// How much of it the walls of the arena send back.
    pub fn echo_share(self) -> f32 {
        match self.kind() {
            Kind::Menu | Kind::Bed => 0.0,
            Kind::Swing | Kind::Life => 0.5,
            Kind::Body => 0.7,
            Kind::Strike | Kind::Voice | Kind::Power | Kind::Tool | Kind::Ailment | Kind::Ending => 1.0,
        }
    }

    pub fn record(self, variant: u8) -> Clip {
        match self {
            Self::Swing(weapon, force) => swing_sound(weapon, force, variant).into_clip(),
            Self::WeaponHit(weapon, force) => hit_sound(weapon, force, variant).into_clip(),
            Self::Blocked(weapon) => blocked_sound(weapon, variant).into_clip(),
            Self::Clash(weapon) => clash_sound(weapon, variant).into_clip(),
            Self::KickSwing => kick_swing(variant).into_small_clip(),
            Self::BodyHit(zone, pain) => body_sound(zone, pain, variant).into_small_clip(),
            Self::Parry => parry_sound(variant).into_clip(),
            Self::GuardBreak => guard_break_sound().into_clip(),
            Self::Reflect => reflect_sound().into_clip(),
            Self::Ailment(ailment) => ailment_sound(ailment, variant).into_clip(),
            Self::Voice(fighter, utterance) => voice_sound(fighter, utterance, variant).into_small_clip(),
            Self::Power(power, act) => power_sound(power, act, variant).into_clip(),
            Self::Toss(tool) => toss_sound(tool).into_clip(),
            Self::ToolHit(tool) => tool_hit_sound(tool).into_clip(),
            Self::Explosion => explosion_sound(variant).into_clip(),
            Self::Protection(protection) => protection_sound(protection).into_clip(),
            Self::Finish(fighter, part) => finish_sound(fighter, part).into_clip(),
            Self::FinalBlow => final_blow_sound().into_small_clip(),
            Self::Heartbeat => heartbeat_sound().into_small_clip(),
            Self::BodyFall(floor) => body_fall_sound(floor, variant).into_clip(),
            Self::WeaponDrop(weapon, floor) => weapon_drop_sound(weapon, floor).into_clip(),
            Self::Phrase(phrase) => phrase_sound(phrase).into_small_clip(),
            Self::Announcer(announcement) => announcement_sound(announcement).into_small_clip(),
            Self::Menu(sound) => menu_sound(sound).into_small_clip(),
            Self::Footstep(floor) => footstep_sound(floor, variant).into_clip(),
            Self::Cloth => cloth_sound(variant).into_small_clip(),
            Self::Jump => jump_sound().into_small_clip(),
            Self::Dodge => dodge_sound(variant).into_small_clip(),
            Self::Grab => grab_sound().into_small_clip(),
            Self::Ambience(ambience) => ambience_sound(ambience).into_loop(LOOP_OVERLAP_SECONDS),
            Self::Music(music) => music_sound(music).into_bars(music.seconds()),
        }
    }

    /// What can be heard anywhere, in the order in which it is needed.
    pub fn always() -> Vec<Self> {
        let mut cues = vec![Self::Menu(MenuSound::Move), Self::Menu(MenuSound::Pick), Self::Menu(MenuSound::Back), Self::Music(Music::Menu)];
        for pain in [Pain::Small, Pain::Middle, Pain::Big] {
            cues.extend([HitZone::Head, HitZone::Body, HitZone::Legs].map(|zone| Self::BodyHit(zone, pain)));
        }
        cues.extend([Self::KickSwing, Self::Jump, Self::Dodge, Self::Grab, Self::Cloth, Self::Parry, Self::GuardBreak, Self::Reflect, Self::Explosion]);
        // Kicks and throws land like fists, whatever somebody carries.
        cues.extend([Self::WeaponHit(Weapon::Fists, Force::Light), Self::WeaponHit(Weapon::Fists, Force::Heavy), Self::Blocked(Weapon::Fists)]);
        cues.extend(Phrase::ALL.map(Self::Phrase));
        cues.extend(Announcement::ALL.map(Self::Announcer));
        cues.extend([Self::FinalBlow, Self::Heartbeat]);
        cues.extend(Ailment::ALL.map(Self::Ailment));
        cues
    }

    pub fn of_warrior(fighter: FighterName, weapon: Weapon, floor: Floor) -> Vec<Self> {
        let forces = [Force::Light, Force::Heavy];
        let mut cues = Vec::new();
        cues.extend(forces.map(|force| Self::Swing(weapon, force)));
        cues.extend(forces.map(|force| Self::WeaponHit(weapon, force)));
        cues.extend([Self::Blocked(weapon), Self::Clash(weapon)]);
        cues.extend(Utterance::ALL.map(|utterance| Self::Voice(fighter, utterance)));
        for power in [fighter.power(), fighter.super_power()] {
            cues.extend([Act::Charge, Act::Release, Act::Impact].map(|act| Self::Power(power, act)));
        }
        cues.extend([Self::Toss(fighter.tool()), Self::ToolHit(fighter.tool()), Self::Protection(fighter.protection())]);
        cues.extend(parts_of(fighter).map(|part| Self::Finish(fighter, part)));
        cues.push(Self::WeaponDrop(weapon, floor));
        cues
    }

    pub fn of_arena(ambience: Ambience) -> Vec<Self> {
        vec![Self::Footstep(ambience.floor()), Self::BodyFall(ambience.floor()), Self::Ambience(ambience)]
    }
}
