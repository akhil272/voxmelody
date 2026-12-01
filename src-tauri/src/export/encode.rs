//! WAV, FLAC and MP3 files from joined audio, at a loudness that suits where they go.

use std::path::Path;

use flacenc::component::BitRepr;
use flacenc::error::Verify;
use mp3lame_encoder::{Bitrate, Builder, FlushNoGap, Id3Tag, InterleavedPcm, Mode, Quality};
use serde::{Deserialize, Serialize};

use super::error::ExportError;
use crate::audio::limiter::{self, CEILING, Level, Target};
use crate::audio::{CHANNELS, from_db, resample};

/// MP3 takes no higher sample rate.
const MP3_HIGHEST_RATE: u32 = 48_000;
const BITS: usize = 16;
/// LAME asks for at least this much room when it flushes.
const FLUSH_BYTES: usize = 7_200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
  Wav,
  Mp3,
  Flac,
  /// An audiobook with chapter marks, written by `m4b`.
  M4b,
}

impl Format {
  pub fn extension(self) -> &'static str {
    match self {
      Self::Wav => "wav",
      Self::Mp3 => "mp3",
      Self::Flac => "flac",
      Self::M4b => "m4b",
    }
  }

  /// How a version names the export.
  pub fn label(self) -> &'static str {
    match self {
      Self::Wav => "WAV",
      Self::Mp3 => "MP3",
      Self::Flac => "FLAC",
      Self::M4b => "M4B",
    }
  }
}

/// Where the audio goes, which sets its loudness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Loudness {
  /// −16 LUFS: speech and podcasts.
  Standard,
  /// −14 LUFS, as video platforms play it.
  Video,
  /// Prepared for audiobook platforms: −20 dB RMS, peaks below −3 dB.
  Audiobook,
}

impl Loudness {
  pub fn target(self) -> Target {
    match self {
      Self::Standard => Target { level: Level::Lufs(-16.0), ceiling: CEILING },
      Self::Video => Target { level: Level::Lufs(-14.0), ceiling: CEILING },
      // The middle of the −18 to −23 dB range, under a −3.5 dB ceiling for a margin below −3.
      Self::Audiobook => Target { level: Level::Rms(-20.0), ceiling: from_db(-3.5) },
    }
  }
}

fn bitrate(kbps: u32) -> Bitrate {
  match kbps {
    0..=128 => Bitrate::Kbps128,
    129..=192 => Bitrate::Kbps192,
    193..=256 => Bitrate::Kbps256,
    _ => Bitrate::Kbps320,
  }
}

