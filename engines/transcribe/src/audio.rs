//! Reads the recordings the app writes: 16 kHz mono 16-bit WAV with a plain 44-byte header.
//! A live recording is read while it grows, so its sizes are not trusted.

use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::Path;

use crate::protocol::Code;

pub const RATE: usize = 16_000;
const HEADER_BYTES: usize = 44;
const SAMPLE_BYTES: usize = 2;

/// Loudness is measured this often, and the loudest moment this many steps around counts.
const LEVEL_STEP: usize = RATE / 10;
const LEVEL_REACH: usize = 5;
/// The level speech usually has; quieter moments are raised towards it, up to `MAX_GAIN`.
const SPEECH_LEVEL: f32 = 0.07;
const MAX_GAIN: f32 = 32.0;
const MEASURED: usize = 60 * RATE;

pub struct Audio {
  file: File,
  /// Samples in the file when it was opened.
  total: usize,
  read: usize,
  /// Half a sample, when a growing file ended between its two bytes.
  rest: Option<u8>,
  /// One for each step, once the recording was measured.
  gains: Vec<f32>,
}

fn gains(levels: &[f32]) -> Vec<f32> {
  let around = |i: usize| &levels[i.saturating_sub(LEVEL_REACH)..levels.len().min(i + LEVEL_REACH + 1)];
  let loudest = |i: usize| around(i).iter().copied().fold(1e-6, f32::max);
  (0..levels.len()).map(|i| (SPEECH_LEVEL / loudest(i)).clamp(1.0, MAX_GAIN)).collect()
}

impl Audio {
  pub fn open(path: &Path) -> Result<Self, Code> {
    let mut file = File::open(path).map_err(|_| Code::Audio)?;
    let mut header = [0u8; HEADER_BYTES];
    file.read_exact(&mut header).map_err(|_| Code::Audio)?;
    let mono_16_bit = header[20..24] == [1, 0, 1, 0] && header[34..36] == [16, 0];
    let rate = u32::from_le_bytes([header[24], header[25], header[26], header[27]]);
    if header[..4] != *b"RIFF" || header[36..40] != *b"data" || !mono_16_bit || rate as usize != RATE {
      return Err(Code::Audio);
    }
    let bytes = file.metadata().map_err(|_| Code::Audio)?.len() as usize;
    Ok(Self { file, total: bytes.saturating_sub(HEADER_BYTES) / SAMPLE_BYTES, read: 0, rest: None, gains: Vec::new() })
  }

  /// Evens out the loudness of a finished recording, so a distant speaker is heard as well as a
  /// near one.
  pub fn level(mut self) -> Result<Self, Code> {
    let mut levels = Vec::with_capacity(self.total / LEVEL_STEP + 1);
    loop {
      let samples = self.next(MEASURED)?;
      if samples.is_empty() {
        break;
      }
      levels.extend(samples.chunks(LEVEL_STEP).map(|step| (step.iter().map(|x| x * x).sum::<f32>() / step.len() as f32).sqrt()));
    }
    self.rewind()?;
    self.gains = gains(&levels);
    Ok(self)
  }

  /// A part of a finished recording. Reading goes on from its end.
  pub fn part(&mut self, from: usize, to: usize) -> Result<Vec<f32>, Code> {
    self.file.seek(SeekFrom::Start((HEADER_BYTES + from * SAMPLE_BYTES) as u64)).map_err(|_| Code::Audio)?;
    (self.read, self.rest) = (from, None);
    self.next(to.saturating_sub(from))
  }

  /// Gains belong to the middle of their step; in between they move evenly.
  fn gain(&self, sample: usize) -> f32 {
    let Some(last) = self.gains.len().checked_sub(1) else { return 1.0 };
    let place = (sample as f64 / LEVEL_STEP as f64 - 0.5).max(0.0);
    let index = (place as usize).min(last);
    let (from, to) = (self.gains[index], self.gains[(index + 1).min(last)]);
    from + (to - from) * (place - index as f64).min(1.0) as f32
  }

  pub fn total(&self) -> usize {
    self.total
  }

  /// Samples read since the start.
  pub fn position(&self) -> usize {
    self.read
  }

