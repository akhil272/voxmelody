//! M4B audiobooks: AAC from the system's own encoder (Media Foundation on Windows, `afconvert`
//! on macOS), nothing bundled, then chapter marks written into the file (Phase 20).

use std::path::Path;

use super::error::ExportError;

/// AAC in an M4B is written at this rate, which audiobook platforms accept.
pub const RATE: u32 = 44_100;

/// A chapter: where it starts, in milliseconds, and its title.
pub type Chapter = (u64, String);

/// Encodes stereo 16-bit audio as it is given, chapter by chapter, so a book is never held whole.
pub struct Writer {
  inner: platform::Encoder,
  frames: u64,
}

impl Writer {
  pub fn create(path: &Path, kbps: u32) -> Result<Self, ExportError> {
    Ok(Self { inner: platform::Encoder::create(path, kbps)?, frames: 0 })
  }

  /// Where the next audio starts, in milliseconds.
  pub fn position_ms(&self) -> u64 {
    self.frames * 1000 / u64::from(RATE)
  }

  /// Interleaved stereo at `RATE`.
  pub fn append(&mut self, stereo: &[f32]) -> Result<(), ExportError> {
    self.frames += (stereo.len() / 2) as u64;
    self.inner.append(stereo)
  }

  pub fn finish(self, chapters: &[Chapter], title: &str) -> Result<(), ExportError> {
    let path = self.inner.finish()?;
    add_chapters(&path, chapters, title)
  }
}

fn pcm16(stereo: &[f32]) -> Vec<u8> {
  stereo.iter().flat_map(|sample| ((sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16).to_le_bytes()).collect()
}

#[cfg(windows)]
mod platform {
  use std::path::{Path, PathBuf};

  use windows::Win32::Media::MediaFoundation::*;
  use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
  use windows::core::HSTRING;

  use super::{ExportError, RATE, pcm16};

  /// Bytes per second Media Foundation's AAC encoder accepts: 96, 128, 160 and 192 kbps.
  const AAC_BYTES: [u32; 4] = [12_000, 16_000, 20_000, 24_000];
  /// Each sample handed to the encoder holds this many frames.
  const CHUNK_FRAMES: usize = 4_410;

  pub struct Encoder {
    writer: IMFSinkWriter,
    stream: u32,
    /// In 100-nanosecond units, as Media Foundation counts time.
    time: i64,
    path: PathBuf,
  }

  fn failed(_: windows::core::Error) -> ExportError {
    ExportError::Output
  }

  impl Encoder {
    pub fn create(path: &Path, kbps: u32) -> Result<Self, ExportError> {
      // SAFETY: Media Foundation calls with valid arguments; COM is set up for this thread first.
      unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET).map_err(failed)?;
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 1).map_err(failed)?;
        let attributes = attributes.ok_or(ExportError::Output)?;
        // An .m4b name is not one Media Foundation knows, so the container is named.
        attributes.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4).map_err(failed)?;
        let writer = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, &attributes).map_err(failed)?;

        let bytes = AAC_BYTES.iter().copied().min_by_key(|bytes| bytes.abs_diff(kbps * 1000 / 8)).unwrap_or(16_000);
        let output = MFCreateMediaType().map_err(failed)?;
        output.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(failed)?;
        output.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC).map_err(failed)?;
        output.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(failed)?;
        output.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE).map_err(failed)?;
        output.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2).map_err(failed)?;
        output.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes).map_err(failed)?;
        let stream = writer.AddStream(&output).map_err(failed)?;

        let input = MFCreateMediaType().map_err(failed)?;
        input.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(failed)?;
        input.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM).map_err(failed)?;
        input.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(failed)?;
        input.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE).map_err(failed)?;
        input.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2).map_err(failed)?;
        input.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4).map_err(failed)?;
        input.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE * 4).map_err(failed)?;
        writer.SetInputMediaType(stream, &input, None).map_err(failed)?;
        writer.BeginWriting().map_err(failed)?;
        Ok(Self { writer, stream, time: 0, path: path.to_path_buf() })
      }
    }

    pub fn append(&mut self, stereo: &[f32]) -> Result<(), ExportError> {
      for chunk in stereo.chunks(CHUNK_FRAMES * 2) {
        let data = pcm16(chunk);
        let frames = (chunk.len() / 2) as i64;
        let duration = frames * 10_000_000 / i64::from(RATE);
        // SAFETY: the buffer is locked only while its bytes are copied in, within its length.
        unsafe {
          let buffer = MFCreateMemoryBuffer(data.len() as u32).map_err(failed)?;
          let mut target = std::ptr::null_mut();
          buffer.Lock(&mut target, None, None).map_err(failed)?;
          std::ptr::copy_nonoverlapping(data.as_ptr(), target, data.len());
          buffer.Unlock().map_err(failed)?;
          buffer.SetCurrentLength(data.len() as u32).map_err(failed)?;
          let sample = MFCreateSample().map_err(failed)?;
          sample.AddBuffer(&buffer).map_err(failed)?;
          sample.SetSampleTime(self.time).map_err(failed)?;
          sample.SetSampleDuration(duration).map_err(failed)?;
          self.writer.WriteSample(self.stream, &sample).map_err(failed)?;
        }
        self.time += duration;
      }
      Ok(())
    }

    pub fn finish(self) -> Result<PathBuf, ExportError> {
      // SAFETY: finalising the writer it created; Media Foundation is shut down after.
      unsafe {
        self.writer.Finalize().map_err(failed)?;
        let _ = MFShutdown();
      }
      Ok(self.path)
    }
  }
}

