//! Preparing files for audiobook platforms when the person chooses Fix: 44.1 kHz, and room tone
//! at the start and end of each file and under the silent gaps, never digital silence (Phase 20).

use crate::audio::{CHANNELS, from_db, resample};

/// Platforms take 44.1 kHz audiobooks.
pub const RATE: u32 = 44_100;
/// Room tone at the start of each file, within the 0.5 to 1 s platforms ask for.
const HEAD_SECONDS: f32 = 0.75;
/// Room tone at the end, within 1 to 5 s.
const TAIL_SECONDS: f32 = 2.0;
/// Below this the voice is not speaking.
const QUIET: f32 = 0.003;
/// Samples this small are digital silence, which room tone replaces.
const DIGITAL: f32 = 1.0e-4;
/// Room tone sits between these levels: audible to no one, but never digital silence, and below
/// the −60 dB noise floor platforms allow.
const QUIETEST_DB: f32 = -78.0;
const LOUDEST_DB: f32 = -64.0;
/// When the voice model leaves no noise of its own, the tone is this level.
const DEFAULT_DB: f32 = -72.0;
const WINDOW_SECONDS: f32 = 0.02;

/// The level of the model's own silence: the middle of the quiet windows that are not digital
/// silence, so room tone sounds like the same room.
fn own_silence_db(mono: &[f32], rate: u32) -> f32 {
  let window = crate::audio::frames(WINDOW_SECONDS, rate).max(1);
  let mut levels: Vec<f32> = mono
    .chunks(window)
    .filter_map(|chunk| {
      let rms = (chunk.iter().map(|sample| sample * sample).sum::<f32>() / chunk.len() as f32).sqrt();
      (rms > DIGITAL && rms < QUIET).then(|| 20.0 * rms.log10())
    })
    .collect();
  if levels.is_empty() {
    return DEFAULT_DB;
  }
  levels.sort_by(f32::total_cmp);
  levels[levels.len() / 2].clamp(QUIETEST_DB, LOUDEST_DB)
}

/// Soft noise at a level, the same every time for the same length.
struct Tone {
  state: u32,
  last: f32,
  gain: f32,
}

impl Tone {
  fn new(db: f32) -> Self {
    // Uniform noise has an RMS of 1/√3; a gentle low-pass takes off about half again.
    Self { state: 0x1234_5678, last: 0.0, gain: from_db(db) * 3f32.sqrt() * 1.6 }
  }

  fn next(&mut self) -> f32 {
    self.state = self.state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    let white = (self.state >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0;
    self.last += 0.5 * (white - self.last);
    self.last * self.gain
  }
}

/// How much later the speech starts once room tone is added.
pub fn head_ms() -> u64 {
  (HEAD_SECONDS * 1000.0) as u64
}

/// Stereo at 44.1 kHz with room tone: the silence before and after the speech set to the
/// lengths platforms ask for, and digital silence between sentences filled.
pub fn prepare(stereo: Vec<f32>, rate: u32) -> Vec<f32> {
  let stereo = resample::convert(stereo, rate, RATE);
  let mono: Vec<f32> = stereo.iter().step_by(CHANNELS).copied().collect();
  let mut tone = Tone::new(own_silence_db(&mono, RATE));
  let first = mono.iter().position(|sample| sample.abs() > QUIET).unwrap_or(0);
  let last = mono.iter().rposition(|sample| sample.abs() > QUIET).map_or(mono.len(), |index| index + 1);
  let head = crate::audio::frames(HEAD_SECONDS, RATE);
  let tail = crate::audio::frames(TAIL_SECONDS, RATE);
  let mut out = Vec::with_capacity((head + last.saturating_sub(first) + tail) * CHANNELS);
  for _ in 0..head {
    let sample = tone.next();
    out.extend([sample; CHANNELS]);
  }
  for sample in &mono[first..last.max(first)] {
    let sample = if sample.abs() < DIGITAL { tone.next() } else { *sample };
    out.extend([sample; CHANNELS]);
  }
  for _ in 0..tail {
    let sample = tone.next();
    out.extend([sample; CHANNELS]);
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn sets_edges_and_fills_silence_with_quiet_tone() {
    let rate = 24_000;
    let mut mono = vec![0.0f32; rate as usize * 3];
    for (index, sample) in mono.iter_mut().enumerate().skip(rate as usize).take(rate as usize / 2) {
      *sample = 0.3 * (index as f32 * 0.05).sin();
    }
    for (index, sample) in mono.iter_mut().enumerate().skip(rate as usize * 2).take(rate as usize / 4) {
      *sample = 0.3 * (index as f32 * 0.05).sin();
    }
    let stereo: Vec<f32> = mono.iter().flat_map(|sample| [*sample; CHANNELS]).collect();
    let out = prepare(stereo, rate);
    let left: Vec<f32> = out.iter().step_by(CHANNELS).copied().collect();
    let first = left.iter().position(|sample| sample.abs() > QUIET).unwrap() as f32 / RATE as f32;
    let last = left.iter().rposition(|sample| sample.abs() > QUIET).unwrap() as f32 / RATE as f32;
    let end = left.len() as f32 / RATE as f32;
    assert!((first - HEAD_SECONDS).abs() < 0.02, "{first}");
    assert!((end - last - TAIL_SECONDS).abs() < 0.02, "{}", end - last);
    // No digital silence anywhere, and the tone stays below −60 dB.
    let head = &left[..crate::audio::frames(0.5, RATE)];
    let rms = (head.iter().map(|sample| sample * sample).sum::<f32>() / head.len() as f32).sqrt();
    assert!(rms > 0.0 && 20.0 * rms.log10() < -60.0, "{}", 20.0 * rms.log10());
    assert!(left.windows(200).all(|window| window.iter().any(|sample| sample.abs() >= DIGITAL / 10.0)));
  }
}
