//! Checks every sound without ears, and writes them to files so people can listen: see `write_all_sounds`.

use super::announcer::{Announcement, announcement_sound};
use super::board::{Ear, Preparation, SoundBoard};
use super::cue::Cue;
use super::damage::{Ailment, Pain};
use super::elements::{Act, owner_of};
use super::library::{Library, locked};
use super::finales::{FinishPart, Stage, stages_of};
use super::life::{Ambience, Floor};
use super::listener::{Downfall, FightListener, Scene};
use super::mixer::{BLOCK_FRAMES, Frame, Mixer, Start};
use super::music::Music;
use super::recordings::recording;
use super::tape::{Band, Clip, RATE, SAMPLES_PER_SECOND, Sieve, Tape, decibels};
use super::voices::{Utterance, recorded_voice, voice_sound};
use super::weapons::Force;
use crate::bundled_assets::BUNDLED_FILES;
use crate::effects::place_of;
use bevy::math::Vec3;
use fight_core::{Bot, BotLevel, FightEvent, FighterChoice, FighterName, FighterState, HitZone, Match, MatchPhase, MatchSetup, PowerKind, Weapon};
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn every_cue() -> Vec<Cue> {
    let mut cues = Cue::always();
    for weapon in Weapon::ALL {
        for force in [Force::Light, Force::Heavy] {
            cues.extend([Cue::Swing(weapon, force), Cue::WeaponHit(weapon, force)]);
        }
        cues.extend([Cue::Blocked(weapon), Cue::Clash(weapon)]);
        cues.extend(Floor::ALL.map(|floor| Cue::WeaponDrop(weapon, floor)));
    }
    for fighter in FighterName::ALL {
        cues.extend(Cue::of_warrior(fighter, Weapon::Fists, Floor::Stone));
    }
    cues.extend(Floor::ALL.into_iter().flat_map(|floor| [Cue::Footstep(floor), Cue::BodyFall(floor)]));
    cues.extend(Ambience::ALL.map(Cue::Ambience));
    cues.extend(Music::ALL.map(Cue::Music));
    let mut seen = HashSet::new();
    cues.retain(|cue| seen.insert(*cue));
    cues
}

fn is_loop(cue: Cue) -> bool {
    matches!(cue, Cue::Ambience(_) | Cue::Music(_))
}

fn height(sample: i16) -> f32 {
    f32::from(sample) / f32::from(i16::MAX)
}

#[test]
fn every_sound_is_audible_and_starts_and_ends_in_silence() {
    for cue in every_cue() {
        for variant in 0..cue.variants() {
            let clip = cue.record(variant);
            let loudest = clip.samples.iter().map(|sample| sample.unsigned_abs()).max().unwrap_or(0);
            assert!(loudest > 20_000, "{cue:?} {variant} is silent or broken");
            assert!(clip.volume.is_finite() && clip.volume > 0.0, "{cue:?} {variant}");
            let middle = clip.samples.iter().map(|sample| f64::from(*sample)).sum::<f64>() / clip.samples.len() as f64;
            assert!(middle.abs() < 200.0, "{cue:?} {variant} is off centre by {middle}");
            let (first, last) = (height(clip.samples[0]), height(clip.samples[clip.samples.len() - 1]));
            if is_loop(cue) {
                let largest_step = clip.samples.windows(2).map(|pair| (height(pair[1]) - height(pair[0])).abs()).fold(0.0, f32::max);
                assert!((first - last).abs() <= largest_step, "{cue:?} clicks where it begins again");
            } else {
                assert!(first.abs() < 0.05 && last.abs() < 0.01, "{cue:?} {variant} begins with {first} and ends with {last}");
            }
        }
    }
}

/// How the strength is spread over pitch and time; two sounds with the same picture sound the same.
fn picture_of(clip: &Clip) -> Vec<f32> {
    const BANDS: usize = 14;
    const SPANS: usize = 8;
    let span_length = (0.05 * clip.samples_per_second as f32) as usize;
    let mut picture = Vec::with_capacity(BANDS * SPANS);
    for span in 0..SPANS {
        for band in 0..BANDS {
            let hertz = 90.0 * 1.45f32.powi(band as i32);
            let (mut real, mut imaginary, mut count) = (0.0f32, 0.0f32, 0);
            let mut strength = 0.0;
            for (index, sample) in clip.samples.iter().skip(span * span_length).take(span_length).enumerate() {
                let turn = std::f32::consts::TAU * hertz * index as f32 / clip.samples_per_second as f32;
                real += height(*sample) * turn.cos();
                imaginary += height(*sample) * turn.sin();
                count += 1;
                if count == span_length / 4 {
                    strength += real.hypot(imaginary);
                    (real, imaginary, count) = (0.0, 0.0, 0);
                }
            }
            picture.push((1.0 + strength).ln());
        }
    }
    let middle = picture.iter().sum::<f32>() / picture.len() as f32;
    picture.iter_mut().for_each(|strength| *strength -= middle);
    let length = picture.iter().map(|strength| strength * strength).sum::<f32>().sqrt().max(1e-6);
    picture.iter_mut().for_each(|strength| *strength /= length);
    picture
}

