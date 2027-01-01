use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings};
use bevy::prelude::*;
use fight_core::PowerKind;
use fight_core::random::SeededRandom;
use std::collections::HashMap;
use std::f32::consts::TAU;

const SAMPLES_PER_SECOND: u32 = 44_100;
const SOUNDS_AT_ONCE_MAXIMUM: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    Swing,
    HeavySwing,
    MenuMove,
    MenuPick,
    Jump,
    Hit,
    HeavyHit,
    Slash,
    Clash,
    Parry,
    Block,
    Fall,
    Gong,
    Charge,
    SuperCharge,
    Grab,
    Fire,
    Lightning,
    Ice,
    Earth,
    Wind,
    Water,
    Shadow,
    Poison,
    Sun,
    Toss,
    Shield,
    Reflect,
    Dodge,
    Defeat,
    Explosion,
    Roar,
    Blood,
}

#[derive(Resource)]
pub struct SoundBoard {
    ready: HashMap<Sound, Handle<AudioSource>>,
    queue: Vec<Sound>,
}

impl SoundBoard {
    pub fn play(&mut self, sound: Sound) {
        self.queue.push(sound);
    }
}

pub fn power_sound(power: PowerKind) -> Sound {
    match power {
        PowerKind::Fireball | PowerKind::FireBeam | PowerKind::FlameWave | PowerKind::WishingFire | PowerKind::MeteorShower => Sound::Fire,
        PowerKind::LightningStrike | PowerKind::LightningStorm => Sound::Lightning,
        PowerKind::IceTrail | PowerKind::IceEruption => Sound::Ice,
        PowerKind::Shockwave | PowerKind::FallingBoulders | PowerKind::IronCharge | PowerKind::IronStorm | PowerKind::WarDrum | PowerKind::ThunderDrums | PowerKind::Stampede | PowerKind::Earthquake => Sound::Earth,
        PowerKind::WindBlade | PowerKind::Tornado | PowerKind::SandBlast | PowerKind::Sandstorm | PowerKind::BlossomRing | PowerKind::PetalStorm | PowerKind::SpiritPalm | PowerKind::ThousandPalms => Sound::Wind,
        PowerKind::ShadowStep | PowerKind::ShadowClones | PowerKind::VoidPull | PowerKind::Eclipse | PowerKind::CrowFlock | PowerKind::CrowStorm => Sound::Shadow,
        PowerKind::PoisonCloud | PowerKind::VenomRain | PowerKind::VenomSpit | PowerKind::SnakePit => Sound::Poison,
        PowerKind::SunFlare | PowerKind::SolarRain | PowerKind::SpiritTrident | PowerKind::TridentRain | PowerKind::FallingStar | PowerKind::MoonArc | PowerKind::MoonFall => Sound::Sun,
        PowerKind::TideWave | PowerKind::Maelstrom => Sound::Water,
        PowerKind::TigerPounce | PowerKind::TigerHunt => Sound::Roar,
        PowerKind::BloodDrain | PowerKind::CrimsonBloom => Sound::Blood,
        PowerKind::TimeBomb | PowerKind::BombRain | PowerKind::Shackle | PowerKind::IronCage => Sound::Toss,
    }
}

#[derive(Clone, Copy)]
struct Envelope {
    volume: f32,
    seconds: f32,
    attack_seconds: f32,
    delay_seconds: f32,
}

const fn fade(volume: f32, seconds: f32) -> Envelope {
    Envelope {
        volume,
        seconds,
        attack_seconds: 0.002,
        delay_seconds: 0.0,
    }
}

const fn swell(volume: f32, seconds: f32, attack_seconds: f32) -> Envelope {
    Envelope {
        volume,
        seconds,
        attack_seconds,
        delay_seconds: 0.0,
    }
}

impl Envelope {
    fn loudness(&self, age_seconds: f32) -> f32 {
        if age_seconds < self.attack_seconds {
            self.volume * age_seconds / self.attack_seconds
        } else {
            let fading = (age_seconds - self.attack_seconds) / (self.seconds - self.attack_seconds);
            self.volume * 0.0008f32.powf(fading) * (1.0 - fading)
        }
    }
}

#[derive(Clone, Copy)]
enum Filter {
    Low,
    Band(f32),
    High,
}

