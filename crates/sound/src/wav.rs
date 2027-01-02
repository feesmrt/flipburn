//! Writing sounds as WAV files, to listen to them without the game. Not for the sound thread.

use crate::SAMPLE_RATE;
use std::io::{self, Write};

/// Writes a stereo WAV file with 16 bits per sample.
pub fn write(mut out: impl Write, samples: &[[f32; 2]]) -> io::Result<()> {
    let data = u32::try_from(samples.len() * 4)
        .ok()
        .filter(|d| *d <= u32::MAX - 36)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "too long for a WAV file"))?;
    out.write_all(b"RIFF")?;
    out.write_all(&(36 + data).to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?;
    out.write_all(&16_u32.to_le_bytes())?;
    // Uncompressed, two channels.
    out.write_all(&1_u16.to_le_bytes())?;
    out.write_all(&2_u16.to_le_bytes())?;
    out.write_all(&SAMPLE_RATE.to_le_bytes())?;
    out.write_all(&(SAMPLE_RATE * 4).to_le_bytes())?;
    out.write_all(&4_u16.to_le_bytes())?;
    out.write_all(&16_u16.to_le_bytes())?;
    out.write_all(b"data")?;
    out.write_all(&data.to_le_bytes())?;
    for x in samples.iter().flatten() {
        let value = (x.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.write_all(&value.to_le_bytes())?;
    }
    out.flush()
}
