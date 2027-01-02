//! Turns any audio or video file into the 16 kHz mono recording the engines listen to.
//! It is read and written a little at a time, so a film never sits in memory whole.

use std::fs::File;
use std::path::Path;

use opus_decoder::OpusDecoder;
use symphonia::core::codecs::audio::well_known::CODEC_ID_OPUS;
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Timestamp;

use super::error::TranscribeError;
use crate::audio::resample::Stream;
use crate::audio::wav::MonoWriter;

pub const RATE: u32 = 16_000;
/// A hole in the sound longer than this is kept as silence, so later words stay on time.
const LONGEST_SLIP: f64 = 0.1;
/// A longer hole means a damaged file, not a pause.
const LONGEST_HOLE: f64 = 6.0 * 60.0 * 60.0;
/// The longest Opus packet, 120 ms.
const OPUS_FRAMES: usize = RATE as usize * 120 / 1000;
const SILENCE: [f32; 4_096] = [0.0; 4_096];

/// What a decoder needs from whoever asked: whether to stop, and where to say how far it is.
pub struct Watch<'a> {
  pub cancelled: &'a dyn Fn() -> bool,
  pub progress: &'a dyn Fn(f32),
}

/// Mixes to one channel, converts the rate and writes.
struct Output {
  writer: MonoWriter,
  stream: Option<(u32, Stream)>,
}

impl Output {
  fn create(path: &Path) -> std::io::Result<Self> {
    Ok(Self { writer: MonoWriter::create(path, RATE)?, stream: None })
  }

  fn seconds(&self) -> f64 {
    self.writer.frames() as f64 / f64::from(RATE)
  }

  /// The rate may change inside a file, which starts a new conversion.
  fn append(&mut self, interleaved: &[f32], channels: usize, rate: u32) -> std::io::Result<()> {
    let mono: Vec<f32> = interleaved.chunks_exact(channels).map(|frame| frame.iter().sum::<f32>() / channels as f32).collect();
    if self.stream.as_ref().is_none_or(|(current, _)| *current != rate) {
      self.flush()?;
      self.stream = Some((rate, Stream::new(rate, RATE)));
    }
    match &mut self.stream {
      Some((_, stream)) => self.writer.append(&stream.push(&mono)),
      None => Ok(()),
    }
  }

  fn silence(&mut self, seconds: f64) -> std::io::Result<()> {
    self.flush()?;
    let mut left = (seconds * f64::from(RATE)) as usize;
    while left > 0 {
      let part = left.min(SILENCE.len());
      self.writer.append(&SILENCE[..part])?;
      left -= part;
    }
    Ok(())
  }

  fn flush(&mut self) -> std::io::Result<()> {
    match self.stream.take() {
      Some((_, stream)) => self.writer.append(&stream.finish()),
      None => Ok(()),
    }
  }

  fn finish(mut self) -> std::io::Result<u64> {
    self.flush()?;
    self.writer.finish()
  }
}

enum Decoder {
  Common(Box<dyn AudioDecoder>),
  Opus(Box<OpusDecoder>, Vec<f32>),
}

impl Decoder {
  fn new(params: &AudioCodecParameters) -> Option<Self> {
    if params.codec == CODEC_ID_OPUS {
      // It mixes to one channel at the rate that is needed by itself.
      let decoder = OpusDecoder::new(RATE, 1).ok()?;
      return Some(Self::Opus(Box::new(decoder), vec![0.0; OPUS_FRAMES]));
    }
    symphonia::default::get_codecs().make_audio_decoder(params, &AudioDecoderOptions::default()).ok().map(Self::Common)
  }
}

/// Writes `source` to `target` and returns its length in samples.
pub fn convert(source: &Path, target: &Path, watch: &Watch) -> Result<u64, TranscribeError> {
  if !source.is_file() {
    return Err(TranscribeError::Source);
  }
  let result = match read(source, target, watch) {
    // Formats only the system knows, such as WMA, or a file with parts that are not understood.
    Err(TranscribeError::Format) => system::read(source, target, watch),
    result => result,
  };
  if result.is_err() {
    let _ = std::fs::remove_file(target);
  }
  result
}