#[cfg(not(windows))]
mod platform {
  use std::io::Write;
  use std::path::{Path, PathBuf};

  use super::{ExportError, RATE, pcm16};
  use crate::audio::wav;

  /// A WAV written as it comes, then converted by `afconvert`, which ships with macOS.
  pub struct Encoder {
    wav: std::io::BufWriter<std::fs::File>,
    temporary: PathBuf,
    path: PathBuf,
    kbps: u32,
    bytes: u64,
  }

  impl Encoder {
    pub fn create(path: &Path, kbps: u32) -> Result<Self, ExportError> {
      let temporary = path.with_extension("part.wav");
      let mut file = std::io::BufWriter::new(std::fs::File::create(&temporary)?);
      file.write_all(&wav::header(0, RATE, 2))?;
      Ok(Self { wav: file, temporary, path: path.to_path_buf(), kbps, bytes: 0 })
    }

    pub fn append(&mut self, stereo: &[f32]) -> Result<(), ExportError> {
      let data = pcm16(stereo);
      self.bytes += data.len() as u64;
      self.wav.write_all(&data)?;
      Ok(())
    }

    pub fn finish(mut self) -> Result<PathBuf, ExportError> {
      use std::io::{Seek, SeekFrom};
      let size = u32::try_from(self.bytes).map_err(|_| ExportError::Output)?;
      self.wav.seek(SeekFrom::Start(0))?;
      self.wav.write_all(&wav::header(size, RATE, 2))?;
      self.wav.flush()?;
      drop(self.wav);
      let status = std::process::Command::new("/usr/bin/afconvert")
        .args(["-f", "m4bf", "-d", "aac", "-b", &(self.kbps * 1000).to_string()])
        .arg(&self.temporary)
        .arg(&self.path)
        .status();
      let _ = std::fs::remove_file(&self.temporary);
      if !status.is_ok_and(|status| status.success()) {
        return Err(ExportError::Output);
      }
      Ok(self.path)
    }
  }
}

/// Box sizes and types at one level of an MP4 file.
fn boxes(data: &[u8]) -> Vec<(usize, usize, [u8; 4])> {
  let mut found = Vec::new();
  let mut at = 0;
  while at + 8 <= data.len() {
    let size = u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]) as usize;
    let kind = [data[at + 4], data[at + 5], data[at + 6], data[at + 7]];
    let size = match size {
      0 => data.len() - at,
      1 if at + 16 <= data.len() => u64::from_be_bytes(data[at + 8..at + 16].try_into().unwrap_or_default()) as usize,
      size => size,
    };
    if size < 8 || at + size > data.len() {
      break;
    }
    found.push((at, size, kind));
    at += size;
  }
  found
}

/// Moves every chunk offset in `moov` by `delta`, after the boxes before `mdat` grew.
fn shift_offsets(moov: &mut [u8], delta: i64) {
  // Containers on the way to the chunk offset tables.
  const PATH: [&[u8; 4]; 5] = [b"trak", b"mdia", b"minf", b"stbl", b"dinf"];
  fn walk(data: &mut [u8], delta: i64) {
    for (at, size, kind) in boxes(data) {
      let body = &mut data[at + 8..at + size];
      if PATH.contains(&&kind) {
        walk(body, delta);
      } else if &kind == b"stco" && body.len() >= 8 {
        let count = u32::from_be_bytes(body[4..8].try_into().unwrap_or_default()) as usize;
        for entry in body[8..].as_chunks_mut::<4>().0.iter_mut().take(count) {
          let value = i64::from(u32::from_be_bytes(*entry)) + delta;
          entry.copy_from_slice(&(value as u32).to_be_bytes());
        }
      } else if &kind == b"co64" && body.len() >= 8 {
        let count = u32::from_be_bytes(body[4..8].try_into().unwrap_or_default()) as usize;
        for entry in body[8..].as_chunks_mut::<8>().0.iter_mut().take(count) {
          let value = u64::from_be_bytes(*entry) as i64 + delta;
          entry.copy_from_slice(&(value as u64).to_be_bytes());
        }
      }
    }
  }
  walk(moov, delta);
}