#[test]
fn weapons_can_be_told_apart_by_swing_and_by_hit() {
    for cue_of in [|weapon| Cue::Swing(weapon, Force::Light), |weapon| Cue::WeaponHit(weapon, Force::Light)] {
        let pictures: Vec<Vec<f32>> = Weapon::ALL.iter().map(|weapon| picture_of(&cue_of(*weapon).record(0))).collect();
        for (one, first) in pictures.iter().enumerate() {
            for (other, second) in pictures.iter().enumerate().skip(one + 1) {
                let likeness: f32 = first.iter().zip(second).map(|(first, second)| first * second).sum();
                let (one, other) = (cue_of(Weapon::ALL[one]), cue_of(Weapon::ALL[other]));
                assert!(likeness < 0.975, "{one:?} sounds like {other:?}: {likeness}");
            }
        }
    }
}

fn wait_for(library: &Library) {
    while library.waiting_count() > 0 {
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(400));
}

const LOUDNESS_MAY_DIFFER_DECIBELS: f32 = 2.0;
const VOICE_STARTS_WITHIN_SECONDS: f32 = 0.02;

fn voices_of(fighter: FighterName) -> Vec<(Utterance, u8)> {
    Cue::of_warrior(fighter, Weapon::Fists, Floor::Stone)
        .into_iter()
        .filter_map(|cue| if let Cue::Voice(_, utterance) = cue { Some(utterance) } else { None })
        .flat_map(|utterance| (0..utterance.variants()).map(move |variant| (utterance, variant)))
        .collect()
}

/// The loudest tenth of a second of the clip as it is played, weighted like broadcasters do.
fn heard_decibels(clip: &Clip) -> f32 {
    let (mut deep, mut sharp) = (Sieve::default(), Sieve::default());
    // A sieve counts samples at the speed of a tape, and the clip is slower.
    let faster = RATE / clip.samples_per_second as f32;
    deep.tune(60.0 * faster, 0.707);
    sharp.tune(1500.0 * faster, 0.707);
    let squares: Vec<f32> = clip
        .samples
        .iter()
        .map(|sample| {
            let clear = deep.pass(height(*sample) * clip.volume, Band::High);
            (clear + 0.585 * sharp.pass(clear, Band::High)).powi(2)
        })
        .collect();
    let window = (clip.samples_per_second as usize / 10).min(squares.len());
    let loudest = squares.windows(window).step_by(50).map(|moment| moment.iter().sum::<f32>()).fold(0.0, f32::max);
    10.0 * (loudest / window as f32).log10()
}

#[test]
fn every_fighter_and_the_announcer_have_all_their_recordings() {
    for fighter in FighterName::ALL {
        let voices = voices_of(fighter);
        assert_eq!(voices.len(), Utterance::ALL.into_iter().map(|utterance| usize::from(utterance.variants())).sum::<usize>());
        for (utterance, variant) in voices {
            assert!(recorded_voice(fighter, utterance, variant).is_some(), "{fighter:?} has no recorded {utterance:?} {variant}");
        }
    }
    for announcement in Announcement::ALL {
        assert!(announcement_sound(announcement).peak() > 0.1, "{announcement:?} is not recorded");
    }
}

#[test]
fn every_recording_opens_and_never_clips() {
    let names: Vec<&str> = BUNDLED_FILES.iter().filter_map(|(file, _)| file.strip_prefix("sounds/")?.strip_suffix(".ogg")).collect();
    assert!(names.len() > 26 * 14);
    for name in names {
        let tape: Tape = recording(name).unwrap_or_else(|| panic!("{name} does not open"));
        assert!((0.2..1.0).contains(&tape.peak()), "{name} reaches {}", tape.peak());
        assert!((0.1..3.0).contains(&tape.seconds()), "{name} lasts {} s", tape.seconds());
    }
}