fn open(source: &Path) -> Result<Box<dyn FormatReader>, TranscribeError> {
  let file = File::open(source).map_err(|_| TranscribeError::Source)?;
  let mut hint = Hint::new();
  if let Some(extension) = source.extension().and_then(|extension| extension.to_str()) {
    hint.with_extension(extension);
  }
  let stream = MediaSourceStream::new(Box::new(file), Default::default());
  let probe = symphonia::default::get_probe();
  probe.probe(&hint, stream, FormatOptions::default(), MetadataOptions::default()).map_err(|_| TranscribeError::Format)
}

fn read(source: &Path, target: &Path, watch: &Watch) -> Result<u64, TranscribeError> {
  let mut reader = open(source)?;
  let Some(track) = reader.default_track(TrackType::Audio) else {
    let video = reader.first_track(TrackType::Video).is_some();
    return Err(if video { TranscribeError::NoAudio } else { TranscribeError::Format });
  };
  let (id, base, first) = (track.id, track.time_base, track.start_ts);
  let params = track.codec_params.as_ref().and_then(|params| params.audio()).ok_or(TranscribeError::Format)?;
  let mut decoder = Decoder::new(params).ok_or(TranscribeError::Format)?;
  let seconds = |ts: Timestamp| base.and_then(|base| base.calc_time(ts)).map(|time| time.as_secs_f64());
  let length = base.zip(track.duration).and_then(|(base, length)| base.calc_duration(length)).map_or(0.0, |time| time.as_secs_f64());
  // Sound that starts before zero is the encoder's own lead-in.
  let origin = seconds(first).unwrap_or(0.0).min(0.0);

  let mut out = Output::create(target)?;
  let mut samples = Vec::new();
  let mut decoded = 0u64;
  loop {
    if (watch.cancelled)() {
      return Err(TranscribeError::Cancelled);
    }
    let packet = match reader.next_packet() {
      Ok(Some(packet)) => packet,
      // A cut-off file keeps what could be read.
      Ok(None) | Err(Error::IoError(_) | Error::ResetRequired) => break,
      Err(_) if decoded > 0 => break,
      Err(_) => return Err(TranscribeError::Format),
    };
    if packet.track_id != id {
      continue;
    }
    if let Some(start) = seconds(packet.pts).map(|start| start - origin) {
      let hole = start - out.seconds();
      if hole > LONGEST_SLIP && hole < LONGEST_HOLE {
        out.silence(hole)?;
      }
      if length > 0.0 {
        (watch.progress)((start / length).clamp(0.0, 1.0) as f32);
      }
    }
    match &mut decoder {
      Decoder::Common(decoder) => match decoder.decode(&packet) {
        Ok(buffer) => {
          let (channels, rate) = (buffer.spec().channels().count(), buffer.spec().rate());
          if channels > 0 && rate > 0 {
            buffer.copy_to_vec_interleaved(&mut samples);
            out.append(&samples, channels, rate)?;
            decoded += 1;
          }
        }
        // One damaged packet is skipped; its time is kept as silence by the next one.
        Err(Error::DecodeError(_) | Error::IoError(_)) => {}
        Err(_) if decoded > 0 => break,
        Err(_) => return Err(TranscribeError::Format),
      },
      Decoder::Opus(decoder, samples) => {
        if let Ok(frames) = decoder.decode_float(&packet.data, samples, false) {
          out.append(&samples[..frames], 1, RATE)?;
          decoded += 1;
        }
      }
    }
  }
  if decoded == 0 {
    return Err(TranscribeError::Format);
  }
  Ok(out.finish()?)
}

