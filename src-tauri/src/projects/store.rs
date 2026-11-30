use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::split::{self, Segment};
use crate::library::names;
use crate::models::manifest;

const FILE: &str = "project.json";
const BACKUP: &str = "project.bak";
const TEMPORARY: &str = "project.part";
const DAMAGED: &str = "project.damaged";
const TAKES: &str = "takes";
/// The project Voice Studio opens next.
const LAST: &str = "last.txt";
const VERSION: u32 = 1;
const UNTITLED: &str = "Untitled project";

/// Stable codes the UI maps to user-facing copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ProjectError {
  Missing,
  Storage,
  DiskFull,
}

impl From<std::io::Error> for ProjectError {
  fn from(error: std::io::Error) -> Self {
    if error.kind() == ErrorKind::StorageFull { Self::DiskFull } else { Self::Storage }
  }
}

/// The project's voice. Pause only spaces the joined render, so it never changes a take.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
  pub model: String,
  pub voice: String,
  pub speed: f32,
  pub pause: f32,
  pub steps: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sentence {
  /// Stays with the sentence through edits.
  pub id: u64,
  pub text: String,
  pub paragraph: bool,
  /// The take it plays: its key, or none before the first render.
  pub take: Option<String>,
  /// Its own settings, which win over the project's.
  #[serde(default)]
  pub own: Own,
  /// The key that last failed to render; it is not tried again until Retry.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub failed: Option<String>,
}

/// A voice chosen for some sentences only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnVoice {
  pub model: String,
  pub voice: String,
}

/// A sentence's own settings. Pause after only spaces the join, so it never renders anything.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Own {
  #[serde(skip_serializing_if = "Option::is_none")]
  pub voice: Option<OwnVoice>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub speed: Option<f32>,
  /// Seconds added after the sentence; below zero trims its trailing silence.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub pause_after: Option<f32>,
  /// The settings it keeps whatever the project's become.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub locked: Option<Settings>,
}

#[cfg(test)]
impl Own {
  pub fn is_empty(&self) -> bool {
    *self == Self::default()
  }
}

/// Tells a field sent as `null` (clear it) from one left out (keep it).
fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(field: D) -> Result<Option<Option<T>>, D::Error> {
  Option::<T>::deserialize(field).map(Some)
}

/// A change to the own settings of some sentences. Absent fields stay as they are.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OwnChange {
  /// `Some(None)` returns to the project's voice.
  #[serde(deserialize_with = "present")]
  pub voice: Option<Option<OwnVoice>>,
  #[serde(deserialize_with = "present")]
  pub speed: Option<Option<f32>>,
  #[serde(deserialize_with = "present")]
  pub pause_after: Option<Option<f32>>,
  pub lock: Option<bool>,
  /// Clears everything, back to the project's settings.
  pub reset: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakeInfo {
  pub duration_ms: u64,
  pub created_ms: u64,
  /// Nothing to say, such as a line of dashes; it adds no audio.
  #[serde(default)]
  pub silent: bool,
  /// A small waveform for the timeline.
  #[serde(default)]
  pub peaks: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentRender {
  pub library_id: u64,
  /// The takes it was joined from, in order, and the pause it used.
  pub keys: Vec<String>,
  pub pause: f32,
  /// Where each sentence sits in the joined file.
  #[serde(default)]
  pub spans: Vec<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Span {
  pub id: u64,
  pub start_ms: u64,
  pub end_ms: u64,
}

/// `script` comes first in the file, so it can be recovered by hand from a damaged one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
  pub script: String,
  pub version: u32,
  pub id: String,
  pub title: String,
  /// The title was chosen, so it no longer follows the script.
  #[serde(default)]
  pub named: bool,
  pub created_ms: u64,
  pub updated_ms: u64,
  pub voice: Settings,
  pub sentences: Vec<Sentence>,
  pub takes: BTreeMap<String, TakeInfo>,
  pub current_render: Option<CurrentRender>,
}

/// What the studio and the Library need to know about a project.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
  pub id: String,
  pub title: String,
  pub updated_ms: u64,
  pub characters: usize,
  pub sentence_count: usize,
  /// Sentences whose audio does not match their text and voice.
  pub out_of_date: usize,
  /// The Current render is missing or older than the sentences.
  pub render_out_of_date: bool,
  pub library_id: Option<u64>,
  pub duration_ms: u64,
}

