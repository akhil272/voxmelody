use std::io::{BufWriter, Error, ErrorKind, Seek, SeekFrom, Write};
use std::path::Path;

use super::CHANNELS;

const HEADER_BYTES: u32 = 36;
const SAMPLE_BYTES: u32 = 2;
const RATES: std::ops::RangeInclusive<u32> = 8_000..=192_000;

/// Writes interleaved stereo as 16-bit PCM.
pub fn write(path: &Path, samples: &[f32], rate: u32) -> std::io::Result<()> {
  write_to(BufWriter::new(std::fs::File::create(path)?), samples, rate, CHANNELS as u16)
}

pub fn write_mono(path: &Path, samples: &[f32], rate: u32) -> std::io::Result<()> {
  write_to(BufWriter::new(std::fs::File::create(path)?), samples, rate, 1)
}

/// A 16-bit PCM header for `data_bytes` of audio.
#[cfg_attr(windows, allow(dead_code))]
pub fn header(data_bytes: u32, rate: u32, channels: u16) -> Vec<u8> {
  let mut out = Vec::with_capacity(44);
  let frame_bytes = u32::from(channels) * SAMPLE_BYTES;
  out.extend(b"RIFF");
  out.extend((HEADER_BYTES + data_bytes).to_le_bytes());
  out.extend(b"WAVEfmt ");
  out.extend(16u32.to_le_bytes());
  out.extend(1u16.to_le_bytes());
  out.extend(channels.to_le_bytes());
  out.extend(rate.to_le_bytes());
  out.extend((rate * frame_bytes).to_le_bytes());
  out.extend((frame_bytes as u16).to_le_bytes());
  out.extend((SAMPLE_BYTES as u16 * 8).to_le_bytes());
  out.extend(b"data");
  out.extend(data_bytes.to_le_bytes());
  out
}

/// A mono 16-bit file written a piece at a time, so a long book never sits in memory whole.
pub struct MonoWriter {
  file: BufWriter<std::fs::File>,
  frames: u64,
}

impl MonoWriter {
  pub fn create(path: &Path, rate: u32) -> std::io::Result<Self> {
    let mut file = BufWriter::new(std::fs::File::create(path)?);
    // Sizes are written once the length is known.
    write_to(&mut file, &[], rate, 1)?;
    Ok(Self { file, frames: 0 })
  }