/// A Nero chapter list (`chpl`), which audiobook players read, with each start in 100 ns units.
fn chapter_box(chapters: &[Chapter]) -> Vec<u8> {
  let mut body = vec![1, 0, 0, 0, 0, 0, 0, 0];
  let chapters = &chapters[..chapters.len().min(255)];
  body.push(chapters.len() as u8);
  for (start_ms, title) in chapters {
    body.extend((start_ms * 10_000).to_be_bytes());
    let mut length = title.len().min(255);
    while !title.is_char_boundary(length) {
      length -= 1;
    }
    body.push(length as u8);
    body.extend(&title.as_bytes()[..length]);
  }
  wrap(b"chpl", &body)
}

/// A title as iTunes-style metadata (`meta`/`ilst`/`©nam`), which players show as the book's name.
fn title_box(title: &str) -> Vec<u8> {
  let mut data = vec![0, 0, 0, 1, 0, 0, 0, 0];
  data.extend(title.as_bytes());
  let name = wrap(b"\xa9nam", &wrap(b"data", &data));
  let handler = wrap(b"hdlr", &[0, 0, 0, 0, 0, 0, 0, 0, b'm', b'd', b'i', b'r', b'a', b'p', b'p', b'l', 0, 0, 0, 0, 0, 0, 0, 0, 0]);
  let mut meta = vec![0, 0, 0, 0];
  meta.extend(handler);
  meta.extend(wrap(b"ilst", &name));
  wrap(b"meta", &meta)
}

fn wrap(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
  let mut out = ((body.len() + 8) as u32).to_be_bytes().to_vec();
  out.extend(kind);
  out.extend(body);
  out
}

/// Writes chapter marks and the title into the file's `moov/udta`, moving chunk offsets when
/// `moov` comes before the audio.
pub fn add_chapters(path: &Path, chapters: &[Chapter], title: &str) -> Result<(), ExportError> {
  let mut data = std::fs::read(path)?;
  let top = boxes(&data);
  let (moov_at, moov_size, _) = *top.iter().find(|(_, _, kind)| kind == b"moov").ok_or(ExportError::Output)?;
  let mdat_after_moov = top.iter().any(|(at, _, kind)| kind == b"mdat" && *at > moov_at);
  let mut moov = data[moov_at + 8..moov_at + moov_size].to_vec();
  // Any older user data is replaced.
  if let Some((at, size, _)) = boxes(&moov).into_iter().find(|(_, _, kind)| kind == b"udta") {
    moov.drain(at..at + size);
  }
  let mut user = chapter_box(chapters);
  if !title.is_empty() {
    user.extend(title_box(title));
  }
  moov.extend(wrap(b"udta", &user));
  let grown = (moov.len() + 8) as i64 - moov_size as i64;
  if mdat_after_moov {
    shift_offsets(&mut moov, grown);
  }
  let rebuilt = wrap(b"moov", &moov);
  data.splice(moov_at..moov_at + moov_size, rebuilt);
  // An M4B is an audiobook to players that read the brand.
  if let Some((at, _, _)) = boxes(&data).into_iter().find(|(_, _, kind)| kind == b"ftyp") {
    data[at + 8..at + 12].copy_from_slice(b"M4B ");
  }
  std::fs::write(path, data)?;
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn adds_chapters_and_moves_offsets_when_moov_comes_first() {
    let stco = wrap(b"stco", &[0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 100]);
    let moov = wrap(b"moov", &wrap(b"trak", &wrap(b"mdia", &wrap(b"minf", &wrap(b"stbl", &stco)))));
    let mut file = wrap(b"ftyp", b"M4A \0\0\0\0");
    file.extend(&moov);
    file.extend(wrap(b"mdat", &[7; 16]));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("book.m4b");
    std::fs::write(&path, &file).unwrap();
    add_chapters(&path, &[(0, "One".into()), (61_500, "Two".into())], "Book").unwrap();
    let data = std::fs::read(&path).unwrap();
    let top = boxes(&data);
    assert_eq!(top.iter().map(|(_, _, kind)| kind).collect::<Vec<_>>(), [b"ftyp", b"moov", b"mdat"]);
    assert_eq!(&data[8..12], b"M4B ");
    let (moov_at, moov_size, _) = top[1];
    let grown = moov_size - moov.len();
    // The one chunk offset moved by as much as moov grew.
    let at = data.windows(4).position(|window| window == b"stco").unwrap() + 12;
    assert_eq!(u32::from_be_bytes(data[at..at + 4].try_into().unwrap()) as usize, 100 + grown);
    let chpl = data.windows(4).position(|window| window == b"chpl").unwrap();
    assert!(chpl > moov_at && chpl < moov_at + moov_size);
    assert_eq!(data[chpl + 12], 2);
    // After the type: version and flags, four reserved bytes, the count, then each start, length and title.
    assert_eq!(u64::from_be_bytes(data[chpl + 25..chpl + 33].try_into().unwrap()), 615_000_000);
  }
}