pub fn now_ms() -> u64 {
  SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |age| age.as_millis() as u64)
}

/// A take's key: everything that changes its sound. The same key always sounds the same.
pub fn take_key(text: &str, voice: &Settings) -> String {
  let mut hash = Sha256::new();
  // The model's files, so a model updated with new weights renders again.
  let files = manifest::find(&voice.model).map(|pack| pack.files.iter().map(|file| file.sha256.as_str()).collect::<Vec<_>>());
  let speed = format!("{:.2}", voice.speed);
  let fields = serde_json::json!([text, voice.model, files, voice.voice, speed, voice.steps]);
  hash.update(fields.to_string().as_bytes());
  hex::encode(hash.finalize())
}

impl Project {
  /// The settings a sentence is spoken with: locked ones, else its own over the project's.
  pub fn settings_for(&self, own: &Own) -> Settings {
    settings_for(&self.voice, own)
  }

  /// The key each sentence's audio should have now.
  pub fn keys(&self) -> Vec<String> {
    self.sentences.iter().map(|sentence| take_key(&sentence.text, &self.settings_for(&sentence.own))).collect()
  }

  /// Out-of-date sentences a render should try: those that did not just fail with the same key.
  pub fn to_render(&self) -> Vec<(usize, String)> {
    self
      .out_of_date()
      .into_iter()
      .filter(|(index, key)| self.sentences[*index].failed.as_ref() != Some(key))
      .collect()
  }

  pub fn mark_failed(&mut self, id: u64, key: &str) {
    if let Some(sentence) = self.sentences.iter_mut().find(|sentence| sentence.id == id) {
      sentence.failed = Some(key.to_string());
    }
  }

  /// Lets failed sentences render again.
  pub fn retry(&mut self, ids: &[u64]) {
    for sentence in self.sentences.iter_mut().filter(|sentence| ids.is_empty() || ids.contains(&sentence.id)) {
      sentence.failed = None;
    }
  }

  /// Every sentence whose text and settings call for this take plays it, including repeats.
  pub fn use_take(&mut self, key: &str) {
    if !self.takes.contains_key(key) {
      return;
    }
    let keys = self.keys();
    for (sentence, current) in self.sentences.iter_mut().zip(keys) {
      if current == key {
        sentence.take = Some(current);
        sentence.failed = None;
      }
    }
  }

  /// Changes the own settings of the sentences with these ids.
  pub fn change_own(&mut self, ids: &[u64], change: &OwnChange) {
    let project = self.voice.clone();
    for sentence in self.sentences.iter_mut().filter(|sentence| ids.contains(&sentence.id)) {
      let own = &mut sentence.own;
      if change.reset {
        *own = Own::default();
        continue;
      }
      if let Some(voice) = &change.voice {
        own.voice.clone_from(voice);
      }
      if let Some(speed) = change.speed {
        own.speed = speed;
      }
      if let Some(pause) = change.pause_after {
        own.pause_after = pause;
      }
      match change.lock {
        Some(true) if own.locked.is_none() => own.locked = Some(settings_for(&project, own)),
        Some(false) => own.locked = None,
        _ => {}
      }
    }
    // A sentence whose take for its new settings exists plays it at once.
    let keys = self.keys();
    for (sentence, key) in self.sentences.iter_mut().zip(keys) {
      if self.takes.contains_key(&key) {
        sentence.take = Some(key);
      }
    }
    self.updated_ms = now_ms();
  }

  /// Sentences that need rendering: their take is not the one their text and voice call for.
  pub fn out_of_date(&self) -> Vec<(usize, String)> {
    self
      .keys()
      .into_iter()
      .enumerate()
      .filter(|(index, key)| self.sentences[*index].take.as_ref() != Some(key) || !self.takes.contains_key(key))
      .collect()
  }