/// Media Foundation knows what Windows can play.
#[cfg(windows)]
mod system {
  use std::path::Path;

  use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFSourceReader, MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
    MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_FIRST_AUDIO_STREAM, MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READERF_ENDOFSTREAM, MF_VERSION,
    MFAudioFormat_Float, MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Audio, MFSTARTUP_NOSOCKET, MFShutdown, MFStartup,
  };
  use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
  use windows::core::HSTRING;

  use super::{LONGEST_HOLE, LONGEST_SLIP, Output, TranscribeError, Watch};

  const AUDIO: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
  const TICKS: f64 = 10_000_000.0;

  fn format(_: windows::core::Error) -> TranscribeError {
    TranscribeError::Format
  }

  pub fn read(source: &Path, target: &Path, watch: &Watch) -> Result<u64, TranscribeError> {
    // SAFETY: Media Foundation calls with valid arguments; COM is set up for this thread first,
    // and everything made from it is dropped before it is shut down.
    unsafe {
      let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
      MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET).map_err(format)?;
      let result = read_all(source, target, watch);
      let _ = MFShutdown();
      result
    }
  }

  /// Media Foundation must be started.
  unsafe fn read_all(source: &Path, target: &Path, watch: &Watch) -> Result<u64, TranscribeError> {
    // SAFETY: as above; each buffer is locked only while its bytes are copied out, within its length.
    unsafe {
      let reader: IMFSourceReader =
        MFCreateSourceReaderFromURL(&HSTRING::from(source.as_os_str()), None::<&IMFAttributes>).map_err(format)?;
      reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).map_err(format)?;
      if reader.SetStreamSelection(AUDIO, true).is_err() {
        let video = reader.GetNativeMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, 0).is_ok();
        return Err(if video { TranscribeError::NoAudio } else { TranscribeError::Format });
      }
      let wanted = MFCreateMediaType().map_err(format)?;
      wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(format)?;
      wanted.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float).map_err(format)?;
      reader.SetCurrentMediaType(AUDIO, None, &wanted).map_err(format)?;

      let mut out = Output::create(target)?;
      loop {
        if (watch.cancelled)() {
          return Err(TranscribeError::Cancelled);
        }
        let (mut flags, mut time, mut sample) = (0u32, 0i64, None);
        reader.ReadSample(AUDIO, 0, None, Some(&mut flags), Some(&mut time), Some(&mut sample)).map_err(format)?;
        if let Some(sample) = sample {
          let current = reader.GetCurrentMediaType(AUDIO).map_err(format)?;
          let channels = current.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).map_err(format)? as usize;
          let rate = current.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).map_err(format)?;
          if channels == 0 || rate == 0 {
            return Err(TranscribeError::Format);
          }
          let hole = time as f64 / TICKS - out.seconds();
          if hole > LONGEST_SLIP && hole < LONGEST_HOLE {
            out.silence(hole)?;
          }
          let buffer = sample.ConvertToContiguousBuffer().map_err(format)?;
          let (mut data, mut length) = (std::ptr::null_mut(), 0u32);
          buffer.Lock(&mut data, None, Some(&mut length)).map_err(format)?;
          let bytes = std::slice::from_raw_parts(data, length as usize).to_vec();
          buffer.Unlock().map_err(format)?;
          let samples: Vec<f32> = bytes.as_chunks::<4>().0.iter().map(|bytes| f32::from_le_bytes(*bytes)).collect();
          out.append(&samples, channels, rate)?;
        }
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
          break;
        }
      }
      if out.seconds() == 0.0 {
        return Err(TranscribeError::Format);
      }
      Ok(out.finish()?)
    }
  }
}

/// afconvert is part of macOS and knows what it can play.
#[cfg(target_os = "macos")]
mod system {
  use std::path::Path;
  use std::process::{Command, Stdio};

  use super::{Output, TranscribeError, Watch};

