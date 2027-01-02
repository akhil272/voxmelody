//! Transcripts on disk: a folder each, with what it is, its lines, and the recording.
//! What it is stays in a small file of its own, so a long list opens at once.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::decode::RATE;
use super::error::TranscribeError;
use super::text::Line;
use crate::audio::wav;
use crate::library::names;
use crate::projects::store::now_ms;

const INFO: &str = "transcript.json";
const LINES: &str = "lines.json";
const AUDIO: &str = "audio.wav";
const HEADER_BYTES: u64 = 44;
const WAVEFORM_BARS: usize = 160;
const EXCERPT: usize = 120;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SourceKind {
  #[default]
  File,
  Microphone,
}

/// How a transcript is made.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
  /// A model, or a family whose language packs are chosen by the language.
  pub model: String,
  /// Empty when the language is heard.
  pub language: String,
  /// Names and rare words to listen for.
  pub vocabulary: Vec<String>,
  /// Zero keeps the model's own choice.
  pub beam: u32,
  pub cpu_only: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Transcript {
  pub id: String,
  /// Empty until it is named, by the person or from its first words.
  pub title: String,
  pub source: SourceKind,
  /// The file it is made from, until its sound was read.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub path: Option<PathBuf>,
  pub created_ms: u64,
  pub updated_ms: u64,
  /// Zero until the sound was read.
  pub duration_ms: u64,
  pub peaks: Vec<f32>,
  pub settings: Settings,
  /// The language it was written in.
  pub language: String,
  /// The model that wrote it.
  pub model: String,
  /// The job that is writing it, or did last.
  pub job: Option<u64>,
  /// Why the last try failed.
  pub error: Option<TranscribeError>,
  /// The lines were changed by hand.
  pub edited: bool,
  /// How it begins, for the list.
  pub excerpt: String,
  pub words: usize,
}

pub struct Transcripts {
  dir: PathBuf,
  lock: Mutex<()>,
}

/// Ids are creation times, so anything else never reaches the disk.
fn is_id(id: &str) -> bool {
  !id.is_empty() && id.len() <= 20 && id.bytes().all(|byte| byte.is_ascii_digit())
}

fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
  let parse = |path: &Path| fs::read(path).ok().and_then(|data| serde_json::from_slice(&data).ok());
  parse(path).or_else(|| parse(&path.with_extension("bak")))
}

/// Written whole beside the old file, which is kept as a backup.
fn write(path: &Path, value: &impl Serialize) -> Result<(), TranscribeError> {
  let data = serde_json::to_vec(value).map_err(|_| TranscribeError::Storage)?;
  let temporary = path.with_extension("part");
  fs::write(&temporary, data)?;
  File::options().write(true).open(&temporary)?.sync_all()?;
  if path.exists() {
    fs::rename(path, path.with_extension("bak"))?;
  }
  Ok(fs::rename(temporary, path)?)
}

impl Transcripts {
  pub fn new(dir: PathBuf) -> std::io::Result<Self> {
    fs::create_dir_all(&dir)?;
    Ok(Self { dir, lock: Mutex::new(()) })
  }

  fn folder(&self, id: &str) -> Result<PathBuf, TranscribeError> {
    if is_id(id) { Ok(self.dir.join(id)) } else { Err(TranscribeError::Missing) }
  }