  /// The takes a fresh Current render would join.
  pub fn render_keys(&self) -> Vec<String> {
    self.sentences.iter().filter_map(|sentence| sentence.take.clone()).collect()
  }

  pub fn render_out_of_date(&self) -> bool {
    self.current_render.as_ref().is_none_or(|current| {
      current.keys != self.render_keys() || (current.pause - self.voice.pause).abs() > f32::EPSILON
    })
  }

  pub fn summary(&self) -> Summary {
    let out_of_date = self.out_of_date().len();
    let duration_ms = self
      .sentences
      .iter()
      .filter_map(|sentence| sentence.take.as_ref().and_then(|key| self.takes.get(key)))
      .map(|take| take.duration_ms)
      .sum();
    Summary {
      id: self.id.clone(),
      title: self.title.clone(),
      updated_ms: self.updated_ms,
      characters: self.script.chars().count(),
      sentence_count: self.sentences.len(),
      out_of_date,
      render_out_of_date: !self.sentences.is_empty() && (out_of_date > 0 || self.render_out_of_date()),
      library_id: self.current_render.as_ref().map(|current| current.library_id),
      duration_ms,
    }
  }

  /// Takes the script and voice as they now are. Sentences keep their ids and takes where
  /// their text is unchanged, matched by text first and then by position.
  pub fn update(&mut self, script: &str, voice: Settings) {
    self.script = script.to_string();
    self.voice = voice;
    if !self.named {
      self.title = names::title(script).map_or_else(|| UNTITLED.into(), |title| first_words(&title));
    }
    let segments = split::split(script);
    self.sentences = reconcile(&self.sentences, &segments, &self.voice, &self.takes);
    // A project-wide change reaches sentences whose take for it already exists, as after undo.
    let keys = self.keys();
    for (sentence, key) in self.sentences.iter_mut().zip(keys) {
      if self.takes.contains_key(&key) {
        sentence.take = Some(key);
      }
    }
    self.updated_ms = now_ms();
  }

  pub fn rename(&mut self, title: &str) -> bool {
    let Some(title) = names::title(title) else { return false };
    self.title = title;
    self.named = true;
    self.updated_ms = now_ms();
    true
  }
}

fn settings_for(project: &Settings, own: &Own) -> Settings {
  if let Some(locked) = &own.locked {
    return locked.clone();
  }
  let mut settings = project.clone();
  if let Some(voice) = &own.voice {
    settings.model.clone_from(&voice.model);
    settings.voice.clone_from(&voice.voice);
  }
  if let Some(speed) = own.speed {
    settings.speed = speed;
  }
  settings
}

/// The opening words of a script, as a title.
fn first_words(title: &str) -> String {
  const WORDS: usize = 6;
  let words: Vec<&str> = title.split_whitespace().collect();
  let short = words.iter().take(WORDS).copied().collect::<Vec<_>>().join(" ");
  let short = short.trim_end_matches([',', ';', ':', '.', '!', '?', '।']).to_string();
  if words.len() > WORDS { format!("{short}…") } else { short }
}

fn reconcile(old: &[Sentence], segments: &[Segment], voice: &Settings, takes: &BTreeMap<String, TakeInfo>) -> Vec<Sentence> {
  let mut used = vec![false; old.len()];
  let mut matched: Vec<Option<usize>> = segments
    .iter()
    .map(|segment| {
      let found = old.iter().enumerate().position(|(index, sentence)| !used[index] && sentence.text == segment.text)?;
      used[found] = true;
      Some(found)
    })
    .collect();
  // An edited sentence takes the place of the unmatched one at its position.
  for (index, slot) in matched.iter_mut().enumerate() {
    if slot.is_none() && index < old.len() && !used[index] {
      used[index] = true;
      *slot = Some(index);
    }
  }
  let mut next = old.iter().map(|sentence| sentence.id).max().map_or(1, |id| id + 1);
  segments
    .iter()
    .zip(matched)
    .map(|(segment, found)| {
      let previous = found.map(|index| &old[index]);
      let id = previous.map_or_else(
        || {
          next += 1;
          next - 1
        },
        |sentence| sentence.id,
      );
      let own = previous.map(|sentence| sentence.own.clone()).unwrap_or_default();
      let key = take_key(&segment.text, &settings_for(voice, &own));
      // A take that already exists is used again, as after undo; otherwise the old one plays until rendered.
      let take = if takes.contains_key(&key) { Some(key.clone()) } else { previous.and_then(|sentence| sentence.take.clone()) };
      let failed = previous.and_then(|sentence| sentence.failed.clone()).filter(|failed| *failed == key);
      Sentence { id, text: segment.text.clone(), paragraph: segment.paragraph, take, own, failed }
    })
    .collect()
}

