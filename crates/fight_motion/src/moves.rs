use std::collections::HashMap;

use fight_core::{FighterName, StrikeSpec};
use fight_core::move_timings as timings;
use glam::Vec3;
use serde::Deserialize;

use crate::error::MotionError;
use crate::personality::{Personality, personalities_from_json};
use crate::joints::{JOINT_COUNT, JOINT_NAMES, Pose, Side};

pub const CLIP_FRAMES_PER_SECOND: f32 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clip {
    Guard,
    Jab,
    Cross,
    Hook,
    HeavyPunch,
    LowKick,
    FrontKick,
    Roundhouse,
    Chop,
    Swing,
    BackSwing,
    RisingSlash,
    GetUp,
    GetUpFromFront,
    Run,
    DiveRoll,
    BackFlip,
    SideFlip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrikingLimb {
    Hand(Side),
    Foot(Side),
}

impl Clip {
    const ALL: [Self; 18] = [
        Self::Guard, Self::Jab, Self::Cross, Self::Hook, Self::HeavyPunch, Self::LowKick, Self::FrontKick,
        Self::Roundhouse, Self::Chop, Self::Swing, Self::BackSwing, Self::RisingSlash, Self::GetUp,
        Self::GetUpFromFront, Self::Run, Self::DiveRoll, Self::BackFlip, Self::SideFlip,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Guard => "guard",
            Self::Jab => "jab",
            Self::Cross => "cross",
            Self::Hook => "hook",
            Self::HeavyPunch => "heavyPunch",
            Self::LowKick => "lowKick",
            Self::FrontKick => "frontKick",
            Self::Roundhouse => "roundhouse",
            Self::Chop => "chop",
            Self::Swing => "swing",
            Self::BackSwing => "backSwing",
            Self::RisingSlash => "risingSlash",
            Self::GetUp => "getUp",
            Self::GetUpFromFront => "getUpFromFront",
            Self::Run => "run",
            Self::DiveRoll => "diveRoll",
            Self::BackFlip => "backFlip",
            Self::SideFlip => "sideFlip",
        }
    }

    pub fn of_strike(spec: &StrikeSpec) -> Self {
        [
            (&timings::JAB, Self::Jab),
            (&timings::CROSS, Self::Cross),
            (&timings::HOOK, Self::Hook),
            (&timings::HEAVY_PUNCH, Self::HeavyPunch),
            (&timings::LOW_KICK, Self::LowKick),
            (&timings::FRONT_KICK, Self::FrontKick),
            (&timings::ROUNDHOUSE, Self::Roundhouse),
            (&timings::SWING, Self::Swing),
            (&timings::BACK_SWING, Self::BackSwing),
            (&timings::RISING_SLASH, Self::RisingSlash),
        ]
        .into_iter()
        .find_map(|(timing, clip)| std::ptr::eq(timing, spec.timing).then_some(clip))
        .unwrap_or(Self::Chop)
    }

    pub fn striking_limb(self) -> StrikingLimb {
        match self {
            Self::Cross | Self::Hook => StrikingLimb::Hand(Side::Left),
            Self::LowKick | Self::FrontKick | Self::Roundhouse => StrikingLimb::Foot(Side::Left),
            _ => StrikingLimb::Hand(Side::Right),
        }
    }
}

#[derive(Deserialize)]
struct MoveFile {
    joints: Vec<String>,
    moves: HashMap<String, RecordedMove>,
}

#[derive(Deserialize)]
struct RecordedMove {
    poses: Vec<Vec<f32>>,
    #[serde(default)]
    impact: f32,
    #[serde(default, rename = "plantedShare")]
    planted_share: f32,
    #[serde(default)]
    stride: f32,
}

struct ClipMotion {
    poses: Vec<Pose>,
    impact_seconds: f32,
}

// How the recorded runner ran.
#[derive(Clone, Copy)]
pub struct RunCycle {
    pub planted_share: f32,
    pub stride: f32,
}

pub struct MoveLibrary {
    clips: Vec<ClipMotion>,
    pub(crate) run: RunCycle,
    personalities: Vec<Personality>,
}

impl MoveLibrary {
    pub fn from_json(moves_json: &str, personalities_json: &str) -> Result<Self, MotionError> {
        let MoveFile { joints, mut moves } = serde_json::from_str(moves_json)?;
        let mut offsets = [0; JOINT_COUNT];
        for (offset, name) in offsets.iter_mut().zip(JOINT_NAMES) {
            let index = joints.iter().position(|joint| joint == name);
            *offset = index.ok_or_else(|| MotionError::MissingBone(name.to_owned()))? * 3;
        }
        let run = moves
            .get(Clip::Run.name())
            .map(|recorded| RunCycle { planted_share: recorded.planted_share, stride: recorded.stride })
            .filter(|run| run.stride > 0.0 && (0.1..0.9).contains(&run.planted_share))
            .ok_or(MotionError::BrokenModel("the run has no stride"))?;
        let clips = Clip::ALL
            .iter()
            .map(|clip| {
                let recorded = moves.remove(clip.name()).ok_or(MotionError::BrokenModel("a move is missing"))?;
                if recorded.poses.is_empty() || recorded.poses.iter().any(|pose| pose.len() < joints.len() * 3) {
                    return Err(MotionError::BrokenModel("a move has incomplete poses"));
                }
                Ok(ClipMotion {
                    poses: recorded
                        .poses
                        .iter()
                        .map(|numbers| Pose(offsets.map(|offset| Vec3::from_slice(&numbers[offset..]))))
                        .collect(),
                    impact_seconds: recorded.impact / CLIP_FRAMES_PER_SECOND,
                })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { clips, run, personalities: personalities_from_json(personalities_json)? })
    }

    pub(crate) fn personality(&self, fighter: FighterName) -> &Personality {
        &self.personalities[fighter as usize]
    }

    pub(crate) fn duration_seconds(&self, clip: Clip) -> f32 {
        (self.clips[clip as usize].poses.len() - 1) as f32 / CLIP_FRAMES_PER_SECOND
    }

    pub(crate) fn impact_seconds(&self, clip: Clip) -> f32 {
        self.clips[clip as usize].impact_seconds
    }

    pub(crate) fn sample(&self, clip: Clip, seconds: f32) -> Pose {
        let poses = &self.clips[clip as usize].poses;
        let last = poses.len() - 1;
        let frame = (seconds * CLIP_FRAMES_PER_SECOND).clamp(0.0, last as f32);
        let from = frame as usize;
        blended(&poses[from], &poses[(from + 1).min(last)], frame - from as f32)
    }

    pub(crate) fn sample_looping(&self, clip: Clip, seconds: f32) -> Pose {
        let poses = &self.clips[clip as usize].poses;
        let frame = (seconds * CLIP_FRAMES_PER_SECOND).rem_euclid(poses.len() as f32);
        let from = (frame as usize).min(poses.len() - 1);
        blended(&poses[from], &poses[(from + 1) % poses.len()], frame - from as f32)
    }
}

fn blended(from: &Pose, to: &Pose, share: f32) -> Pose {
    let mut pose = *from;
    pose.blend_toward(to, share);
    pose
}
