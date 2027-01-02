use serde_json::Value;
use std::io::Read;
use std::time::Duration;

const NEWEST_RELEASE: &str = "https://api.github.com/repos/pankajyadav-blitz/rise-of-fighters/releases/latest";
const ANSWERED_WITHIN: Duration = Duration::from_secs(6);
const ANSWER_BYTES_MAXIMUM: u64 = 400_000;
const VERSION_LENGTH_MAXIMUM: usize = 20;

/// One question to GitHub. It says nothing about the player, and without the internet there is simply no answer.
pub fn newest_released_version() -> Option<String> {
    let question = crate::notice_board::agent().get(NEWEST_RELEASE);
    let answer = question.config().timeout_global(Some(ANSWERED_WITHIN)).build().header("User-Agent", "game-update-check").header("Accept", "application/vnd.github+json").call().ok()?;
    let mut text = String::new();
    answer.into_body().into_reader().take(ANSWER_BYTES_MAXIMUM).read_to_string(&mut text).ok()?;
    version_in(&text)
}

fn version_in(answer: &str) -> Option<String> {
    let release: Value = serde_json::from_str(answer).ok()?;
    let version = release["tag_name"].as_str()?.trim().trim_start_matches('v');
    (!version.is_empty() && version.len() <= VERSION_LENGTH_MAXIMUM).then(|| version.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_the_tag_of_the_release() {
        assert_eq!(version_in(r#"{"tag_name": "v5.1.0", "name": "Five"}"#), Some("5.1.0".into()));
        for answer in ["", "<html>", "{}", r#"{"tag_name": 5}"#, r#"{"tag_name": ""}"#, r#"{"message": "API rate limit exceeded"}"#] {
            assert_eq!(version_in(answer), None, "{answer}");
        }
    }
}