/// Projects in the app data folder, one folder each.
pub struct Projects {
  dir: PathBuf,
  /// Every change is read, changed and written under this lock, so a render and an edit never undo each other.
  lock: Mutex<()>,
}

/// Project ids are digits, so they are safe as folder names.
fn is_id(id: &str) -> bool {
  !id.is_empty() && id.len() <= 24 && id.chars().all(|c| c.is_ascii_digit())
}

impl Projects {
  pub fn new(dir: PathBuf) -> std::io::Result<Self> {
    fs::create_dir_all(&dir)?;
    Ok(Self { dir, lock: Mutex::new(()) })
  }

  fn folder(&self, id: &str) -> Result<PathBuf, ProjectError> {
    if is_id(id) { Ok(self.dir.join(id)) } else { Err(ProjectError::Missing) }
  }

  pub fn take_path(&self, id: &str, key: &str) -> Result<PathBuf, ProjectError> {
    if !key.chars().all(|c| c.is_ascii_hexdigit()) {
      return Err(ProjectError::Missing);
    }
    Ok(self.folder(id)?.join(TAKES).join(format!("{key}.wav")))
  }

  /// A new project; it is written on its first change.
  pub fn create(&self, script: &str, voice: Settings) -> Result<Project, ProjectError> {
    let _guard = self.lock.lock().map_err(|_| ProjectError::Storage)?;
    let created = now_ms();
    let id = (created..).find(|number| !self.dir.join(number.to_string()).exists()).ok_or(ProjectError::Storage)?;
    let mut project = Project {
      script: String::new(),
      version: VERSION,
      id: id.to_string(),
      title: UNTITLED.into(),
      named: false,
      created_ms: created,
      updated_ms: created,
      voice: voice.clone(),
      sentences: Vec::new(),
      takes: BTreeMap::new(),
      current_render: None,
    };
    project.update(script, voice);
    fs::create_dir_all(self.folder(&project.id)?.join(TAKES))?;
    self.write(&project)?;
    Ok(project)
  }

  pub fn load(&self, id: &str) -> Result<Project, ProjectError> {
    let _guard = self.lock.lock().map_err(|_| ProjectError::Storage)?;
    self.read(id)
  }

  /// Reads, changes and writes a project in one step.
  pub fn change<T>(&self, id: &str, change: impl FnOnce(&mut Project) -> T) -> Result<(Project, T), ProjectError> {
    let _guard = self.lock.lock().map_err(|_| ProjectError::Storage)?;
    let mut project = self.read(id)?;
    let result = change(&mut project);
    self.write(&project)?;
    Ok((project, result))
  }

  /// Newest first. A project that cannot be read is left out.
  pub fn list(&self) -> Vec<Summary> {
    let Ok(_guard) = self.lock.lock() else { return Vec::new() };
    let Ok(entries) = fs::read_dir(&self.dir) else { return Vec::new() };
    let mut list: Vec<Summary> = entries
      .flatten()
      .filter_map(|entry| entry.file_name().into_string().ok())
      .filter(|name| is_id(name))
      .filter_map(|id| self.read(&id).ok())
      .map(|project| project.summary())
      .collect();
    list.sort_by_key(|summary| std::cmp::Reverse(summary.updated_ms));
    list
  }

