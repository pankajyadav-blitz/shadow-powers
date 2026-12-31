use std::fmt;

#[derive(Debug)]
pub enum MotionError {
    MissingBone(String),
    BrokenModel(&'static str),
    BrokenJson(serde_json::Error),
}

impl fmt::Display for MotionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingBone(name) => write!(formatter, "the skeleton has no bone called {name}"),
            Self::BrokenModel(reason) => write!(formatter, "unreadable model: {reason}"),
            Self::BrokenJson(error) => write!(formatter, "unreadable motion or model text: {error}"),
        }
    }
}

impl std::error::Error for MotionError {}

impl From<serde_json::Error> for MotionError {
    fn from(error: serde_json::Error) -> Self {
        Self::BrokenJson(error)
    }
}