  pub fn append(&mut self, samples: &[f32]) -> std::io::Result<()> {
    for sample in samples {
      self.file.write_all(&((sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16).to_le_bytes())?;
    }
    self.frames += samples.len() as u64;
    Ok(())
  }

  pub fn silence(&mut self, frames: usize) -> std::io::Result<()> {
    self.file.write_all(&vec![0u8; frames * SAMPLE_BYTES as usize])?;
    self.frames += frames as u64;
    Ok(())
  }

  /// Frames written so far.
  pub fn frames(&self) -> u64 {
    self.frames
  }

  /// Copies the audio of a mono 16-bit file this writer made, at the same rate, as it is.
  pub fn append_file(&mut self, path: &Path) -> std::io::Result<()> {
    let mut file = std::fs::File::open(path)?;
    file.seek(SeekFrom::Start(u64::from(HEADER_BYTES) + 8))?;
    let copied = std::io::copy(&mut file, &mut self.file)?;
    self.frames += copied / u64::from(SAMPLE_BYTES);
    Ok(())
  }

  /// Writes the sizes; returns the frames written.
  pub fn finish(mut self) -> std::io::Result<u64> {
    let data = u32::try_from(self.frames * u64::from(SAMPLE_BYTES)).map_err(|_| invalid())?;
    self.file.seek(SeekFrom::Start(4))?;
    self.file.write_all(&(HEADER_BYTES + data).to_le_bytes())?;
    self.file.seek(SeekFrom::Start(u64::from(HEADER_BYTES) + 4))?;
    self.file.write_all(&data.to_le_bytes())?;
    self.file.flush()?;
    Ok(self.frames)
  }
}

/// The loudest sample in each of `count` slices of a mono 16-bit file, read a little at a time.
pub fn file_peaks(path: &Path, frames: u64, count: usize) -> std::io::Result<Vec<f32>> {
  use std::io::{BufReader, Read};
  let mut file = BufReader::new(std::fs::File::open(path)?);
  file.seek(SeekFrom::Start(u64::from(HEADER_BYTES) + 8))?;
  let size = frames.div_ceil(count as u64).max(1);
  let mut peaks = Vec::with_capacity(count);
  let mut bytes = [0u8; 2];
  let (mut peak, mut counted) = (0.0f32, 0u64);
  for _ in 0..frames {
    file.read_exact(&mut bytes)?;
    peak = peak.max((f32::from(i16::from_le_bytes(bytes)) / f32::from(i16::MAX)).abs());
    counted += 1;
    if counted == size {
      peaks.push(peak);
      (peak, counted) = (0.0, 0);
    }
  }
  if counted > 0 {
    peaks.push(peak);
  }
  Ok(peaks)
}

/// A mono file in memory.
pub fn mono(samples: &[f32], rate: u32) -> std::io::Result<Vec<u8>> {
  let mut data = Vec::new();
  write_to(&mut data, samples, rate, 1)?;
  Ok(data)
}

/// Adds a comment that travels with the file. The audio is unchanged.
pub fn add_comment(path: &Path, comment: &str) -> std::io::Result<()> {
  let mut text = comment.as_bytes().to_vec();
  // Ends with a zero and an even size, as the format requires.
  text.push(0);
  text.resize(text.len().next_multiple_of(2), 0);
  let mut chunk = b"LIST".to_vec();
  chunk.extend((text.len() as u32 + 12).to_le_bytes());
  chunk.extend(b"INFOICMT");
  chunk.extend((text.len() as u32).to_le_bytes());
  chunk.extend(text);
  let mut file = std::fs::File::options().read(true).write(true).open(path)?;
  let length = file.seek(SeekFrom::End(0))?;
  let total = u32::try_from(length + chunk.len() as u64 - 8).map_err(|_| invalid())?;
  file.write_all(&chunk)?;
  file.seek(SeekFrom::Start(4))?;
  file.write_all(&total.to_le_bytes())
}

fn write_to(mut file: impl Write, samples: &[f32], rate: u32, channels: u16) -> std::io::Result<()> {
  let frame_bytes = u32::from(channels) * SAMPLE_BYTES;
  let data_bytes = samples.len() as u32 * SAMPLE_BYTES;
  file.write_all(b"RIFF")?;
  file.write_all(&(HEADER_BYTES + data_bytes).to_le_bytes())?;
  file.write_all(b"WAVEfmt ")?;
  file.write_all(&16u32.to_le_bytes())?;
  file.write_all(&1u16.to_le_bytes())?;
  file.write_all(&channels.to_le_bytes())?;
  file.write_all(&rate.to_le_bytes())?;
  file.write_all(&(rate * frame_bytes).to_le_bytes())?;
  file.write_all(&(frame_bytes as u16).to_le_bytes())?;
  file.write_all(&(SAMPLE_BYTES as u16 * 8).to_le_bytes())?;
  file.write_all(b"data")?;
  file.write_all(&data_bytes.to_le_bytes())?;
  for sample in samples {
    file.write_all(&((sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16).to_le_bytes())?;
  }
  file.flush()
}

/// Interleaved stereo with its sample rate.
pub struct Audio {
  pub samples: Vec<f32>,
  pub rate: u32,
}

fn invalid() -> Error {
  ErrorKind::InvalidData.into()
}

/// The name and body of each chunk in a RIFF file. A cut-off chunk ends early.
fn chunks(data: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
  let mut rest = data;
  std::iter::from_fn(move || {
    let (id, after) = rest.split_at_checked(4)?;
    let (size, body) = after.split_first_chunk::<4>()?;
    let size = (u32::from_le_bytes(*size) as usize).min(body.len());
    // Chunks are padded to an even size.
    rest = &body[(size + size % 2).min(body.len())..];
    Some((id, &body[..size]))
  })
}

/// Reads mono or stereo 16-bit PCM; mono plays on both sides.
pub fn read(path: &Path) -> std::io::Result<Audio> {
  let data = std::fs::read(path)?;
  if data.get(..4) != Some(b"RIFF") || data.get(8..12) != Some(b"WAVE") {
    return Err(invalid());
  }
  let find = |name: &[u8]| chunks(&data[12..]).find(|(id, _)| *id == name).map(|(_, body)| body).ok_or_else(invalid);
  let (format, body) = (find(b"fmt ")?, find(b"data")?);
  let Some(&[1, 0, channels, 0, r0, r1, r2, r3, _, _, _, _, _, _, 16, 0]) = format.first_chunk::<16>() else {
    return Err(invalid());
  };
  let rate = u32::from_le_bytes([r0, r1, r2, r3]);
  if !RATES.contains(&rate) {
    return Err(invalid());
  }
  let samples = body.as_chunks::<2>().0.iter().map(|bytes| f32::from(i16::from_le_bytes(*bytes)) / f32::from(i16::MAX));
  let samples = match channels {
    1 => samples.flat_map(|sample| [sample; CHANNELS]).collect(),
    2 => samples.collect(),
    _ => return Err(invalid()),
  };
  Ok(Audio { samples, rate })
}

/// Reads the raw little-endian float samples an engine wrote.
pub fn read_raw(path: &Path) -> std::io::Result<Vec<f32>> {
  let data = std::fs::read(path)?;
  Ok(data.as_chunks::<4>().0.iter().map(|bytes| f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])).collect())
}