  pub fn rewind(&mut self) -> Result<(), Code> {
    self.file.seek(SeekFrom::Start(HEADER_BYTES as u64)).map_err(|_| Code::Audio)?;
    (self.read, self.rest) = (0, None);
    Ok(())
  }

  /// Up to `samples` more, fewer at the end of the file, none when there are no more for now.
  pub fn next(&mut self, samples: usize) -> Result<Vec<f32>, Code> {
    let mut bytes = Vec::with_capacity(samples * SAMPLE_BYTES + 1);
    bytes.extend(self.rest.take());
    let wanted = (samples * SAMPLE_BYTES - bytes.len()) as u64;
    match (&mut self.file).take(wanted).read_to_end(&mut bytes) {
      Ok(_) => {}
      Err(error) if error.kind() == ErrorKind::Interrupted => {}
      Err(_) => return Err(Code::Audio),
    }
    if bytes.len() % SAMPLE_BYTES == 1 {
      self.rest = bytes.pop();
    }
    let start = self.read;
    self.read += bytes.len() / SAMPLE_BYTES;
    let samples = bytes.as_chunks::<SAMPLE_BYTES>().0.iter().map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32_768.0);
    Ok(samples.enumerate().map(|(i, sample)| (sample * self.gain(start + i)).clamp(-1.0, 1.0)).collect())
  }
}

#[cfg(test)]
mod tests {
  use std::io::Write;

  use super::*;

  fn header(rate: u32, channels: u8) -> Vec<u8> {
    let mut out = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0".to_vec();
    out.extend([channels, 0]);
    out.extend(rate.to_le_bytes());
    out.extend([0, 0, 0, 0, 2, 0, 16, 0]);
    out.extend(b"data\0\0\0\0");
    out
  }

  #[test]
  fn raises_quiet_moments_only() {
    let path = std::env::temp_dir().join(format!("voxmelody-level-{}.wav", std::process::id()));
    let mut bytes = header(16_000, 1);
    // Two seconds loud, two very quiet, two of near silence.
    for level in [8_000i16, 80, 1] {
      bytes.extend((0..2 * RATE).flat_map(|i| (if i % 2 == 0 { level } else { -level }).to_le_bytes()));
    }
    std::fs::write(&path, &bytes).unwrap();
    let samples = Audio::open(&path).unwrap().level().unwrap().next(6 * RATE).unwrap();
    let peak = |second: usize| samples[second * RATE..(second + 1) * RATE].iter().copied().fold(0.0, f32::max);
    assert_eq!(samples.len(), 6 * RATE);
    assert!((peak(0) - 8_000.0 / 32_768.0).abs() < 1e-3);
    assert!((peak(3) - SPEECH_LEVEL).abs() < 1e-3);
    // The gain has a limit, so silence stays quiet.
    assert!(peak(5) < 0.002);
    let part = Audio::open(&path).unwrap().level().unwrap().part(3 * RATE, 4 * RATE).unwrap();
    assert_eq!(part, samples[3 * RATE..4 * RATE]);
    std::fs::remove_file(path).unwrap();
  }

  #[test]
  fn follows_a_growing_file() {
    let path = std::env::temp_dir().join(format!("voxmelody-audio-{}.wav", std::process::id()));
    std::fs::write(&path, header(16_000, 1)).unwrap();
    let mut audio = Audio::open(&path).unwrap();
    assert!(audio.next(100).unwrap().is_empty());
    let mut grow = File::options().append(true).open(&path).unwrap();
    // One and a half samples, then the rest.
    grow.write_all(&[0, 0x40, 0]).unwrap();
    assert_eq!(audio.next(100).unwrap(), [0.5]);
    grow.write_all(&[0xc0]).unwrap();
    assert_eq!(audio.next(100).unwrap(), [-0.5]);
    audio.rewind().unwrap();
    assert_eq!(audio.next(1).unwrap(), [0.5]);
    assert_eq!(audio.next(5).unwrap(), [-0.5]);
    for (rate, channels) in [(44_100, 1), (16_000, 2)] {
      std::fs::write(&path, header(rate, channels)).unwrap();
      assert!(Audio::open(&path).is_err());
    }
    std::fs::remove_file(path).unwrap();
  }
}