  /// Deletes a project with its takes.
  pub fn delete(&self, id: &str) -> Result<(), ProjectError> {
    let _guard = self.lock.lock().map_err(|_| ProjectError::Storage)?;
    match fs::remove_dir_all(self.folder(id)?) {
      Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
      _ => Ok(()),
    }
  }

  /// Removes takes no sentence or Current render uses, when the project closes.
  pub fn prune(&self, id: &str) -> Result<(), ProjectError> {
    let folder = self.folder(id)?;
    self.change(id, |project| {
      let mut used: Vec<String> = project.render_keys();
      used.extend(project.current_render.iter().flat_map(|current| current.keys.clone()));
      project.takes.retain(|key, _| used.contains(key));
      let Ok(files) = fs::read_dir(folder.join(TAKES)) else { return };
      for file in files.flatten() {
        let name = file.file_name().to_string_lossy().to_string();
        let key = name.strip_suffix(".wav").unwrap_or(&name);
        if !project.takes.contains_key(key) {
          let _ = fs::remove_file(file.path());
        }
      }
    })?;
    Ok(())
  }

  pub fn last(&self) -> Option<String> {
    let id = fs::read_to_string(self.dir.join(LAST)).ok()?;
    let id = id.trim();
    (is_id(id) && self.folder(id).is_ok_and(|folder| folder.join(FILE).exists() || folder.join(BACKUP).exists()))
      .then(|| id.to_string())
  }

  pub fn set_last(&self, id: Option<&str>) {
    let _ = match id {
      Some(id) if is_id(id) => fs::write(self.dir.join(LAST), id),
      _ => fs::remove_file(self.dir.join(LAST)),
    };
  }

  fn read(&self, id: &str) -> Result<Project, ProjectError> {
    let folder = self.folder(id)?;
    let parse = |path: &Path| fs::read(path).ok().map(|data| serde_json::from_slice::<Project>(&data));
    match parse(&folder.join(FILE)) {
      Some(Ok(project)) => return Ok(project),
      Some(Err(_)) => {
        log::warn!("project {id} is damaged; using the backup");
        let _ = fs::copy(folder.join(FILE), folder.join(DAMAGED));
      }
      None => {}
    }
    match parse(&folder.join(BACKUP)) {
      Some(Ok(project)) => Ok(project),
      _ => Err(ProjectError::Missing),
    }
  }

