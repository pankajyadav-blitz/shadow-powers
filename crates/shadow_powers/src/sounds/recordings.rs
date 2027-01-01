//! Real people and real blows: small recordings inside the program, opened by the library's own threads when a fight needs them.

use super::tape::Tape;
use crate::bundled_assets::find_bundled_bytes;
use bevy::log::warn;
use lewton::VorbisError;
use lewton::inside_ogg::OggStreamReader;
use std::io::Cursor;

pub fn recording(name: &str) -> Option<Tape> {
    let bytes = find_bundled_bytes(&format!("sounds/{name}.ogg"))?;
    match open_recording(bytes) {
        Ok(tape) => Some(tape),
        Err(error) => {
            warn!("the recording {name} cannot be opened: {error}");
            None
        }
    }
}

fn open_recording(bytes: &[u8]) -> Result<Tape, VorbisError> {
    let mut reader = OggStreamReader::new(Cursor::new(bytes))?;
    let mut samples = Vec::new();
    while let Some(channels) = reader.read_dec_packet_generic::<Vec<Vec<f32>>>()? {
        samples.extend(channels.into_iter().next().unwrap_or_default());
    }
    Ok(Tape::of_recording(&samples, reader.ident_hdr.audio_sample_rate))
}

/// A real blow over a made one; its loudest moment reaches this share of the made one's.
pub fn lay_over(tape: &mut Tape, name: &str, share: f32) {
    if let Some(blow) = recording(name) {
        let volume = share * tape.peak() / blow.peak().max(1e-6);
        tape.mix(&blow, 0.0, volume);
    }
}