  fn guard(&self) -> std::sync::MutexGuard<'_, ()> {
    self.lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
  }

  pub fn create(&self, title: &str, source: SourceKind, path: Option<PathBuf>, settings: Settings) -> Result<Transcript, TranscribeError> {
    let _guard = self.guard();
    let created_ms = now_ms();
    let id = (created_ms..).find(|id| !self.dir.join(id.to_string()).exists()).unwrap_or(created_ms).to_string();
    let title = names::title(title).unwrap_or_default();
    let transcript = Transcript { id, title, source, path, created_ms, updated_ms: created_ms, settings, ..Transcript::default() };
    let folder = self.dir.join(&transcript.id);
    fs::create_dir(&folder)?;
    write(&folder.join(INFO), &transcript)?;
    Ok(transcript)
  }

  /// Every transcript, most recently changed first. One that cannot be read is left out.
  pub fn list(&self) -> Result<Vec<Transcript>, TranscribeError> {
    let _guard = self.guard();
    let mut all: Vec<Transcript> = fs::read_dir(&self.dir)?.flatten().filter_map(|entry| read(&entry.path().join(INFO))).collect();
    all.sort_by_key(|transcript| std::cmp::Reverse(transcript.updated_ms));
    Ok(all)
  }

  pub fn load(&self, id: &str) -> Result<Transcript, TranscribeError> {
    let folder = self.folder(id)?;
    let _guard = self.guard();
    read(&folder.join(INFO)).ok_or(TranscribeError::Missing)
  }

  pub fn lines(&self, id: &str) -> Result<Vec<Line>, TranscribeError> {
    let folder = self.folder(id)?;
    let _guard = self.guard();
    Ok(read(&folder.join(LINES)).unwrap_or_default())
  }

  pub fn change(&self, id: &str, change: impl FnOnce(&mut Transcript)) -> Result<Transcript, TranscribeError> {
    let folder = self.folder(id)?;
    let _guard = self.guard();
    let mut transcript: Transcript = read(&folder.join(INFO)).ok_or(TranscribeError::Missing)?;
    change(&mut transcript);
    write(&folder.join(INFO), &transcript)?;
    Ok(transcript)
  }

  /// Changes the lines, and what the list shows of them. `change` may refuse.
  pub fn change_lines<T>(
    &self,
    id: &str,
    change: impl FnOnce(&mut Transcript, &mut Vec<Line>) -> Result<T, TranscribeError>,
  ) -> Result<(Transcript, Vec<Line>, T), TranscribeError> {
    let folder = self.folder(id)?;
    let _guard = self.guard();
    let mut transcript: Transcript = read(&folder.join(INFO)).ok_or(TranscribeError::Missing)?;
    let mut lines: Vec<Line> = read(&folder.join(LINES)).unwrap_or_default();
    // A name taken from live text follows the more accurate text; a chosen or edited one stays.
    let named = !transcript.edited && !transcript.title.is_empty() && names::short(&transcript.excerpt).as_ref() == Some(&transcript.title);
    let result = change(&mut transcript, &mut lines)?;
    transcript.updated_ms = now_ms();
    transcript.words = lines.iter().map(|line| line.words.len()).sum();
    let start = lines.iter().scan(0, |length, line| {
      let before = *length;
      *length += line.text.chars().count() + 1;
      (before < EXCERPT).then_some(line.text.as_str())
    });
    transcript.excerpt = start.collect::<Vec<_>>().join(" ").chars().take(EXCERPT).collect();
    if transcript.title.is_empty() || named {
      transcript.title = names::short(&transcript.excerpt).unwrap_or_default();
    }
    write(&folder.join(LINES), &lines)?;
    write(&folder.join(INFO), &transcript)?;
    Ok((transcript, lines, result))
  }

  pub fn delete(&self, id: &str) -> Result<(), TranscribeError> {
    let folder = self.folder(id)?;
    let _guard = self.guard();
    match fs::remove_dir_all(folder) {
      Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
      _ => Ok(()),
    }
  }

  pub fn audio(&self, id: &str) -> Result<PathBuf, TranscribeError> {
    Ok(self.folder(id)?.join(AUDIO))
  }

  /// Notes the length of the recording that was just written.
  pub fn measured(&self, id: &str, samples: u64) -> Result<Transcript, TranscribeError> {
    let peaks = wav::file_peaks(&self.audio(id)?, samples, WAVEFORM_BARS)?;
    self.change(id, |transcript| {
      transcript.duration_ms = samples * 1000 / u64::from(RATE);
      transcript.peaks = peaks;
      transcript.path = None;
    })
  }

  /// Writes the sizes a live recording leaves open, also after the app stopped in the middle of one.
  pub fn close_recording(&self, id: &str) -> Result<Transcript, TranscribeError> {
    let path = self.audio(id)?;
    let bytes = fs::metadata(&path).map_or(0, |data| data.len()).saturating_sub(HEADER_BYTES);
    let samples = bytes / 2;
    if samples == 0 {
      return self.load(id);
    }
    use std::io::{Seek, Write};
    let size = u32::try_from(samples * 2).map_err(|_| TranscribeError::Storage)?;
    let mut file = File::options().write(true).open(&path)?;
    file.rewind()?;
    file.write_all(&wav::header(size, RATE, 1))?;
    drop(file);
    self.measured(id, samples)
  }
}