  /// Written aside and renamed into place, keeping the previous file as the backup.
  fn write(&self, project: &Project) -> Result<(), ProjectError> {
    let folder = self.folder(&project.id)?;
    fs::create_dir_all(folder.join(TAKES))?;
    let data = serde_json::to_vec_pretty(project).map_err(|_| ProjectError::Storage)?;
    let (path, temporary) = (folder.join(FILE), folder.join(TEMPORARY));
    fs::write(&temporary, data)?;
    fs::File::options().write(true).open(&temporary)?.sync_all()?;
    // A damaged file never replaces a good backup.
    if fs::read(&path).ok().is_some_and(|data| serde_json::from_slice::<Project>(&data).is_ok()) {
      fs::rename(&path, folder.join(BACKUP))?;
    }
    Ok(fs::rename(temporary, path)?)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn voice() -> Settings {
    Settings { model: "voice".into(), voice: "af_heart".into(), speed: 1.0, pause: 1.0, steps: 0 }
  }

  fn projects(dir: &tempfile::TempDir) -> Projects {
    Projects::new(dir.path().into()).unwrap()
  }

  /// Pretends every out-of-date sentence was rendered.
  fn render(project: &mut Project) {
    for (index, key) in project.out_of_date() {
      project.takes.insert(key.clone(), TakeInfo { duration_ms: 1000, created_ms: 0, silent: false, peaks: vec![] });
      project.sentences[index].take = Some(key);
    }
  }

  #[test]
  fn keys_follow_what_changes_the_sound() {
    let base = take_key("Hello.", &voice());
    assert_eq!(base, take_key("Hello.", &voice()));
    assert_ne!(base, take_key("Hello!", &voice()));
    assert_ne!(base, take_key("Hello.", &Settings { speed: 1.05, ..voice() }));
    assert_ne!(base, take_key("Hello.", &Settings { voice: "bm_george".into(), ..voice() }));
    assert_ne!(base, take_key("Hello.", &Settings { model: "supertonic-3".into(), ..voice() }));
    // Pause only spaces the joined render.
    assert_eq!(base, take_key("Hello.", &Settings { pause: 3.0, ..voice() }));
  }

  #[test]
  fn editing_one_sentence_leaves_the_others_rendered() {
    let dir = tempfile::tempdir().unwrap();
    let projects = projects(&dir);
    let project = projects.create("One. Two. Three.", voice()).unwrap();
    assert_eq!(project.out_of_date().len(), 3);
    let (project, _) = projects.change(&project.id, render).unwrap();
    let ids: Vec<u64> = project.sentences.iter().map(|sentence| sentence.id).collect();
    let (edited, _) = projects.change(&project.id, |project| project.update("One. Two changed. Three.", voice())).unwrap();
    assert_eq!(edited.out_of_date().iter().map(|(index, _)| *index).collect::<Vec<_>>(), [1]);
    assert_eq!(edited.sentences.iter().map(|sentence| sentence.id).collect::<Vec<_>>(), ids);
    // The edited sentence keeps playing its old take until it renders again.
    assert_eq!(edited.sentences[1].take, project.sentences[1].take);
    // Undo finds the take that already exists.
    let (undone, _) = projects.change(&project.id, |project| project.update("One. Two. Three.", voice())).unwrap();
    assert!(undone.out_of_date().is_empty());
  }

  #[test]
  fn reordering_and_inserting_keep_takes() {
    let mut project = projects(&tempfile::tempdir().unwrap()).create("A one. B two. C three.", voice()).unwrap();
    render(&mut project);
    let before: Vec<(String, u64)> = project.sentences.iter().map(|s| (s.text.clone(), s.id)).collect();
    project.update("C three. New one. A one. B two.", voice());
    assert_eq!(project.out_of_date().iter().map(|(index, _)| *index).collect::<Vec<_>>(), [1]);
    let id_of = |text: &str| project.sentences.iter().find(|s| s.text == text).unwrap().id;
    for (text, id) in before {
      assert_eq!(id_of(&text), id);
    }
    assert!(project.sentences.iter().map(|s| s.id).collect::<std::collections::HashSet<_>>().len() == 4);
  }

  #[test]
  fn voice_changes_mark_every_sentence() {
    let mut project = projects(&tempfile::tempdir().unwrap()).create("One. Two.", voice()).unwrap();
    render(&mut project);
    project.current_render = Some(CurrentRender { library_id: 1, keys: project.render_keys(), pause: 1.0, spans: vec![] });
    assert!(!project.summary().render_out_of_date);
    let script = project.script.clone();
    project.update(&script, Settings { pause: 2.0, ..voice() });
    // A new pause joins again without rendering.
    assert!(project.out_of_date().is_empty() && project.summary().render_out_of_date);
    project.update(&script, Settings { speed: 1.2, ..voice() });
    assert_eq!(project.out_of_date().len(), 2);
  }

  #[test]
  fn own_settings_and_locks() {
    let mut project = projects(&tempfile::tempdir().unwrap()).create("One. Two. Three.", voice()).unwrap();
    render(&mut project);
    let ids: Vec<u64> = project.sentences.iter().map(|sentence| sentence.id).collect();
    let george = OwnVoice { model: "voice".into(), voice: "bm_george".into() };
    project.change_own(&ids[..1], &OwnChange { voice: Some(Some(george)), ..Default::default() });
    assert_eq!(project.out_of_date().iter().map(|(index, _)| *index).collect::<Vec<_>>(), [0]);
    // Pause after is a join, never a render.
    project.change_own(&ids[1..2], &OwnChange { pause_after: Some(Some(0.5)), ..Default::default() });
    assert_eq!(project.out_of_date().len(), 1);
    render(&mut project);
    project.change_own(&ids[2..], &OwnChange { lock: Some(true), ..Default::default() });
    let script = project.script.clone();
    project.update(&script, Settings { speed: 1.2, ..voice() });
    // The locked sentence and the one with its own voice keep their audio... except speed reaches the own-voice one.
    let stale: Vec<usize> = project.out_of_date().iter().map(|(index, _)| *index).collect();
    assert_eq!(stale, [0, 1]);
    // Own settings survive an edit of the text.
    project.update("One changed. Two. Three.", Settings { speed: 1.2, ..voice() });
    assert!(project.sentences[0].own.voice.is_some() && project.sentences[2].own.locked.is_some());
    // Undoing the project change finds the takes again.
    project.update(&script, voice());
    project.change_own(&ids, &OwnChange { reset: true, ..Default::default() });
    assert!(project.sentences.iter().all(|sentence| sentence.own.is_empty()));
    assert!(project.out_of_date().is_empty());
  }

  #[test]
  fn failed_sentences_wait_for_retry() {
    let mut project = projects(&tempfile::tempdir().unwrap()).create("One. Two.", voice()).unwrap();
    let (_, key) = project.out_of_date()[0].clone();
    let id = project.sentences[0].id;
    project.mark_failed(id, &key);
    assert_eq!(project.to_render().len(), 1);
    assert_eq!(project.out_of_date().len(), 2);
    project.retry(&[]);
    assert_eq!(project.to_render().len(), 2);
    let change: OwnChange = serde_json::from_str(r#"{"voice":null,"speed":1.1}"#).unwrap();
    assert_eq!((change.voice, change.speed, change.pause_after), (Some(None), Some(Some(1.1)), None));
  }

  #[test]
  fn titles_follow_the_script_until_renamed() {
    let mut project = projects(&tempfile::tempdir().unwrap()).create("", voice()).unwrap();
    assert_eq!(project.title, UNTITLED);
    project.update("Welcome back to the morning show, everyone. Today", voice());
    assert_eq!(project.title, "Welcome back to the morning show…");
    assert!(project.rename("Intro"));
    project.update("Something else.", voice());
    assert_eq!(project.title, "Intro");
    assert!(!project.rename("   "));
  }

  #[test]
  fn survives_a_damaged_file_and_lists_newest_first() {
    let dir = tempfile::tempdir().unwrap();
    let projects = projects(&dir);
    let first = projects.create("First.", voice()).unwrap();
    projects.change(&first.id, |project| project.update("First, edited.", voice())).unwrap();
    let second = projects.create("Second.", voice()).unwrap();
    projects.change(&second.id, |project| project.updated_ms += 10).unwrap();
    assert_eq!(projects.list().iter().map(|summary| summary.id.clone()).collect::<Vec<_>>(), [second.id.clone(), first.id.clone()]);
    let file = dir.path().join(&first.id).join(FILE);
    fs::write(&file, "{\"script\":\"First, edited.\", broken").unwrap();
    // The backup is one save behind; the damaged file is kept for recovery by hand.
    assert_eq!(projects.load(&first.id).unwrap().script, "First.");
    assert!(dir.path().join(&first.id).join(DAMAGED).exists());
    projects.delete(&first.id).unwrap();
    assert_eq!(projects.load(&first.id), Err(ProjectError::Missing));
    assert_eq!(projects.load("../x"), Err(ProjectError::Missing));
  }

  #[test]
  fn prunes_unused_takes() {
    let dir = tempfile::tempdir().unwrap();
    let projects = projects(&dir);
    let project = projects.create("Keep. Drop.", voice()).unwrap();
    let (project, _) = projects.change(&project.id, render).unwrap();
    for key in project.takes.keys() {
      fs::write(projects.take_path(&project.id, key).unwrap(), "x").unwrap();
    }
    projects.change(&project.id, |project| project.update("Keep.", voice())).unwrap();
    projects.prune(&project.id).unwrap();
    let left = projects.load(&project.id).unwrap();
    assert_eq!(left.takes.len(), 1);
    assert_eq!(fs::read_dir(dir.path().join(&project.id).join(TAKES)).unwrap().count(), 1);
    assert!(projects.take_path(&project.id, "../x").is_err());
  }
}