struct Recording {
    samples: Vec<f32>,
    noise: SeededRandom,
}

impl Recording {
    fn new(noise_seed: u64) -> Self {
        Self {
            samples: Vec::new(),
            noise: SeededRandom::new(noise_seed),
        }
    }

    fn add(&mut self, envelope: Envelope, mut sample_at: impl FnMut(&mut SeededRandom, f32) -> f32) {
        let first = (envelope.delay_seconds * SAMPLES_PER_SECOND as f32) as usize;
        let count = (envelope.seconds * SAMPLES_PER_SECOND as f32) as usize;
        if self.samples.len() < first + count {
            self.samples.resize(first + count, 0.0);
        }
        for index in 0..count {
            let age_seconds = index as f32 / SAMPLES_PER_SECOND as f32;
            self.samples[first + index] += sample_at(&mut self.noise, age_seconds / envelope.seconds) * envelope.loudness(age_seconds);
        }
    }

    fn hiss(mut self, from_hertz: f32, to_hertz: f32, filter: Filter, envelope: Envelope) -> Self {
        let (mut low, mut band) = (0.0f32, 0.0f32);
        self.add(envelope, |noise, share| {
            let hertz = from_hertz * (to_hertz / from_hertz).powf(share);
            let tuning = 2.0 * (std::f32::consts::PI * (hertz / SAMPLES_PER_SECOND as f32).min(0.16)).sin();
            let resistance = if let Filter::Band(sharpness) = filter { 1.0 / sharpness } else { 1.0 };
            let white = noise.between(-10_000, 10_000) as f32 / 10_000.0;
            low += tuning * band;
            let high = white - low - resistance * band;
            band += tuning * high;
            match filter {
                Filter::Low => low,
                Filter::Band(_) => band,
                Filter::High => high,
            }
        });
        self
    }

    fn tone(mut self, from_hertz: f32, to_hertz: f32, envelope: Envelope) -> Self {
        let mut turn = 0.0f32;
        self.add(envelope, |_, share| {
            turn += from_hertz * (to_hertz / from_hertz).powf(share) / SAMPLES_PER_SECOND as f32;
            (turn * TAU).sin()
        });
        self
    }

    fn bells(self, hertz: &[f32], envelope: Envelope) -> Self {
        hertz.iter().enumerate().fold(self, |recording, (index, hertz)| {
            let quieter = Envelope {
                volume: envelope.volume / (1.0 + index as f32 * 0.45),
                ..envelope
            };
            recording.tone(*hertz, hertz * 0.985, quieter)
        })
    }