#[cfg(test)]
mod tests {
  use super::super::text::{Word, lines};
  use super::*;

  fn store() -> (tempfile::TempDir, Transcripts) {
    let dir = tempfile::tempdir().unwrap();
    let store = Transcripts::new(dir.path().join("transcripts")).unwrap();
    (dir, store)
  }

  fn words(text: &str) -> Vec<Word> {
    text.split(' ').enumerate().map(|(i, text)| Word { text: text.into(), start_ms: i as u64 * 500, end_ms: i as u64 * 500 + 400, join: false }).collect()
  }

  #[test]
  fn keeps_transcripts_apart() {
    let (_dir, store) = store();
    let first = store.create("Interview", SourceKind::File, Some("a.mp4".into()), Settings::default()).unwrap();
    let second = store.create("", SourceKind::Microphone, None, Settings::default()).unwrap();
    assert_ne!(first.id, second.id);
    let heard = lines(words("Welcome to the show. Today we talk about music."));
    store
      .change_lines(&second.id, |_, all| {
        *all = heard;
        Ok(())
      })
      .unwrap();
    let list = store.list().unwrap();
    assert_eq!(list.iter().map(|item| item.title.as_str()).collect::<Vec<_>>(), ["Welcome", "Interview"]);
    assert_eq!((list[0].words, list[0].excerpt.as_str()), (9, "Welcome to the show. Today we talk about music."));
    assert_eq!(store.lines(&second.id).unwrap().len(), 2);
    store.delete(&second.id).unwrap();
    assert!(matches!(store.load(&second.id), Err(TranscribeError::Missing)));
    assert_eq!(store.list().unwrap().len(), 1);
  }

  #[test]
  fn refuses_ids_that_are_paths() {
    let (_dir, store) = store();
    for id in ["", "..", "1/../2", "a", "123456789012345678901"] {
      assert!(matches!(store.delete(id), Err(TranscribeError::Missing)), "{id}");
      assert!(store.audio(id).is_err());
    }
  }

  #[test]
  fn uses_the_backup_when_damaged() {
    let (_dir, store) = store();
    let made = store.create("One", SourceKind::File, None, Settings::default()).unwrap();
    store.change(&made.id, |transcript| transcript.title = "Two".into()).unwrap();
    fs::write(store.folder(&made.id).unwrap().join(INFO), "{").unwrap();
    assert_eq!(store.load(&made.id).unwrap().title, "One");
  }

  #[test]
  fn closes_a_recording_that_was_cut_off() {
    let (_dir, store) = store();
    let made = store.create("", SourceKind::Microphone, None, Settings::default()).unwrap();
    let path = store.audio(&made.id).unwrap();
    let mut data = wav::header(0, RATE, 1);
    data.extend(vec![1u8; 32_001]);
    fs::write(&path, data).unwrap();
    assert_eq!(store.close_recording(&made.id).unwrap().duration_ms, 1_000);
    assert_eq!(wav::read(&path).unwrap().samples.len(), 32_000);
  }
}
