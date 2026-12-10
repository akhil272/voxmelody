//! Music sessions: a named composition, the draft the composer holds and the takes made from it.
//! A take is a Library recording; the session remembers its number, whether it is kept and
//! the request that made it.

use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::error::MusicError;
use crate::projects::store::now_ms;

const FILE: &str = "music-sessions.json";
const BACKUP: &str = "music-sessions.bak";
const TEMPORARY: &str = "music-sessions.part";
const DAMAGED: &str = "music-sessions.damaged";
/// Takes a session holds. The oldest take that is not kept makes room for a new one.
pub const MAX_TAKES: usize = 5;
pub const MAX_NAME: usize = 70;
/// A name made from a description keeps its first few words.
const NAME_WORDS: usize = 4;
const NAME_CHARACTERS: usize = 32;
/// Small words a made name does not end on.
const TRAILING: [&str; 14] = ["a", "an", "and", "the", "with", "of", "in", "on", "for", "to", "at", "by", "from", "into"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredTake {
  /// Stays with the take while the session lives, so Take 03 always names the same audio.
  pub number: u32,
  /// The Library recording.
  pub recording: u64,
  #[serde(default)]
  pub kept: bool,
  pub created_ms: u64,
  /// The request that made it, to show and to reuse.
  #[serde(default)]
  pub recipe: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
  /// Also chooses the session's artwork, so renaming keeps it.
  pub id: String,
  /// Empty until the session is named, by the person or from its first take.
  #[serde(default)]
  pub name: String,
  /// The person chose the name.
  #[serde(default)]
  pub named: bool,
  pub created_ms: u64,
  pub updated_ms: u64,
  /// What the composer holds; its shape belongs to the page.
  #[serde(default)]
  pub draft: Value,
  /// Oldest first.
  #[serde(default)]
  pub takes: Vec<StoredTake>,
  #[serde(default = "first_take")]
  pub next_take: u32,
}

fn first_take() -> u32 {
  1
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Index {
  #[serde(default)]
  current: Option<String>,
  #[serde(default)]
  sessions: Vec<Session>,
}

impl Index {
  fn find_mut(&mut self, id: &str) -> Result<&mut Session, MusicError> {
    self.sessions.iter_mut().find(|session| session.id == id).ok_or(MusicError::Missing)
  }
}

/// Up to four words of a description, stopping at its first comma or full stop.
pub fn name_from(prompt: &str) -> String {
  let phrase = prompt.split([',', '.', ';', ':', '!', '?', '\n']).next().unwrap_or("");
  let mut words: Vec<&str> = Vec::new();
  for word in phrase.split_whitespace().take(NAME_WORDS) {
    let length = words.iter().map(|word| word.chars().count() + 1).sum::<usize>() + word.chars().count();
    if length > NAME_CHARACTERS {
      break;
    }
    words.push(word);
  }
  while words.last().is_some_and(|word| TRAILING.contains(&word.to_lowercase().as_str())) {
    words.pop();
  }
  let name = words.join(" ");
  let mut characters = name.chars();
  characters.next().map(|first| first.to_uppercase().chain(characters).collect()).unwrap_or_default()
}

/// One line of at most `MAX_NAME` characters.
fn clean_name(name: &str) -> String {
  name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_NAME).collect::<String>().trim().to_string()
}

pub struct MusicSessions {
  dir: PathBuf,
  lock: Mutex<()>,
}

impl MusicSessions {
  pub fn new(dir: PathBuf) -> std::io::Result<Self> {
    fs::create_dir_all(&dir)?;
    Ok(Self { dir, lock: Mutex::new(()) })
  }

  /// The current session's id and every session, most recently changed first.
  pub fn list(&self) -> Result<(Option<String>, Vec<Session>), MusicError> {
    let _guard = self.lock.lock().map_err(|_| MusicError::Storage)?;
    let mut index = self.load()?;
    index.sessions.sort_by_key(|session| std::cmp::Reverse(session.updated_ms));
    Ok((index.current, index.sessions))
  }

  /// The chosen session, or the current one, or the latest; a first session is made when there is none.
  /// The file is written only when the current session changes or a first one is made.
  pub fn open(&self, id: Option<&str>) -> Result<Session, MusicError> {
    self.edit_if(|index| {
      let wanted = id.map(String::from).or_else(|| index.current.clone());
      let found = wanted.and_then(|id| index.sessions.iter().find(|session| session.id == id).cloned());
      let latest = || index.sessions.iter().max_by_key(|session| session.updated_ms).cloned();
      let session = match found.or_else(latest) {
        Some(session) => session,
        None => {
          let session = new_session(index, Value::Null, "");
          index.sessions.push(session.clone());
          index.current = Some(session.id.clone());
          return Ok((session, true));
        }
      };
      let changed = index.current.as_deref() != Some(session.id.as_str());
      index.current = Some(session.id.clone());
      Ok((session, changed))
    })
  }

  /// Starts a session, which becomes the current one.
  pub fn create(&self, name: &str, draft: Value) -> Result<Session, MusicError> {
    self.edit(|index| {
      let session = new_session(index, draft, name);
      index.sessions.push(session.clone());
      index.current = Some(session.id.clone());
      Ok(session)
    })
  }

  pub fn save_draft(&self, id: &str, draft: Value) -> Result<(), MusicError> {
    self.edit(|index| {
      let session = index.find_mut(id)?;
      if session.draft != draft {
        session.draft = draft;
        session.updated_ms = now_ms();
      }
      Ok(())
    })
  }

  pub fn rename(&self, id: &str, name: &str) -> Result<(), MusicError> {
    let name = clean_name(name);
    if name.is_empty() {
      return Err(MusicError::Request);
    }
    self.edit(|index| {
      let session = index.find_mut(id)?;
      session.name = name;
      session.named = true;
      session.updated_ms = now_ms();
      Ok(())
    })
  }

  /// Removes a session and returns the recordings of its takes that are not kept, for deleting.
  /// The next most recent session becomes the current one.
  pub fn delete(&self, id: &str) -> Result<Vec<u64>, MusicError> {
    self.edit(|index| {
      let position = index.sessions.iter().position(|session| session.id == id).ok_or(MusicError::Missing)?;
      let session = index.sessions.remove(position);
      if index.current.as_deref() == Some(id) {
        index.current = index.sessions.iter().max_by_key(|session| session.updated_ms).map(|session| session.id.clone());
      }
      Ok(session.takes.iter().filter(|take| !take.kept).map(|take| take.recording).collect())
    })
  }

  pub fn keep(&self, id: &str, number: u32, kept: bool) -> Result<(), MusicError> {
    self.edit(|index| {
      let session = index.find_mut(id)?;
      let take = session.takes.iter_mut().find(|take| take.number == number).ok_or(MusicError::Missing)?;
      take.kept = kept;
      Ok(())
    })
  }

  /// Removes takes and returns their recordings, for deleting.
  pub fn remove(&self, id: &str, numbers: &[u32]) -> Result<Vec<u64>, MusicError> {
    self.edit(|index| {
      let session = index.find_mut(id)?;
      let removed = session.takes.iter().filter(|take| numbers.contains(&take.number)).map(|take| take.recording).collect();
      session.takes.retain(|take| !numbers.contains(&take.number));
      session.updated_ms = now_ms();
      Ok(removed)
    })
  }

  /// Drops takes whose recordings were deleted elsewhere, such as in the Library.
  pub fn forget(&self, recordings: &[u64]) -> Result<(), MusicError> {
    if recordings.is_empty() {
      return Ok(());
    }
    self.edit(|index| {
      for session in &mut index.sessions {
        session.takes.retain(|take| !recordings.contains(&take.recording));
      }
      Ok(())
    })
  }

  /// The next take's number and the session's name; an unnamed session is named from the description.
  pub fn reserve(&self, id: &str, prompt: &str) -> Result<(u32, String), MusicError> {
    self.edit(|index| {
      let session = index.find_mut(id)?;
      let number = session.next_take;
      session.next_take += 1;
      if !session.named && session.name.is_empty() {
        session.name = name_from(prompt);
      }
      Ok((number, session.name.clone()))
    })
  }

  /// Adds a finished take. When the session is full, returns the recording of the oldest take that
  /// is not kept, for deleting: one at most, so a session from when more fitted never loses several.
  pub fn add_take(&self, id: &str, take: StoredTake) -> Result<Vec<u64>, MusicError> {
    self.edit(|index| {
      let session = index.find_mut(id)?;
      session.next_take = session.next_take.max(take.number + 1);
      session.updated_ms = now_ms();
      session.takes.push(take);
      let mut pruned = Vec::new();
      // The new take is last and never makes room for itself.
      if session.takes.len() > MAX_TAKES {
        let older = session.takes.len() - 1;
        if let Some(oldest) = session.takes[..older].iter().position(|take| !take.kept) {
          pruned.push(session.takes.remove(oldest).recording);
        }
      }
      Ok(pruned)
    })
  }

  fn edit<T>(&self, change: impl FnOnce(&mut Index) -> Result<T, MusicError>) -> Result<T, MusicError> {
    self.edit_if(|index| change(index).map(|result| (result, true)))
  }

  /// Saves only when `change` says it changed something.
  fn edit_if<T>(&self, change: impl FnOnce(&mut Index) -> Result<(T, bool), MusicError>) -> Result<T, MusicError> {
    let _guard = self.lock.lock().map_err(|_| MusicError::Storage)?;
    let mut index = self.load()?;
    let (result, changed) = change(&mut index)?;
    if changed {
      self.save(&index)?;
    }
    Ok(result)
  }

  fn load(&self) -> Result<Index, MusicError> {
    let (path, backup) = (self.dir.join(FILE), self.dir.join(BACKUP));
    let current = read(&path)?;
    if let Some(Ok(index)) = current {
      return Ok(index);
    }
    if current.is_some() {
      log::warn!("music sessions are damaged; using the backup");
      fs::rename(&path, self.dir.join(DAMAGED))?;
    }
    match read(&backup)? {
      Some(Ok(index)) => Ok(index),
      _ => Ok(Index::default()),
    }
  }

  fn save(&self, index: &Index) -> Result<(), MusicError> {
    let data = serde_json::to_vec(index).map_err(|_| MusicError::Storage)?;
    let (path, temporary) = (self.dir.join(FILE), self.dir.join(TEMPORARY));
    fs::write(&temporary, data).map_err(storage)?;
    File::options().write(true).open(&temporary).and_then(|file| file.sync_all()).map_err(storage)?;
    if path.exists() {
      fs::rename(&path, self.dir.join(BACKUP)).map_err(storage)?;
    }
    fs::rename(temporary, path).map_err(storage)
  }
}

fn storage(error: std::io::Error) -> MusicError {
  log::warn!("music sessions: {error}");
  MusicError::Storage
}

fn new_session(index: &Index, draft: Value, name: &str) -> Session {
  let created = now_ms();
  // Ids are creation times, moved on when two sessions start in the same millisecond.
  let id = (created..).find(|id| !index.sessions.iter().any(|session| session.id == id.to_string())).unwrap_or(created);
  let name = clean_name(name);
  Session {
    id: id.to_string(),
    named: !name.is_empty(),
    name,
    created_ms: created,
    updated_ms: created,
    draft,
    takes: Vec::new(),
    next_take: 1,
  }
}

/// `None` when there is no file, and an inner error when its contents are damaged.
fn read(path: &Path) -> Result<Option<serde_json::Result<Index>>, MusicError> {
  match fs::read(path) {
    Ok(data) => Ok(Some(serde_json::from_slice(&data))),
    Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
    Err(error) => Err(storage(error)),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn store() -> (tempfile::TempDir, MusicSessions) {
    let dir = tempfile::tempdir().unwrap();
    let sessions = MusicSessions::new(dir.path().to_path_buf()).unwrap();
    (dir, sessions)
  }

  fn take(number: u32, recording: u64) -> StoredTake {
    StoredTake { number, recording, kept: false, created_ms: 0, recipe: Value::Null }
  }

  #[test]
  fn names_a_session_from_its_description() {
    assert_eq!(name_from("Dusty electric piano, a soft kick and a wandering bass line."), "Dusty electric piano");
    assert_eq!(name_from("slow late-night jazz with room between the notes"), "Slow late-night jazz");
    assert_eq!(name_from("lo-fi"), "Lo-fi");
    assert_eq!(name_from(", nothing first"), "");
    assert!(name_from(&"a".repeat(60)).is_empty());
  }

  #[test]
  fn opens_one_session_when_there_is_none_and_remembers_the_current_one() {
    let (_dir, sessions) = store();
    let first = sessions.open(None).unwrap();
    assert_eq!(sessions.open(None).unwrap().id, first.id);
    let second = sessions.create("Violet Hour", Value::Null).unwrap();
    assert!(second.named);
    assert_eq!(sessions.open(None).unwrap().id, second.id);
    assert_eq!(sessions.open(Some(&first.id)).unwrap().id, first.id);
    assert_eq!(sessions.list().unwrap().0, Some(first.id.clone()));
    assert_eq!(sessions.list().unwrap().1.len(), 2);
    // Opening the current session again writes nothing: a save would leave a backup.
    fs::remove_file(sessions.dir.join(BACKUP)).unwrap();
    sessions.open(Some(&first.id)).unwrap();
    sessions.open(None).unwrap();
    assert!(!sessions.dir.join(BACKUP).exists());
  }

  #[test]
  fn numbers_takes_and_names_an_unnamed_session_once() {
    let (_dir, sessions) = store();
    let id = sessions.open(None).unwrap().id;
    assert_eq!(sessions.reserve(&id, "Warm lo-fi, dusty piano").unwrap(), (1, "Warm lo-fi".into()));
    assert_eq!(sessions.reserve(&id, "Cinematic strings").unwrap(), (2, "Warm lo-fi".into()));
    sessions.rename(&id, "  Night   Drive ").unwrap();
    assert_eq!(sessions.reserve(&id, "Other").unwrap(), (3, "Night Drive".into()));
    assert_eq!(sessions.rename(&id, "   "), Err(MusicError::Request));
  }

  #[test]
  fn makes_room_from_the_oldest_take_that_is_not_kept() {
    let (_dir, sessions) = store();
    let id = sessions.open(None).unwrap().id;
    for number in 1..=MAX_TAKES as u32 {
      assert!(sessions.add_take(&id, take(number, u64::from(number) + 100)).unwrap().is_empty());
    }
    sessions.keep(&id, 1, true).unwrap();
    assert_eq!(sessions.add_take(&id, take(6, 106)).unwrap(), vec![102]);
    let session = sessions.open(Some(&id)).unwrap();
    assert_eq!(session.takes.len(), MAX_TAKES);
    assert_eq!(session.takes[0].number, 1);
    assert_eq!(session.next_take, 7);
    // When every take is kept, a finished take is still added.
    for number in 3..=6 {
      sessions.keep(&id, number, true).unwrap();
    }
    assert!(sessions.add_take(&id, take(7, 107)).unwrap().is_empty());
    assert_eq!(sessions.open(Some(&id)).unwrap().takes.len(), MAX_TAKES + 1);
    // A session over the limit loses one take at a time.
    sessions.keep(&id, 1, false).unwrap();
    sessions.keep(&id, 3, false).unwrap();
    assert_eq!(sessions.add_take(&id, take(8, 108)).unwrap(), vec![101]);
  }

  #[test]
  fn removes_takes_and_deletes_sessions_keeping_kept_audio() {
    let (_dir, sessions) = store();
    let id = sessions.open(None).unwrap().id;
    for number in 1..=3 {
      sessions.add_take(&id, take(number, u64::from(number))).unwrap();
    }
    sessions.keep(&id, 2, true).unwrap();
    assert_eq!(sessions.remove(&id, &[1]).unwrap(), vec![1]);
    sessions.forget(&[3]).unwrap();
    assert_eq!(sessions.open(Some(&id)).unwrap().takes.iter().map(|take| take.number).collect::<Vec<_>>(), vec![2]);
    sessions.add_take(&id, take(4, 4)).unwrap();
    let other = sessions.create("", Value::Null).unwrap();
    assert_eq!(sessions.delete(&other.id).unwrap(), Vec::<u64>::new());
    assert_eq!(sessions.delete(&id).unwrap(), vec![4]);
    assert_eq!(sessions.delete(&id), Err(MusicError::Missing));
  }

  #[test]
  fn saves_the_draft_and_survives_a_damaged_file() {
    let (dir, sessions) = store();
    let id = sessions.open(None).unwrap().id;
    sessions.save_draft(&id, serde_json::json!({ "prompt": "Jazz" })).unwrap();
    sessions.save_draft(&id, serde_json::json!({ "prompt": "Jazz trio" })).unwrap();
    fs::write(dir.path().join(FILE), b"{ damaged").unwrap();
    // The backup holds the state before the last save.
    assert_eq!(sessions.open(Some(&id)).unwrap().draft["prompt"], "Jazz");
    assert!(dir.path().join(DAMAGED).exists());
  }
}