#[test]
fn all_voices_are_equally_loud_and_start_at_once() {
    let mut loudness: Vec<(f32, String)> = Vec::new();
    for fighter in FighterName::ALL {
        for (utterance, variant) in voices_of(fighter) {
            let clip = Cue::Voice(fighter, utterance).record(variant);
            loudness.push((heard_decibels(&clip), format!("{fighter:?} {utterance:?} {variant}")));
            let start = clip.samples.iter().position(|sample| height(*sample).abs() > 0.1).expect("a voice") as f32 / clip.samples_per_second as f32;
            assert!(start < VOICE_STARTS_WITHIN_SECONDS, "{fighter:?} {utterance:?} {variant} starts after {start} s");
        }
    }
    loudness.sort_by(|one, other| one.0.total_cmp(&other.0));
    let middle = loudness[loudness.len() / 2].0;
    for (decibels, name) in &loudness {
        assert!((decibels - middle).abs() < LOUDNESS_MAY_DIFFER_DECIBELS, "{name} is {decibels} dB loud, the others {middle}");
    }
}

#[test]
fn no_two_fighters_have_the_same_voice() {
    let files: Vec<&[u8]> = BUNDLED_FILES.iter().filter(|(file, _)| file.starts_with("sounds/voices/")).map(|(_, bytes)| *bytes).collect();
    assert_eq!(files.iter().collect::<HashSet<_>>().len(), files.len());
    for utterance in Utterance::ALL {
        let pictures: Vec<(FighterName, Vec<f32>)> = FighterName::ALL
            .into_iter()
            .flat_map(|fighter| (0..utterance.variants()).map(move |variant| (fighter, picture_of(&voice_sound(fighter, utterance, variant).into_small_clip()))))
            .collect();
        for (one, (fighter, first)) in pictures.iter().enumerate() {
            for (other, second) in pictures.iter().skip(one + 1).filter(|(other, _)| other != fighter) {
                let likeness: f32 = first.iter().zip(second).map(|(first, second)| first * second).sum();
                assert!(likeness < 0.985, "{utterance:?} of {fighter:?} sounds like {other:?}: {likeness}");
            }
        }
    }
}

/// Plays a whole match between two computers through the real listener and the real mixer.
fn record_match(choices: Vec<FighterChoice>, arena_name: &str, seed: u64) -> Vec<Frame> {
    let ambience = Ambience::of_arena(arena_name);
    let mut board = SoundBoard::new(Library::open());
    let warriors = choices.iter().map(|choice| (choice.fighter, choice.weapon)).collect();
    board.library.want(&Preparation { warriors, ambience, is_fighting: true }.cues());
    wait_for(&board.library);
    {
        let mut desk = locked(&board.desk);
        (desk.echo_seconds, desk.echo_volume) = ambience.echo();
    }
    let mut mixer = Mixer::new(board.desk.clone());
    let mut listener = FightListener::default();
    let mut bots: Vec<Bot> = (0..choices.len()).map(|player| Bot::new(player, BotLevel::Hard, seed + player as u64)).collect();
    let mut fight = Match::new(&MatchSetup { choices, seed });
    let mut recording = Vec::new();
    let mut walked = [0.0f32; 4];
    let mut ticks_after_the_end = 0;
    let mut moments: Vec<FightEvent> = Vec::new();
    while ticks_after_the_end < 300 {
        let inputs: Vec<_> = bots.iter_mut().map(|bot| bot.next_input(&fight)).collect();
        moments.clear();
        fight.advance(&inputs, &mut moments);
        let fighters = fight.fighters();
        for fighter in fighters {
            walked[fighter.player] += fighter.velocity.length_um() as f32 / 1e6 / 60.0;
        }
        let downfalls: Vec<_> = fighters
            .iter()
            .filter(|fighter| fighter.is_defeated() && fighter.state == FighterState::Fallen)
            .map(|fighter| Downfall {
                winner: fighters[1 - fighter.player].name,
                victim: fighter.player,
                ends_the_round: true,
                seconds: fighter.state_centiticks as f32 / 6000.0,
            })
            .collect();
        let own = place_of(fighters[0].spot, 0);
        let way = (place_of(fighters[1].spot, 0) - own).normalize_or(Vec3::X);
        let aside = Vec3::new(-way.z, 0.0, way.x);
        board.ear = Ear {
            place: own - way * 2.0 + aside * 3.3 + Vec3::Y * 1.8,
            right: (way + aside * 0.5).normalize(),
        };
        board.clock_seconds += 1.0 / 60.0;
        let scene = Scene {
            fight: &fight,
            moments: &moments,
            downfalls: &downfalls,
            local_player: 0,
            ambience,
            seconds: 1.0 / 60.0,
            feet: std::array::from_fn(|slot| {
                let fighter = fighters.get(slot)?;
                let stride = walked[slot] * std::f32::consts::PI / 0.7;
                Some([0.0, std::f32::consts::PI].map(|half| place_of(fighter.spot, fighter.height_um) + Vec3::Y * (stride + half).sin().max(0.0) * 0.1))
            }),
        };
        listener.hear(&scene, &mut board);
        while recording.len() < (board.clock_seconds * RATE) as usize {
            let mut block = [[0.0; 2]; BLOCK_FRAMES];
            mixer.fill(&mut block);
            recording.extend(block);
        }
        if matches!(fight.phase(), MatchPhase::MatchOver { .. }) {
            ticks_after_the_end += 1;
        }
    }
    recording
}