fn to_i16(sample: f32) -> i16 {
  (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16
}

/// Mono speech as stereo at the target loudness. Both channels carry the same sound, so the
/// file measures at the preset in any meter.
pub fn prepare(mono: &[f32], rate: u32, loudness: Loudness) -> Vec<f32> {
  let mut stereo: Vec<f32> = mono.iter().flat_map(|sample| [*sample; CHANNELS]).collect();
  limiter::normalise_to(&mut stereo, rate, loudness.target());
  stereo
}

fn flac(stereo: &[f32], rate: u32) -> Result<Vec<u8>, ExportError> {
  let samples: Vec<i32> = stereo.iter().map(|sample| i32::from(to_i16(*sample))).collect();
  let config = flacenc::config::Encoder::default().into_verified().map_err(|_| ExportError::Output)?;
  let source = flacenc::source::MemSource::from_samples(&samples, CHANNELS, BITS, rate as usize);
  let stream =
    flacenc::encode_with_fixed_block_size(&config, source, config.block_size).map_err(|_| ExportError::Output)?;
  let mut sink = flacenc::bitsink::ByteSink::new();
  stream.write(&mut sink).map_err(|_| ExportError::Output)?;
  Ok(sink.as_slice().to_vec())
}

fn mp3(stereo: Vec<f32>, rate: u32, kbps: u32, title: &str) -> Result<Vec<u8>, ExportError> {
  let (stereo, rate) =
    if rate > MP3_HIGHEST_RATE { (resample::convert(stereo, rate, MP3_HIGHEST_RATE), MP3_HIGHEST_RATE) } else { (stereo, rate) };
  let fail = |_| ExportError::Output;
  let mut builder = Builder::new().ok_or(ExportError::Output)?;
  builder.set_num_channels(CHANNELS as u8).map_err(fail)?;
  builder.set_sample_rate(rate).map_err(fail)?;
  builder.set_brate(bitrate(kbps)).map_err(fail)?;
  builder.set_mode(Mode::JointStereo).map_err(fail)?;
  builder.set_quality(Quality::Good).map_err(fail)?;
  let title: String = title.chars().take(250).collect();
  let tag = Id3Tag { title: title.as_bytes(), artist: &[], album: &[], album_art: &[], year: &[], comment: &[] };
  builder.set_id3_tag(tag).map_err(|_| ExportError::Output)?;
  let mut encoder = builder.build().map_err(fail)?;
  let mut out = Vec::with_capacity(mp3lame_encoder::max_required_buffer_size(stereo.len() / CHANNELS));
  encoder.encode_to_vec(InterleavedPcm(stereo.as_slice()), &mut out).map_err(|_| ExportError::Output)?;
  out.reserve(FLUSH_BYTES);
  encoder.flush_to_vec::<FlushNoGap>(&mut out).map_err(|_| ExportError::Output)?;
  Ok(out)
}

/// Writes prepared stereo audio in the chosen format.
pub fn write(path: &Path, stereo: Vec<f32>, rate: u32, format: Format, kbps: u32, title: &str) -> Result<(), ExportError> {
  match format {
    Format::Wav => crate::audio::wav::write(path, &stereo, rate)?,
    Format::Flac => std::fs::write(path, flac(&stereo, rate)?)?,
    Format::Mp3 => std::fs::write(path, mp3(stereo, rate, kbps, title)?)?,
    // A book is written chapter by chapter, never from one buffer.
    Format::M4b => return Err(ExportError::Request),
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::audio::loudness;

  fn speech(seconds: f32, rate: u32) -> Vec<f32> {
    // A tone that comes and goes, like words.
    (0..crate::audio::frames(seconds, rate))
      .map(|index| {
        let time = index as f32 / rate as f32;
        let envelope = if (time * 3.0).fract() < 0.6 { 0.2 } else { 0.0 };
        envelope * (time * 220.0 * std::f32::consts::TAU).sin()
      })
      .collect()
  }

  #[test]
  fn prepares_each_loudness() {
    let rate = 24_000;
    let mono = speech(6.0, rate);
    for (preset, expected) in [(Loudness::Standard, -16.0), (Loudness::Video, -14.0)] {
      let stereo = prepare(&mono, rate, preset);
      let measured = loudness::measure(&stereo, rate).unwrap();
      assert!((measured - expected).abs() < 0.5, "{preset:?} {measured}");
      assert!(crate::audio::peak(&stereo) <= CEILING);
    }
    let stereo = prepare(&mono, rate, Loudness::Audiobook);
    let rms = loudness::rms_frames(stereo.as_chunks::<CHANNELS>().0.iter().copied(), stereo.len() / CHANNELS).unwrap();
    assert!((-23.0..=-18.0).contains(&rms), "{rms}");
    assert!(crate::audio::peak(&stereo) <= from_db(-3.0));
  }

  #[test]
  fn writes_every_format() {
    let dir = tempfile::tempdir().unwrap();
    for (rate, format) in [(24_000, Format::Wav), (44_100, Format::Flac), (24_000, Format::Mp3), (96_000, Format::Mp3)] {
      let stereo = prepare(&speech(2.0, rate), rate, Loudness::Standard);
      let path = dir.path().join(format!("{rate}.{}", format.extension()));
      write(&path, stereo, rate, format, 192, "Chapter one").unwrap();
      let bytes = std::fs::read(&path).unwrap();
      let start: &[u8] = match format {
        Format::Wav => b"RIFF",
        Format::Flac => b"fLaC",
        Format::Mp3 => b"ID3",
        Format::M4b => unreachable!(),
      };
      assert!(bytes.starts_with(start), "{format:?}");
      assert!(bytes.len() > 4_000, "{format:?} {}", bytes.len());
    }
  }

  /// Uses the system's AAC encoder, which Windows has; other systems are checked by hand.
  #[cfg(windows)]
  #[test]
  fn writes_an_m4b_with_chapters() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("book.m4b");
    let mut writer = super::super::m4b::Writer::create(&path, 128).unwrap();
    let mut chapters = Vec::new();
    for name in ["One", "Two"] {
      chapters.push((writer.position_ms(), name.to_string()));
      let stereo = prepare(&speech(2.0, 44_100), 44_100, Loudness::Audiobook);
      writer.append(&stereo).unwrap();
    }
    assert_eq!(chapters[1].0, 2_000);
    writer.finish(&chapters, "Book").unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(&bytes[4..12], b"ftypM4B ");
    assert!(bytes.windows(4).any(|window| window == b"chpl"));
    assert!(bytes.len() > 20_000, "{}", bytes.len());
  }
}