  const AFCONVERT: &str = "/usr/bin/afconvert";
  const CHECK_EVERY: std::time::Duration = std::time::Duration::from_millis(100);

  pub fn read(source: &Path, target: &Path, watch: &Watch) -> Result<u64, TranscribeError> {
    let converted = target.with_extension("raw");
    let mut child = Command::new(AFCONVERT)
      .args(["-f", "WAVE", "-d", "LEI16@16000", "-c", "1"])
      .arg(source)
      .arg(&converted)
      .stdin(Stdio::null())
      .stdout(Stdio::null())
      .stderr(Stdio::null())
      .spawn()?;
    let status = loop {
      if (watch.cancelled)() {
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_file(&converted);
        return Err(TranscribeError::Cancelled);
      }
      match child.try_wait()? {
        Some(status) => break status,
        None => std::thread::sleep(CHECK_EVERY),
      }
    };
    // Its header may have more parts than the engines read, so the sound is written again.
    let audio = crate::audio::wav::read(&converted);
    let _ = std::fs::remove_file(&converted);
    let audio = audio.ok().filter(|_| status.success()).ok_or(TranscribeError::Format)?;
    let mut out = Output::create(target)?;
    out.append(&audio.samples, crate::audio::CHANNELS, audio.rate)?;
    Ok(out.finish()?)
  }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod system {
  use std::path::Path;

  use super::{TranscribeError, Watch};

  pub fn read(_: &Path, _: &Path, _: &Watch) -> Result<u64, TranscribeError> {
    Err(TranscribeError::Format)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::audio::wav;

  const WATCH: Watch = Watch { cancelled: &|| false, progress: &|_| {} };

  #[test]
  fn converts_a_recording() {
    let dir = tempfile::tempdir().unwrap();
    let (source, target) = (dir.path().join("in.wav"), dir.path().join("out.wav"));
    let tone: Vec<f32> = (0..48_000).flat_map(|i| [(i as f32 * 0.05).sin() * 0.5; 2]).collect();
    wav::write(&source, &tone, 48_000).unwrap();
    let frames = convert(&source, &target, &WATCH).unwrap();
    assert!(frames.abs_diff(16_000) <= 2, "{frames}");
    let audio = wav::read(&target).unwrap();
    assert_eq!((audio.rate, audio.samples.len() as u64), (RATE, frames * 2));
    let loudest = audio.samples.iter().copied().fold(0.0, f32::max);
    assert!((loudest - 0.5).abs() < 0.02, "{loudest}");
  }

  #[test]
  fn says_why_a_file_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (source, target) = (dir.path().join("in.mp3"), dir.path().join("out.wav"));
    assert_eq!(convert(&source, &target, &WATCH), Err(TranscribeError::Source));
    std::fs::write(&source, "not a recording ".repeat(500)).unwrap();
    assert_eq!(convert(&source, &target, &WATCH), Err(TranscribeError::Format));
    assert!(!target.exists());
    wav::write_mono(&source, &vec![0.1; 16_000], RATE).unwrap();
    let stop = Watch { cancelled: &|| true, progress: &|_| {} };
    assert_eq!(convert(&source, &target, &stop), Err(TranscribeError::Cancelled));
  }

  /// Every file in the folder `VOXMELODY_TEST_MEDIA` holds 30 seconds of sound.
  #[test]
  fn converts_real_files() {
    let Some(folder) = std::env::var_os("VOXMELODY_TEST_MEDIA") else { return };
    let dir = tempfile::tempdir().unwrap();
    for file in std::fs::read_dir(folder).unwrap().flatten() {
      let frames = convert(&file.path(), &dir.path().join("out.wav"), &WATCH);
      let seconds = frames.map(|frames| frames as f64 / f64::from(RATE));
      assert!(seconds.is_ok_and(|seconds| (seconds - 30.0).abs() < 0.2), "{:?}: {seconds:?}", file.file_name());
    }
  }
}