#[test]
fn a_whole_fight_never_clips_and_never_goes_silent() {
    let choices = vec![FighterChoice::new(FighterName::Leo, Weapon::Sword), FighterChoice::new(FighterName::Vikram, Weapon::Gada)];
    let recording = record_match(choices, "Blood moon temple", 5);
    assert!(recording.len() as f32 > 20.0 * RATE);
    let loudest = recording.iter().flatten().fold(0.0f32, |loudest, sample| loudest.max(sample.abs()));
    assert!((0.3..0.9).contains(&loudest), "{loudest}");
    let quiet_seconds = recording.chunks(SAMPLES_PER_SECOND as usize).filter(|second| second.iter().flatten().all(|sample| sample.abs() < 1e-4)).count();
    assert_eq!(quiet_seconds, 0);
}

fn write_wav(file: &Path, samples_per_second: u32, channels: u16, samples: impl ExactSizeIterator<Item = i16>) {
    let byte_count = samples.len() as u32 * 2;
    let mut wav = Vec::with_capacity(44 + byte_count as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + byte_count).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(channels.to_le_bytes());
    wav.extend(samples_per_second.to_le_bytes());
    wav.extend((samples_per_second * u32::from(channels) * 2).to_le_bytes());
    wav.extend((channels * 2).to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(byte_count.to_le_bytes());
    samples.for_each(|sample| wav.extend(sample.to_le_bytes()));
    std::fs::write(file, wav).expect("the folder can be written");
}

fn write_mix(file: &Path, recording: &[Frame]) {
    let samples: Vec<i16> = recording.iter().flatten().map(|sample| (sample * f32::from(i16::MAX)) as i16).collect();
    write_wav(file, SAMPLES_PER_SECOND, 2, samples.into_iter());
}

fn file_name(cue: Cue, variant: u8) -> String {
    let words: String = format!("{cue:?}").chars().map(|letter| if letter.is_alphanumeric() { letter } else { '_' }).collect();
    format!("{}_{variant}.wav", words.trim_end_matches('_').replace("__", "_"))
}

/// SOUND_FOLDER=/some/folder cargo test --release -p shadow_powers write_all_sounds -- --ignored
#[test]
#[ignore = "writes many files"]
fn write_all_sounds() {
    let folder = PathBuf::from(std::env::var("SOUND_FOLDER").expect("SOUND_FOLDER names a folder"));
    std::fs::create_dir_all(&folder).expect("the folder can be made");
    let mut list = std::fs::File::create(folder.join("list.tsv")).expect("the folder can be written");
    let (mut bytes, mut count) = (0, 0);
    let started = Instant::now();
    let mut slowest: Vec<(f32, String)> = Vec::new();
    for cue in every_cue() {
        for variant in 0..cue.variants() {
            let begun = Instant::now();
            let clip = cue.record(variant);
            slowest.push((begun.elapsed().as_secs_f32() * 1000.0, format!("{cue:?}")));
            bytes += clip.bytes();
            count += 1;
            let level = (clip.volume * decibels(6.0)).min(1.0);
            let samples = clip.samples.iter().map(|sample| (f32::from(*sample) * level) as i16);
            let name = file_name(cue, variant);
            write_wav(&folder.join(&name), clip.samples_per_second, 1, samples);
            writeln!(list, "{name}\t{cue:?}\t{variant}\t{:.3}\t{}\t{:.3}\t{:.1}", clip.seconds(), clip.samples_per_second, clip.volume, cue.level_decibels()).expect("written");
        }
    }
    println!("{count} clips, {bytes} bytes, {:.2} s", started.elapsed().as_secs_f32());
    slowest.sort_by(|one, other| other.0.total_cmp(&one.0));
    slowest.iter().take(8).for_each(|(milliseconds, name)| println!("{milliseconds:.0} ms {name}"));
    for (name, arena, choices, seed) in [
        ("fight_leo_vikram", "Blood moon temple", [(FighterName::Leo, Weapon::Sword), (FighterName::Vikram, Weapon::Gada)], 5),
        ("fight_hana_tusk", "Jungle temple", [(FighterName::Hana, Weapon::Fans), (FighterName::Tusk, Weapon::Halberd)], 11),
        ("fight_rook_naga", "Storm monastery", [(FighterName::Rook, Weapon::Chain), (FighterName::Naga, Weapon::Whip)], 23),
    ] {
        let choices = choices.map(|(fighter, weapon)| FighterChoice::new(fighter, weapon)).to_vec();
        write_mix(&folder.join(format!("{name}.wav")), &record_match(choices, arena, seed));
    }
}

#[test]
#[ignore = "measures time and memory"]
fn measure_start() {
    for (name, warriors, is_fighting) in [
        ("title", Vec::new(), false),
        ("duel", vec![(FighterName::Leo, Weapon::Sword), (FighterName::Raven, Weapon::Sickles)], true),
        ("four", vec![(FighterName::Leo, Weapon::Sword), (FighterName::Raven, Weapon::Sickles), (FighterName::Tusk, Weapon::Halberd), (FighterName::Djinn, Weapon::Whip)], true),
    ] {
        let preparation = Preparation { warriors, ambience: Ambience::Storm, is_fighting };
        let cues = preparation.cues();
        let started = Instant::now();
        let bytes: usize = cues.iter().flat_map(|cue| (0..cue.variants()).map(|variant| cue.record(variant).bytes())).sum();
        println!("{name}: {} cues, {:.2} s on one thread, {:.1} MB", cues.len(), started.elapsed().as_secs_f32(), bytes as f32 / 1e6);
    }
    let board = SoundBoard::new(Library::default());
    let mut mixer = Mixer::new(board.desk.clone());
    let clips: Vec<_> = (0..30).map(|number| std::sync::Arc::new(Cue::Power(PowerKind::Maelstrom, Act::Release).record(number % 2))).collect();
    for clip in clips {
        locked(&board.desk).start(Start {
            clip,
            cue: Cue::BodyHit(HitZone::Body, Pain::Big),
            volume: 1.0,
            side: 0.3,
            clear_to_hertz: 9000.0,
            pace: 1.01,
            wait_seconds: 0.0,
            mouth: None,
            is_close: false,
        });
    }
    let started = Instant::now();
    let mut block = [[0.0; 2]; BLOCK_FRAMES];
    (0..690).for_each(|_| mixer.fill(&mut block));
    println!("one second of mixing takes {:.1} ms", started.elapsed().as_secs_f32() * 1000.0);
}

#[test]
fn every_arena_has_air_of_its_own() {
    let arenas: HashSet<Ambience> = crate::arena::ARENAS.iter().map(|arena| Ambience::of_arena(arena.name)).collect();
    assert_eq!(arenas.len(), crate::arena::ARENAS.len());
    for (name, ambience) in [("Varanasi ghats", Ambience::River), ("Bamboo forest", Ambience::Bamboo), ("Crystal cave", Ambience::Cave)] {
        assert_eq!(Ambience::of_arena(name), ambience);
    }
}

#[test]
fn every_finish_has_a_sound_and_ends_on_the_floor() {
    for winner in FighterName::ALL {
        let stages = stages_of(winner);
        assert!(stages.is_sorted_by(|one, next| one.0 <= next.0), "{winner:?}");
        assert!(stages.iter().any(|(_, stage)| matches!(stage, Stage::Plays(_))) && matches!(stages[stages.len() - 1].1, Stage::Lands(_)), "{winner:?}");
        assert!(stages.iter().skip(1).all(|(_, stage)| !matches!(stage, Stage::Plays(FinishPart::Opening))), "{winner:?}");
    }
}

#[test]
fn every_power_belongs_to_its_fighter() {
    for fighter in FighterName::ALL {
        assert_eq!((owner_of(fighter.power()), owner_of(fighter.super_power())), (fighter, fighter));
    }
    assert!(Ailment::ALL.into_iter().all(|ailment| Cue::always().contains(&Cue::Ailment(ailment))));
}