    fn into_wav(self) -> AudioSource {
        let samples: Vec<u8> = self
            .samples
            .iter()
            .flat_map(|sample| ((sample.tanh() * 0.9 * f32::from(i16::MAX)) as i16).to_le_bytes())
            .collect();
        let mut wav = Vec::with_capacity(44 + samples.len());
        wav.extend(b"RIFF");
        wav.extend((36 + samples.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(SAMPLES_PER_SECOND.to_le_bytes());
        wav.extend((SAMPLES_PER_SECOND * 2).to_le_bytes());
        wav.extend(2u16.to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend((samples.len() as u32).to_le_bytes());
        wav.extend(samples);
        AudioSource { bytes: wav.into() }
    }
}

fn record(sound: Sound) -> Recording {
    use Filter::{Band, High, Low};
    let recording = Recording::new(sound as u64 + 11);
    match sound {
        Sound::Swing => recording.hiss(500.0, 1900.0, Band(2.2), swell(0.3, 0.17, 0.05)),
        Sound::HeavySwing => recording.hiss(300.0, 1500.0, Band(1.8), swell(0.42, 0.26, 0.09)),
        Sound::MenuMove => recording.tone(420.0, 520.0, fade(0.1, 0.08)),
        Sound::MenuPick => recording.tone(260.0, 520.0, fade(0.18, 0.22)).hiss(3000.0, 400.0, Low, fade(0.08, 0.25)),
        Sound::Jump => recording.hiss(300.0, 900.0, Band(1.2), swell(0.2, 0.18, 0.04)),
        Sound::Hit => recording.hiss(2600.0, 180.0, Low, fade(0.8, 0.12)).tone(150.0, 42.0, fade(0.6, 0.2)),
        Sound::HeavyHit => recording.hiss(2200.0, 120.0, Low, fade(1.1, 0.18)).tone(125.0, 34.0, fade(0.95, 0.32)),
        Sound::Slash => recording.hiss(7000.0, 1400.0, Band(1.6), fade(0.7, 0.16)).bells(&[2350.0, 3480.0], fade(0.07, 0.22)),
        Sound::Clash => recording
            .bells(&[1180.0, 1930.0, 2790.0, 4120.0], fade(0.17, 0.4))
            .hiss(6000.0, 2400.0, High, fade(0.16, 0.08)),
        Sound::Parry => recording
            .bells(&[1560.0, 2480.0, 3720.0, 5210.0], fade(0.24, 0.75))
            .hiss(7000.0, 3000.0, High, fade(0.22, 0.1)),
        Sound::Block => recording.hiss(1200.0, 500.0, Band(1.2), fade(0.6, 0.09)).tone(210.0, 120.0, fade(0.35, 0.1)),
        Sound::Fall => recording.tone(95.0, 34.0, fade(0.9, 0.35)).hiss(700.0, 90.0, Low, fade(0.8, 0.3)),
        Sound::Gong => recording
            .bells(&[98.0, 147.0, 233.0, 311.0, 447.0], fade(0.42, 2.4))
            .hiss(2400.0, 300.0, Low, fade(0.12, 0.5)),
        Sound::Charge => recording
            .tone(70.0, 420.0, swell(0.12, 0.3, 0.24))
            .hiss(300.0, 4200.0, Band(1.5), swell(0.25, 0.3, 0.24)),
        Sound::SuperCharge => recording
            .tone(60.0, 480.0, swell(0.2, 0.95, 0.76))
            .hiss(200.0, 4200.0, Band(1.5), swell(0.35, 0.95, 0.76)),
        Sound::Grab => recording.hiss(900.0, 240.0, Low, fade(0.7, 0.12)).tone(170.0, 90.0, fade(0.4, 0.12)),
        Sound::Fire => recording.hiss(260.0, 1300.0, Low, swell(1.1, 0.75, 0.05)).tone(120.0, 50.0, fade(0.35, 0.5)),
        Sound::Lightning => recording
            .hiss(6500.0, 700.0, High, fade(0.35, 0.22))
            .hiss(
                1600.0,
                70.0,
                Low,
                Envelope {
                    delay_seconds: 0.03,
                    ..fade(1.4, 1.1)
                },
            )
            .tone(1400.0, 60.0, fade(0.2, 0.16)),
        Sound::Ice => {
            let shards = [1720.0, 3650.0, 2480.0, 3980.0, 1960.0, 2890.0];
            let ringing = shards.iter().enumerate().fold(recording, |recording, (index, hertz)| {
                recording.tone(
                    *hertz,
                    900.0,
                    Envelope {
                        delay_seconds: index as f32 * 0.035,
                        ..fade(0.13, 0.18)
                    },
                )
            });
            ringing.hiss(5200.0, 1800.0, High, fade(0.2, 0.35))
        }
        Sound::Earth => recording.tone(72.0, 26.0, fade(1.1, 0.9)).hiss(420.0, 60.0, Low, fade(1.4, 0.9)),
        Sound::Wind => recording
            .hiss(300.0, 1600.0, Band(2.6), swell(0.8, 0.8, 0.22))
            .hiss(900.0, 2600.0, Band(3.0), swell(0.3, 0.6, 0.15)),
        Sound::Water => recording
            .hiss(1800.0, 240.0, Low, swell(1.3, 1.0, 0.18))
            .hiss(600.0, 1500.0, Band(1.2), swell(0.4, 0.8, 0.3)),
        Sound::Shadow => recording.tone(210.0, 48.0, swell(0.5, 0.7, 0.05)).hiss(240.0, 90.0, Band(3.0), swell(0.9, 0.7, 0.2)),
        Sound::Poison => recording.hiss(700.0, 260.0, Band(2.0), swell(0.6, 0.7, 0.12)).tone(330.0, 140.0, fade(0.12, 0.4)),
        Sound::Sun => recording
            .bells(&[392.0, 588.0, 784.0, 1176.0], swell(0.22, 0.9, 0.06))
            .hiss(900.0, 4200.0, Band(1.4), swell(0.4, 0.5, 0.08)),
        Sound::Toss => recording.hiss(1800.0, 5200.0, Band(3.2), swell(0.4, 0.16, 0.03)).tone(1500.0, 2300.0, fade(0.04, 0.12)),
        Sound::Shield => recording.bells(&[294.0, 441.0, 662.0], swell(0.24, 0.8, 0.09)).hiss(500.0, 2200.0, Band(1.6), swell(0.35, 0.5, 0.12)),
        Sound::Reflect => recording.bells(&[1320.0, 1980.0, 2640.0], fade(0.2, 0.5)).tone(500.0, 1900.0, fade(0.18, 0.18)),
        Sound::Dodge => recording.hiss(700.0, 2400.0, Band(1.4), swell(0.34, 0.22, 0.06)),
        Sound::Explosion => recording
            .tone(95.0, 24.0, fade(1.2, 1.0))
            .hiss(2400.0, 70.0, Low, fade(1.5, 1.1))
            .hiss(5200.0, 900.0, High, fade(0.3, 0.14)),
        Sound::Roar => recording
            .hiss(420.0, 190.0, Band(3.5), swell(1.1, 0.9, 0.12))
            .hiss(900.0, 380.0, Band(4.0), swell(0.5, 0.8, 0.1))
            .tone(118.0, 62.0, swell(0.45, 0.85, 0.1)),
        Sound::Blood => recording.hiss(300.0, 1100.0, Band(3.0), swell(0.7, 0.6, 0.3)).tone(180.0, 320.0, swell(0.2, 0.55, 0.25)),
        Sound::Defeat => recording.tone(150.0, 48.0, fade(0.8, 0.9)).bells(&[196.0, 233.0], fade(0.3, 1.4)),
    }
}

const EVERY_SOUND: [Sound; 33] = [
    Sound::Swing,
    Sound::HeavySwing,
    Sound::MenuMove,
    Sound::MenuPick,
    Sound::Jump,
    Sound::Hit,
    Sound::HeavyHit,
    Sound::Slash,
    Sound::Clash,
    Sound::Parry,
    Sound::Block,
    Sound::Fall,
    Sound::Gong,
    Sound::Charge,
    Sound::SuperCharge,
    Sound::Grab,
    Sound::Fire,
    Sound::Lightning,
    Sound::Ice,
    Sound::Earth,
    Sound::Wind,
    Sound::Water,
    Sound::Shadow,
    Sound::Poison,
    Sound::Sun,
    Sound::Toss,
    Sound::Shield,
    Sound::Reflect,
    Sound::Dodge,
    Sound::Defeat,
    Sound::Explosion,
    Sound::Roar,
    Sound::Blood,
];

pub fn plugin(app: &mut App) {
    let mut sources = app.world_mut().resource_mut::<Assets<AudioSource>>();
    let ready = EVERY_SOUND.map(|sound| (sound, sources.add(record(sound).into_wav()))).into();
    app.insert_resource(SoundBoard { ready, queue: Vec::new() })
        .add_systems(PostUpdate, play_queued_sounds);
}

fn play_queued_sounds(mut commands: Commands, mut board: ResMut<SoundBoard>, playing: Query<(), With<AudioPlayer>>) {
    let mut free_places = SOUNDS_AT_ONCE_MAXIMUM.saturating_sub(playing.iter().count());
    let mut played = Vec::new();
    for sound in std::mem::take(&mut board.queue) {
        if free_places == 0 || played.contains(&sound) {
            continue;
        }
        free_places -= 1;
        played.push(sound);
        commands.spawn((AudioPlayer::new(board.ready[&sound].clone()), PlaybackSettings::DESPAWN));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_audible_and_never_broken() {
        for sound in EVERY_SOUND {
            let samples = record(sound).samples;
            let loudest = samples.iter().fold(0.0f32, |loudest, sample| loudest.max(sample.abs()));
            assert!(samples.iter().all(|sample| sample.is_finite()), "{sound:?}");
            assert!((0.03..3.0).contains(&loudest), "{sound:?} {loudest}");
        }
    }
}