/// Loudest sample in each of at most `count` slices, for drawing a waveform.
pub fn peaks(samples: &[f32], count: usize) -> Vec<f32> {
  let size = samples.len().div_ceil(count).max(1);
  samples.chunks(size).map(|slice| slice.iter().fold(0.0f32, |peak, sample| peak.max(sample.abs()))).collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn writes_a_stereo_header() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("é.wav");
    write(&path, &[0.0, 1.0, -2.0, 0.5], 48_000).unwrap();
    let data = std::fs::read(&path).unwrap();
    assert_eq!(data.len(), 52);
    assert_eq!(&data[22..24], &2u16.to_le_bytes());
    assert_eq!(&data[28..32], &192_000u32.to_le_bytes());
    assert_eq!(&data[48..50], &(-i16::MAX).to_le_bytes());
  }

  #[test]
  fn reads_raw_samples_and_limits_peaks() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.raw");
    std::fs::write(&path, [0.25f32.to_le_bytes(), (-1.0f32).to_le_bytes()].concat()).unwrap();
    assert_eq!(read_raw(&path).unwrap(), vec![0.25, -1.0]);
    assert!(peaks(&vec![0.5; 1001], 160).len() <= 160);
    assert_eq!(peaks(&[0.1, -0.9], 160), vec![0.1, 0.9]);
  }

  #[test]
  fn reads_what_it_writes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.wav");
    write(&path, &[0.0, 1.0, -1.0, 0.5], 48_000).unwrap();
    let audio = read(&path).unwrap();
    assert_eq!((audio.rate, audio.samples.len()), (48_000, 4));
    assert!((audio.samples[3] - 0.5).abs() < 0.001);

    // Mono, with an odd-sized chunk before the audio.
    let mut data = std::fs::read(&path).unwrap();
    data[22] = 1;
    data.splice(36..36, *b"LIST\x01\0\0\0x\0");
    std::fs::write(&path, &data).unwrap();
    assert_eq!(read(&path).unwrap().samples.len(), 8);
  }

  #[test]
  fn comments_leave_the_audio_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.wav");
    write_mono(&path, &[0.5, -0.5, 0.25], 24_000).unwrap();
    for comment in ["Odd", "Even"] {
      add_comment(&path, comment).unwrap();
      let data = std::fs::read(&path).unwrap();
      assert_eq!(u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize, data.len() - 8);
      assert!(data.windows(comment.len()).any(|bytes| bytes == comment.as_bytes()));
      let audio = read(&path).unwrap();
      assert_eq!((audio.rate, audio.samples.len()), (24_000, 6));
    }
  }

  #[test]
  fn refuses_damaged_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.wav");
    write(&path, &[0.1; 8], 48_000).unwrap();
    let data = std::fs::read(&path).unwrap();
    for length in 0..data.len() {
      std::fs::write(&path, &data[..length]).unwrap();
      assert_eq!(read(&path).is_ok(), length >= 44, "{length}");
    }
    // Wrong marker, encoding, channel count, rate and sample size.
    for (index, value) in [(0, 0), (20, 3), (22, 6), (25, 0), (34, 24)] {
      let mut broken = data.clone();
      broken[index] = value;
      std::fs::write(&path, broken).unwrap();
      assert!(read(&path).is_err(), "{index}");
    }
  }
}
