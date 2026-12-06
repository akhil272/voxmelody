//! Joins a long project chapter by chapter. Each chapter is kept joined on its own, so an edit
//! re-joins only its chapter and the book is put together by copying the others as they are.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::render::{FrameSpan, Level, Measured, Piece, Start, gap_before, level_gains, to_ms, write_takes};
use super::store::Span;
use crate::audio::{loudness, peak, wav};
use crate::voice::error::VoiceError;

/// Projects with less audio than this are joined whole: the saving is small and chapter files take room.
pub const CHAPTER_JOIN_MS: u64 = 20 * 60 * 1000;
const MEASURES: &str = "measures.json";

/// A take's rate, loudness and peak; a take never changes, so it is measured once.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Measure {
  rate: u32,
  loudness: Option<f64>,
  peak: f32,
}

/// Where each sentence sits in a joined chapter, in frames.
#[derive(Serialize, Deserialize)]
struct Segment {
  spans: Vec<FrameSpan>,
}

/// The take's file name, which is its key.
fn name(path: &Path) -> String {
  path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

fn start_code(start: Start) -> u8 {
  match start {
    Start::Sentence => 0,
    Start::Paragraph => 1,
    Start::Turn => 2,
    Start::Flowing => 3,
  }
}

/// Reads each take's measure from the cache in `folder`, measuring only new takes.
fn measures(pieces: &[&Piece], folder: &Path) -> Result<Vec<Measure>, VoiceError> {
  let file = folder.join(MEASURES);
  let mut known: HashMap<String, Measure> =
    std::fs::read(&file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
  let mut changed = false;
  let mut found = Vec::with_capacity(pieces.len());
  for (_, path, _, _) in pieces {
    let key = name(path);
    let measure = match known.get(&key) {
      Some(measure) => *measure,
      None => {
        let audio = wav::read(path).map_err(|_| VoiceError::Output)?;
        let measure =
          Measure { rate: audio.rate, loudness: loudness::measure(&audio.samples, audio.rate), peak: peak(&audio.samples) };
        known.insert(key, measure);
        changed = true;
        measure
      }
    };
    found.push(measure);
  }
  // Forgets takes no longer used, so the cache never grows past the project.
  let used: std::collections::HashSet<String> = pieces.iter().map(|piece| name(&piece.1)).collect();
  let before = known.len();
  known.retain(|key, _| used.contains(key));
  if changed || known.len() != before {
    let bytes = serde_json::to_vec(&known).map_err(|_| VoiceError::Output)?;
    std::fs::write(&file, bytes).map_err(|_| VoiceError::Output)?;
  }
  Ok(found)
}

/// A chapter's file name, from everything that changes its audio.
fn segment_key(takes: &[Measured], pause: f32, rate: u32) -> String {
  let mut hash = Sha256::new();
  hash.update(rate.to_le_bytes());
  hash.update(pause.to_le_bytes());
  for take in takes {
    hash.update(take.id.to_le_bytes());
    hash.update(name(&take.path).as_bytes());
    hash.update([start_code(take.start)]);
    hash.update(take.pause_after.to_le_bytes());
    hash.update(take.gain.to_le_bytes());
  }
  hash.finalize().iter().take(12).map(|byte| format!("{byte:02x}")).collect()
}

/// Joins chapters into `output`, keeping each chapter joined in `folder` for next time. Levels
/// are matched across the whole book, as in `join_to_file`, and the audio is the same.
pub fn join_chapters(
  chapters: Vec<Vec<Piece>>,
  pause: f32,
  levels: &HashMap<u64, Level>,
  folder: &Path,
  output: &Path,
) -> Result<(u32, u64, Vec<Span>), VoiceError> {
  std::fs::create_dir_all(folder).map_err(|_| VoiceError::Output)?;
  let all: Vec<&Piece> = chapters.iter().flatten().collect();
  let found = measures(&all, folder)?;
  let rate = found.iter().map(|measure| measure.rate).max().filter(|rate| *rate > 0).unwrap_or(24_000);
  let takes: Vec<(Level, Option<f64>, f32)> = all
    .iter()
    .zip(&found)
    .map(|(piece, measure)| (levels.get(&piece.0).copied().unwrap_or_default(), measure.loudness, measure.peak))
    .collect();
  let mut gains = level_gains(&takes).into_iter();
  let mut groups: Vec<Vec<Measured>> = Vec::new();
  for chapter in chapters.into_iter().filter(|chapter| !chapter.is_empty()) {
    let measured: Vec<Measured> = chapter
      .into_iter()
      .map(|(id, path, start, pause_after)| Measured { id, path, start, pause_after, gain: gains.next().unwrap_or(1.0) })
      .collect();
    // A shorter pause before a chapter trims the last take of the one before, so they join as one.
    let joined = groups.last().zip(measured.first()).is_some_and(|(previous, first)| {
      gap_before(first.start, pause, previous.last().map_or(0.0, |take| take.pause_after)) < 0.0
    });
    match groups.last_mut() {
      Some(previous) if joined => previous.extend(measured),
      _ => groups.push(measured),
    }
  }

  let mut writer = wav::MonoWriter::create(output, rate).map_err(|_| VoiceError::Output)?;
  let mut spans = Vec::new();
  let mut kept: Vec<PathBuf> = Vec::new();
  let mut after = 0.0f32;
  for (index, group) in groups.into_iter().enumerate() {
    if index > 0 {
      let gap = gap_before(group[0].start, pause, after);
      writer.silence(crate::audio::frames(gap.max(0.0), rate)).map_err(|_| VoiceError::Output)?;
    }
    after = group.last().map_or(0.0, |take| take.pause_after);
    let key = segment_key(&group, pause, rate);
    let audio = folder.join(format!("{key}.wav"));
    let layout = folder.join(format!("{key}.json"));
    let segment = match std::fs::read(&layout).ok().and_then(|bytes| serde_json::from_slice::<Segment>(&bytes).ok()) {
      Some(segment) if audio.exists() => segment,
      _ => {
        let mut chapter = wav::MonoWriter::create(&audio, rate).map_err(|_| VoiceError::Output)?;
        let spans = write_takes(group, pause, rate, &mut chapter)?;
        chapter.finish().map_err(|_| VoiceError::Output)?;
        let segment = Segment { spans };
        std::fs::write(&layout, serde_json::to_vec(&segment).map_err(|_| VoiceError::Output)?)
          .map_err(|_| VoiceError::Output)?;
        segment
      }
    };
    let offset = writer.frames();
    writer.append_file(&audio).map_err(|_| VoiceError::Output)?;
    spans.extend(segment.spans.iter().map(|(id, start, end)| Span {
      id: *id,
      start_ms: to_ms(offset + start, rate),
      end_ms: to_ms(offset + end, rate),
    }));
    kept.extend([audio, layout]);
  }
  let total = writer.finish().map_err(|_| VoiceError::Output)?;
  // Chapters as they were before an edit are no longer needed.
  if let Ok(entries) = std::fs::read_dir(folder) {
    for entry in entries.flatten() {
      let path = entry.path();
      if name(&path) != MEASURES && !kept.contains(&path) {
        let _ = std::fs::remove_file(path);
      }
    }
  }
  Ok((rate, total, spans))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::audio::CHANNELS;
  use crate::projects::render::join_to_file;

  fn take(dir: &Path, id: u64, seconds: f32, level: f32) -> PathBuf {
    let rate = 24_000;
    let samples: Vec<f32> = (0..(rate as f32 * seconds) as usize)
      .flat_map(|index| [level * (index as f32 * 0.05).sin(); CHANNELS])
      .collect();
    let path = dir.join(format!("{id:04x}.wav"));
    wav::write(&path, &samples, rate).unwrap();
    path
  }

  fn book(dir: &Path) -> Vec<Vec<Piece>> {
    (0..3u64)
      .map(|chapter| {
        (0..4u64)
          .map(|index| {
            let id = chapter * 10 + index;
            let start = if index == 0 { Start::Paragraph } else { Start::Sentence };
            (id, take(dir, id, 0.5 + index as f32 * 0.1, if id == 12 { 0.05 } else { 0.2 }), start, 0.0)
          })
          .collect()
      })
      .collect()
  }

  #[test]
  fn chapters_join_to_the_same_audio_as_the_whole() {
    let dir = tempfile::tempdir().unwrap();
    let chapters = book(dir.path());
    let levels = HashMap::new();
    let whole = dir.path().join("whole.wav");
    let (rate, frames, spans) = join_to_file(chapters.iter().flatten().cloned().collect(), 1.2, &levels, &whole).unwrap();
    let cache = dir.path().join("joins");
    let joined = dir.path().join("joined.wav");
    let result = join_chapters(chapters, 1.2, &levels, &cache, &joined).unwrap();
    assert_eq!(result, (rate, frames, spans));
    assert_eq!(std::fs::read(&whole).unwrap(), std::fs::read(&joined).unwrap());
  }

  #[test]
  fn an_edit_rejoins_only_its_chapter() {
    let dir = tempfile::tempdir().unwrap();
    let mut chapters = book(dir.path());
    let cache = dir.path().join("joins");
    let output = dir.path().join("joined.wav");
    join_chapters(chapters.clone(), 1.0, &HashMap::new(), &cache, &output).unwrap();
    let modified = |path: &Path| std::fs::metadata(path).unwrap().modified().unwrap();
    let before: HashMap<PathBuf, _> = std::fs::read_dir(&cache)
      .unwrap()
      .flatten()
      .map(|entry| (entry.path(), modified(&entry.path())))
      .filter(|(path, _)| path.extension().is_some_and(|extension| extension == "wav"))
      .collect();
    assert_eq!(before.len(), 3);
    std::thread::sleep(std::time::Duration::from_millis(20));
    chapters[2][1].1 = take(dir.path(), 99, 0.8, 0.2);
    join_chapters(chapters, 1.0, &HashMap::new(), &cache, &output).unwrap();
    let after: Vec<PathBuf> = std::fs::read_dir(&cache)
      .unwrap()
      .flatten()
      .map(|entry| entry.path())
      .filter(|path| path.extension().is_some_and(|extension| extension == "wav"))
      .collect();
    assert_eq!(after.len(), 3);
    let untouched = after.iter().filter(|path| before.get(*path).is_some_and(|time| *time == modified(path))).count();
    assert_eq!(untouched, 2);
  }

  #[test]
  fn a_shorter_pause_before_a_chapter_joins_it_with_the_one_before() {
    let dir = tempfile::tempdir().unwrap();
    let mut chapters = book(dir.path());
    chapters[0][3].3 = -2.0;
    let levels = HashMap::new();
    let whole = dir.path().join("whole.wav");
    let expected = join_to_file(chapters.iter().flatten().cloned().collect(), 1.0, &levels, &whole).unwrap();
    let joined = dir.path().join("joined.wav");
    assert_eq!(join_chapters(chapters, 1.0, &levels, &dir.path().join("joins"), &joined).unwrap(), expected);
    assert_eq!(std::fs::read(&whole).unwrap(), std::fs::read(&joined).unwrap());
  }
}

#[cfg(test)]
mod long {
  use super::*;
  use crate::audio::CHANNELS;

  /// Two hours in ten chapters, joined, then joined again after one sentence changes; run by hand.
  #[test]
  #[ignore]
  fn rejoins_a_long_book() {
    let dir = tempfile::tempdir().unwrap();
    let rate = 24_000;
    let samples: Vec<f32> =
      (0..rate as usize * 10).flat_map(|index| [0.2 * (index as f32 * 0.05).sin(); CHANNELS]).collect();
    let mut chapters: Vec<Vec<Piece>> = Vec::new();
    for chapter in 0..10u64 {
      let mut pieces = Vec::new();
      for index in 0..72u64 {
        let id = chapter * 100 + index;
        let path = dir.path().join(format!("{id:04x}.wav"));
        wav::write(&path, &samples, rate).unwrap();
        pieces.push((id, path, if index == 0 { Start::Paragraph } else { Start::Sentence }, 0.0));
      }
      chapters.push(pieces);
    }
    let cache = dir.path().join("joins");
    let output = dir.path().join("joined.wav");
    let started = std::time::Instant::now();
    join_chapters(chapters.clone(), 1.0, &HashMap::new(), &cache, &output).unwrap();
    let first = started.elapsed();
    let edited = dir.path().join("edited.wav");
    wav::write(&edited, &samples[..samples.len() / 2], rate).unwrap();
    chapters[4][10].1 = edited;
    let started = std::time::Instant::now();
    join_chapters(chapters, 1.0, &HashMap::new(), &cache, &output).unwrap();
    println!("two hours joined in {first:?}, again after one edit in {:?}", started.elapsed());
  }
}
