use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::speakers::Speaker;
use crate::voice::delivery::Delivery;
use super::split::{self, Segment};
use super::words::{self, Rule, Words};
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
/// Takes kept per sentence besides the one in use, kept ones and those a version uses.
const RECENT_TAKES: usize = 10;
/// Versions kept besides exported ones.
const RECENT_VERSIONS: usize = 20;
/// Speeds closer than this are the same speed.
const SAME_SPEED: f32 = 0.004;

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
  /// How a sentence is said, for expressive voices; the project itself has none.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub delivery: Option<Delivery>,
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
  /// Every take it has had, the one used most recently last.
  #[serde(default)]
  pub history: Vec<String>,
  /// Who says it, once the project has speakers.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub speaker: Option<u32>,
  /// The text it had when the listening check's flag was marked OK; it is flagged again only after an edit.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub fine: Option<String>,
}

impl Sentence {
  /// What the listening check found in the take it plays, unless marked OK for this text.
  pub fn flag<'a>(&self, takes: &'a BTreeMap<String, TakeInfo>) -> Option<&'a crate::listening::Heard> {
    let heard = takes.get(self.take.as_ref()?)?.heard.as_ref()?;
    (heard.is_flagged() && self.fine.as_deref() != Some(self.text.as_str())).then_some(heard)
  }

  /// Plays this take and remembers it as the latest choice.
  fn set_take(&mut self, key: String) {
    self.history.retain(|other| *other != key);
    self.history.push(key.clone());
    self.take = Some(key);
  }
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
  /// How it is said, for expressive voices; kept through a lock.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub delivery: Option<Delivery>,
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
  /// `Some(None)` returns to the natural reading.
  #[serde(deserialize_with = "present")]
  pub delivery: Option<Option<Delivery>>,
  /// Clears everything, back to the project's settings.
  pub reset: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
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
  /// The key its text and settings call for; empty when it is that key. Other readings of
  /// the same text and settings share it.
  #[serde(default, skip_serializing_if = "String::is_empty")]
  pub base: String,
  /// Which reading it is: 0 for the first, then one more for each New take.
  #[serde(default)]
  pub run: u32,
  /// What it says and how, to label it and to use it again.
  #[serde(default)]
  pub text: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub settings: Option<Settings>,
  /// Marked Keep, so tidying never removes it.
  #[serde(default)]
  pub keep: bool,
  /// What the listening check heard in it.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub heard: Option<crate::listening::Heard>,
  /// The conversation window it was cut from, in Natural conversation.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub window: Option<Window>,
}

/// Sentences spoken together in one pass and cut apart afterwards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
  /// Shared by every take cut from the same pass.
  pub id: String,
  /// The first and last sentence it covered.
  pub first: u64,
  pub last: u64,
}

/// The text and settings a take is a reading of.
fn base_of<'a>(takes: &'a BTreeMap<String, TakeInfo>, key: &'a str) -> Option<&'a str> {
  takes.get(key).map(|take| if take.base.is_empty() { key } else { take.base.as_str() })
}

/// The take a sentence plays for this text and settings: the reading it chose last, else the first.
fn resolve(takes: &BTreeMap<String, TakeInfo>, history: &[String], base: &str) -> Option<String> {
  history
    .iter()
    .rev()
    .find(|key| base_of(takes, key) == Some(base))
    .cloned()
    .or_else(|| takes.contains_key(base).then(|| base.to_string()))
}

/// Another reading of the same text and settings has its own key, so its own file.
pub fn run_key(base: &str, run: u32) -> String {
  if run == 0 {
    return base.to_string();
  }
  hex::encode(Sha256::digest(format!("{base}:{run}").as_bytes()))
}

/// A sentence as a version recorded it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
  pub id: u64,
  pub text: String,
  pub paragraph: bool,
  pub take: Option<String>,
  #[serde(default)]
  pub own: Own,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub speaker: Option<u32>,
}

/// What changed since the version before, to label it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Change {
  First,
  Edited { count: usize },
  Voice { model: String, voice: String },
  Speed { speed: f32 },
  Takes { count: usize },
  Settings,
  Restored { from_ms: u64 },
  Exported { format: String },
}

/// The whole project at one moment: its script and the take each sentence played.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
  pub id: u64,
  pub created_ms: u64,
  pub change: Change,
  /// Exported versions are always kept.
  #[serde(default)]
  pub exported: bool,
  pub script: String,
  pub voice: Settings,
  pub sentences: Vec<Kept>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub speakers: Vec<Speaker>,
}

impl Version {
  /// Same audio: the same takes, joined the same way.
  fn sounds_like(&self, other: &Self) -> bool {
    let joins = |version: &Self| {
      version.sentences.iter().map(|kept| (kept.take.clone(), kept.paragraph, kept.own.pause_after, kept.speaker)).collect::<Vec<_>>()
    };
    self.script == other.script
      && (self.voice.pause - other.voice.pause).abs() <= f32::EPSILON
      && joins(self) == joins(other)
  }

  /// What changed from `before` to this one.
  fn change_from(&self, before: &Self) -> Change {
    let (old, new) = (&before.voice, &self.voice);
    if old.model != new.model || old.voice != new.voice {
      return Change::Voice { model: new.model.clone(), voice: new.voice.clone() };
    }
    if (old.speed - new.speed).abs() > SAME_SPEED {
      return Change::Speed { speed: new.speed };
    }
    let earlier = |kept: &Kept| before.sentences.iter().find(|other| other.id == kept.id);
    if self.script != before.script {
      let added = self.sentences.iter().filter(|kept| earlier(kept).is_none_or(|other| other.text != kept.text)).count();
      let removed = before.sentences.iter().filter(|kept| !self.sentences.iter().any(|other| other.id == kept.id)).count();
      return Change::Edited { count: (added + removed).max(1) };
    }
    let count = self.sentences.iter().filter(|kept| earlier(kept).is_none_or(|other| other.take != kept.take)).count();
    if count > 0 { Change::Takes { count } } else { Change::Settings }
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentRender {
  pub library_id: u64,
  /// The takes it was joined from, in order, and the pause it used.
  pub keys: Vec<String>,
  pub pause: f32,
  /// Sentences that started a turn when it was joined.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub turns: Vec<u64>,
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
  /// Oldest first.
  #[serde(default)]
  pub versions: Vec<Version>,
  /// Words said another way in this project; they win over words for every project.
  #[serde(default)]
  pub words: Vec<Rule>,
  /// Headings of an imported script, kept as chapter markers for export.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub chapters: Vec<String>,
  /// The choices of the last export, offered again next time.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub export: Option<crate::export::ExportChoices>,
  /// Named voices for dialogue; none for a single voice.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub speakers: Vec<Speaker>,
  /// The offer to set up speakers was answered, so it is not shown again.
  #[serde(default)]
  pub dialogue_dismissed: bool,
  #[serde(default)]
  pub mode: Mode,
  /// Speakers' lines are spoken together as a conversation rather than one sentence at a time.
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub natural: bool,
  /// Words said another way in every project, read with the project and never saved in it.
  #[serde(skip)]
  pub common: Vec<Rule>,
}

/// How a project is edited: a plain script in one voice, or the studio with chapters, speakers and takes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
  Quick,
  /// Projects made before modes existed open here, with everything they had.
  #[default]
  Studio,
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
  pub mode: Mode,
  pub chapter_count: usize,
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
  // Only sentences with a delivery add it, so every other key stays as it was.
  let fields = match &voice.delivery {
    None => serde_json::json!([text, voice.model, files, voice.voice, speed, voice.steps]),
    Some(delivery) => serde_json::json!([text, voice.model, files, voice.voice, speed, voice.steps, delivery]),
  };
  hash.update(fields.to_string().as_bytes());
  hex::encode(hash.finalize())
}

impl Project {
  /// The settings a sentence is spoken with: locked ones, else its own over its speaker's over the project's.
  pub fn settings_of(&self, sentence: &Sentence) -> Settings {
    settings_for(&self.voice_of(sentence.speaker), &sentence.own)
  }

  /// The key each sentence's audio should have now. In Natural conversation, unlocked sentences
  /// call for audio from a conversation, so their keys differ from a sentence spoken alone.
  pub fn keys(&self) -> Vec<String> {
    let conversation = self.in_conversation().then(super::conversation::model_files);
    self
      .sentences
      .iter()
      .map(|sentence| {
        let key = take_key(&self.spoken(&sentence.text), &self.settings_of(sentence));
        let Some(files) = &conversation else { return key };
        let natural = super::conversation::natural_key(&key, files);
        // A locked line keeps the audio it has, whether it came from the conversation or not.
        let playing = sentence.take.as_deref().and_then(|take| base_of(&self.takes, take));
        if sentence.own.locked.is_none() || playing == Some(natural.as_str()) { natural } else { key }
      })
      .collect()
  }

  /// Natural conversation is on and the project has speakers to converse.
  pub fn in_conversation(&self) -> bool {
    self.natural && self.speakers.len() >= 2
  }

  /// What a sentence starts, which sets the gap before it. A sentence cut from the same
  /// conversation window as the one before keeps the timing the conversation gave it.
  pub fn start_of(&self, index: usize, turns: &[u64]) -> super::render::Start {
    let sentence = &self.sentences[index];
    let window = |sentence: &Sentence| self.takes.get(sentence.take.as_ref()?)?.window.as_ref().map(|window| &window.id);
    if index > 0 && window(sentence).is_some() && window(sentence) == window(&self.sentences[index - 1]) {
      return super::render::Start::Flowing;
    }
    super::render::Start::of(sentence.paragraph, turns.contains(&sentence.id))
  }

  /// A sentence as the voice is asked to say it, with the project's words and then everyone's.
  pub fn spoken(&self, text: &str) -> String {
    words::apply(text, &[&self.words, &self.common])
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
        let chosen = resolve(&self.takes, &sentence.history, &current).unwrap_or(current);
        sentence.set_take(chosen);
        sentence.failed = None;
      }
    }
  }

  /// Plays the take each sentence chose for its text and settings now, where one exists.
  pub fn follow_takes(&mut self) {
    let keys = self.keys();
    for (sentence, key) in self.sentences.iter_mut().zip(keys) {
      if let Some(chosen) = resolve(&self.takes, &sentence.history, &key) {
        sentence.set_take(chosen);
      }
    }
  }

  /// The next reading of these text and settings.
  pub fn next_run(&self, base: &str) -> u32 {
    self.takes.iter().filter(|(key, _)| base_of(&self.takes, key) == Some(base)).map(|(_, take)| take.run + 1).max().unwrap_or(0)
  }

  /// Adds a new take of a sentence; `play` makes it the one in use.
  pub fn add_take(&mut self, id: u64, key: &str, info: TakeInfo, play: bool) {
    self.takes.insert(key.to_string(), info);
    let Some(sentence) = self.sentences.iter_mut().find(|sentence| sentence.id == id) else { return };
    if play || sentence.take.is_none() {
      sentence.set_take(key.to_string());
      sentence.failed = None;
    } else if !sentence.history.iter().any(|other| other == key) {
      // Earliest in the history, so it never replaces the reading chosen last.
      sentence.history.insert(0, key.to_string());
    }
  }

  /// A sentence's takes that still exist, oldest first.
  pub fn takes_of(&self, id: u64) -> Vec<(&str, &TakeInfo)> {
    let Some(sentence) = self.sentences.iter().find(|sentence| sentence.id == id) else { return Vec::new() };
    let mut list: Vec<(&str, &TakeInfo)> =
      sentence.history.iter().filter_map(|key| self.takes.get_key_value(key)).map(|(key, take)| (key.as_str(), take)).collect();
    list.sort_by_key(|(_, take)| take.created_ms);
    list
  }

  /// Plays one of a sentence's takes. A take made with other settings brings them back for this
  /// sentence, so it stays up to date; one with other text needs that text back in the script.
  pub fn choose(&mut self, id: u64, key: &str) -> bool {
    let Some(info) = self.takes.get(key).cloned() else { return false };
    let speaker = self.sentences.iter().find(|sentence| sentence.id == id).and_then(|sentence| sentence.speaker);
    let project = self.voice_of(speaker);
    let Some(sentence) = self.sentences.iter_mut().find(|sentence| sentence.id == id) else { return false };
    if !sentence.history.iter().any(|other| other == key) {
      return false;
    }
    if let Some(settings) = &info.settings {
      let own = &mut sentence.own;
      // An earlier take brings back the delivery it was said with, so a delivery is undone by choosing it.
      own.delivery.clone_from(&settings.delivery);
      if own.locked.is_some() {
        own.locked = Some(Settings { pause: project.pause, ..settings.clone() });
      } else {
        let same_voice = settings.model == project.model && settings.voice == project.voice;
        own.voice = (!same_voice).then(|| OwnVoice { model: settings.model.clone(), voice: settings.voice.clone() });
        own.speed = ((settings.speed - project.speed).abs() > SAME_SPEED).then_some(settings.speed);
        // Settings only the project has, such as steps, are kept by locking the sentence.
        let now = settings_for(&project, own);
        let same = now.model == settings.model
          && now.voice == settings.voice
          && (now.speed - settings.speed).abs() <= SAME_SPEED
          && now.steps == settings.steps;
        if !same {
          own.locked = Some(Settings { pause: project.pause, ..settings.clone() });
        }
      }
    }
    sentence.set_take(key.to_string());
    sentence.failed = None;
    self.updated_ms = now_ms();
    true
  }

  /// Forgets a take of a sentence. The one in use stays.
  pub fn remove_take(&mut self, id: u64, key: &str) -> bool {
    let Some(sentence) = self.sentences.iter_mut().find(|sentence| sentence.id == id) else { return false };
    if sentence.take.as_deref() == Some(key) {
      return false;
    }
    sentence.history.retain(|other| other != key);
    if let Some(take) = self.takes.get_mut(key) {
      take.keep = false;
    }
    true
  }

  pub fn keep_take(&mut self, key: &str, keep: bool) -> bool {
    self.takes.get_mut(key).map(|take| take.keep = keep).is_some()
  }

  fn snapshot(&self, change: Change) -> Version {
    let sentences = self
      .sentences
      .iter()
      .map(|sentence| Kept {
        id: sentence.id,
        text: sentence.text.clone(),
        paragraph: sentence.paragraph,
        take: sentence.take.clone(),
        own: sentence.own.clone(),
        speaker: sentence.speaker,
      })
      .collect();
    let id = self.versions.iter().map(|version| version.id + 1).max().unwrap_or(1);
    let speakers = self.speakers.clone();
    Version { id, created_ms: now_ms(), change, exported: false, script: self.script.clone(), voice: self.voice.clone(), sentences, speakers }
  }

  /// Records the project as it sounds now, unless the latest version already does.
  /// `change` labels it; without one it is worked out from the version before.
  pub fn save_version(&mut self, change: Option<Change>) -> bool {
    if self.sentences.is_empty() {
      return false;
    }
    let mut version = self.snapshot(Change::First);
    let latest = self.versions.last();
    if latest.is_some_and(|latest| latest.sounds_like(&version)) {
      return false;
    }
    version.change = change.unwrap_or_else(|| latest.map_or(Change::First, |latest| version.change_from(latest)));
    self.versions.push(version);
    let recent = self.versions.iter().filter(|version| !version.exported).count().saturating_sub(RECENT_VERSIONS);
    let mut dropped = 0;
    self.versions.retain(|version| {
      let drop = !version.exported && dropped < recent;
      dropped += usize::from(drop);
      !drop
    });
    true
  }

  /// Records an export as a version that is always kept, unless the latest version is the same export.
  pub fn record_export(&mut self, format: &str) {
    if self.sentences.is_empty() {
      return;
    }
    let change = Change::Exported { format: format.to_string() };
    let mut version = self.snapshot(change.clone());
    version.exported = true;
    if self.versions.last().is_some_and(|latest| latest.change == change && latest.sounds_like(&version)) {
      return;
    }
    self.versions.push(version);
  }

  /// Where each chapter starts: the first paragraph at or after the last chapter whose text is its heading.
  pub fn chapter_starts(&self) -> Vec<(usize, String)> {
    let mut starts = Vec::new();
    let mut from = 0;
    for heading in &self.chapters {
      let found = self.sentences[from.min(self.sentences.len())..]
        .iter()
        .position(|sentence| sentence.paragraph && sentence.text.trim() == heading.trim());
      if let Some(offset) = found {
        starts.push((from + offset, heading.clone()));
        from += offset + 1;
      }
    }
    starts
  }

  /// Brings back a version as a new one; the project as it was is recorded first, so nothing is lost.
  pub fn restore(&mut self, id: u64) -> bool {
    let Some(version) = self.versions.iter().find(|version| version.id == id).cloned() else { return false };
    self.save_version(None);
    self.speakers.clone_from(&version.speakers);
    self.update(&version.script, version.voice.clone());
    for (sentence, kept) in self.sentences.iter_mut().zip(&version.sentences) {
      sentence.speaker = kept.speaker;
      sentence.own = kept.own.clone();
      sentence.failed = None;
      if let Some(key) = kept.take.clone().filter(|key| self.takes.contains_key(key)) {
        sentence.set_take(key);
      }
    }
    self.save_version(Some(Change::Restored { from_ms: version.created_ms }));
    true
  }

  /// Removes takes no sentence, render or version needs: beyond the newest ten of each sentence,
  /// oldest first, except the one in use and kept ones.
  pub fn tidy(&mut self) {
    let mut needed: BTreeSet<String> = self.render_keys().into_iter().collect();
    needed.extend(self.current_render.iter().flat_map(|current| current.keys.clone()));
    needed.extend(self.versions.iter().flat_map(|version| version.sentences.iter().filter_map(|kept| kept.take.clone())));
    needed.extend(self.takes.iter().filter(|(_, take)| take.keep).map(|(key, _)| key.clone()));
    let takes = &self.takes;
    for sentence in &mut self.sentences {
      sentence.history.retain(|key| takes.contains_key(key));
      let mut recent: Vec<&String> = sentence.history.iter().filter(|key| !needed.contains(*key)).collect();
      recent.sort_by_key(|key| std::cmp::Reverse(takes.get(*key).map_or(0, |take| take.created_ms)));
      let keep: BTreeSet<String> = recent.into_iter().take(RECENT_TAKES).cloned().collect();
      sentence.history.retain(|key| needed.contains(key) || keep.contains(key));
    }
    let mut used = needed;
    used.extend(self.sentences.iter().flat_map(|sentence| sentence.history.clone()));
    self.takes.retain(|key, _| used.contains(key));
  }

  /// Files from before takes had histories: each sentence's take starts its history.
  fn migrate(&mut self) {
    for sentence in &mut self.sentences {
      if let Some(key) = sentence.take.clone().filter(|key| !sentence.history.contains(key)) {
        sentence.history.push(key);
      }
    }
  }

  /// Changes the own settings of the sentences with these ids.
  pub fn change_own(&mut self, ids: &[u64], change: &OwnChange) {
    let bases: Vec<Settings> = self.sentences.iter().map(|sentence| self.voice_of(sentence.speaker)).collect();
    for (sentence, project) in self.sentences.iter_mut().zip(bases).filter(|(sentence, _)| ids.contains(&sentence.id)) {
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
      if let Some(delivery) = &change.delivery {
        own.delivery.clone_from(delivery);
      }
      match change.lock {
        Some(true) if own.locked.is_none() => own.locked = Some(settings_for(&project, own)),
        Some(false) => own.locked = None,
        _ => {}
      }
    }
    // A sentence whose take for its new settings exists plays it at once.
    self.follow_takes();
    self.updated_ms = now_ms();
  }

  /// Sentences that need rendering: their take is not a reading of what their text and voice call for.
  pub fn out_of_date(&self) -> Vec<(usize, String)> {
    self
      .keys()
      .into_iter()
      .enumerate()
      .filter(|(index, key)| {
        self.sentences[*index].take.as_deref().and_then(|take| base_of(&self.takes, take)) != Some(key.as_str())
      })
      .collect()
  }

  /// The takes a fresh Current render would join.
  pub fn render_keys(&self) -> Vec<String> {
    self.sentences.iter().filter_map(|sentence| sentence.take.clone()).collect()
  }

  pub fn render_out_of_date(&self) -> bool {
    self.current_render.as_ref().is_none_or(|current| {
      current.keys != self.render_keys()
        || (current.pause - self.voice.pause).abs() > f32::EPSILON
        || current.turns != self.turns()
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
      mode: self.mode,
      chapter_count: self.chapters.len(),
    }
  }

  /// Names the project after its opening words until it is renamed; a heading on top is passed over.
  pub fn retitle(&mut self) {
    if !self.named {
      let opening = opening(&self.script, &self.chapters);
      self.title = opening.as_deref().and_then(names::title).map_or_else(|| UNTITLED.into(), |title| first_words(&title));
    }
  }

  /// Takes the script and voice as they now are. Sentences keep their ids and takes where
  /// their text is unchanged, matched by text first and then by position.
  pub fn update(&mut self, script: &str, voice: Settings) {
    self.script = script.to_string();
    self.voice = voice;
    self.retitle();
    let segments = split::split(script);
    let spoken = |text: &str| self.spoken(text);
    let voice_of = |speaker: Option<u32>| self.voice_of(speaker);
    let sentences = reconcile(&self.sentences, &segments, voice_of, &self.takes, spoken);
    self.sentences = sentences;
    self.assign_speakers();
    // A project-wide change reaches sentences whose take for it already exists, as after undo.
    self.follow_takes();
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
  let mut settings = if let Some(locked) = &own.locked {
    locked.clone()
  } else {
    let mut settings = project.clone();
    if let Some(voice) = &own.voice {
      settings.model.clone_from(&voice.model);
      settings.voice.clone_from(&voice.voice);
    }
    if let Some(speed) = own.speed {
      settings.speed = speed;
    }
    settings
  };
  // A delivery applies only where the voice can say it.
  let model = manifest::find(&settings.model);
  settings.delivery = own.delivery.as_ref().zip(model).and_then(|(delivery, model)| delivery.for_model(model));
  settings
}

/// The opening words of a script, as a title.
/// The first paragraph that is not a chapter heading, as one line; a script of headings alone gives its first.
fn opening(script: &str, chapters: &[String]) -> Option<String> {
  let mut lines: Vec<&str> = Vec::new();
  let mut first = None;
  for line in script.lines().map(str::trim).chain(std::iter::once("")) {
    if !line.is_empty() {
      lines.push(line);
      continue;
    }
    if lines.is_empty() {
      continue;
    }
    let paragraph = lines.join(" ");
    lines.clear();
    if !chapters.contains(&paragraph) {
      return Some(paragraph);
    }
    first.get_or_insert(paragraph);
  }
  first
}

fn first_words(title: &str) -> String {
  const WORDS: usize = 6;
  let words: Vec<&str> = title.split_whitespace().collect();
  let short = words.iter().take(WORDS).copied().collect::<Vec<_>>().join(" ");
  let short = short.trim_end_matches([',', ';', ':', '.', '!', '?', '।']).to_string();
  if words.len() > WORDS { format!("{short}…") } else { short }
}

fn reconcile(
  old: &[Sentence],
  segments: &[Segment],
  voice_of: impl Fn(Option<u32>) -> Settings,
  takes: &BTreeMap<String, TakeInfo>,
  spoken: impl Fn(&str) -> String,
) -> Vec<Sentence> {
  let mut used = vec![false; old.len()];
  // Sentences by text, in order, so long scripts match in one pass.
  let mut by_text: HashMap<&str, VecDeque<usize>> = HashMap::new();
  for (index, sentence) in old.iter().enumerate() {
    by_text.entry(sentence.text.as_str()).or_default().push_back(index);
  }
  let mut matched: Vec<Option<usize>> = segments
    .iter()
    .map(|segment| {
      let found = by_text.get_mut(segment.text.as_str())?.pop_front()?;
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
  // A new sentence is said by whoever said the one before it.
  let mut last_speaker = None;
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
      let history = previous.map(|sentence| sentence.history.clone()).unwrap_or_default();
      let speaker = previous.map_or(last_speaker, |sentence| sentence.speaker);
      last_speaker = speaker;
      let key = take_key(&spoken(&segment.text), &settings_for(&voice_of(speaker), &own));
      let failed = previous.and_then(|sentence| sentence.failed.clone()).filter(|failed| *failed == key);
      let take = previous.and_then(|sentence| sentence.take.clone());
      let paragraph = segment.paragraph;
      // An OK stays with the text it was given for, so an edit lets the sentence be flagged again.
      let fine = previous.and_then(|sentence| sentence.fine.clone());
      let mut sentence = Sentence { id, text: segment.text.clone(), paragraph, take, own, failed, history, speaker, fine };
      // A take that already exists is used again, as after undo; otherwise the old one plays until rendered.
      if let Some(chosen) = resolve(takes, &sentence.history, &key) {
        sentence.set_take(chosen);
      }
      sentence
    })
    .collect()
}

/// Projects in the app data folder, one folder each.
pub struct Projects {
  dir: PathBuf,
  /// Words for every project.
  pub words: Words,
  /// Every change is read, changed and written under this lock, so a render and an edit never undo each other.
  lock: Mutex<()>,
}

/// Project ids are digits, so they are safe as folder names.
fn is_id(id: &str) -> bool {
  !id.is_empty() && id.len() <= 24 && id.chars().all(|c| c.is_ascii_digit())
}

impl Projects {
  /// Projects in `dir`; words for every project in `words`.
  pub fn new(dir: PathBuf, words: PathBuf) -> std::io::Result<Self> {
    fs::create_dir_all(&dir)?;
    Ok(Self { dir, words: Words::new(words), lock: Mutex::new(()) })
  }

  fn folder(&self, id: &str) -> Result<PathBuf, ProjectError> {
    if is_id(id) { Ok(self.dir.join(id)) } else { Err(ProjectError::Missing) }
  }

  /// Where a long project keeps its chapters joined.
  pub fn joins_path(&self, id: &str) -> Result<PathBuf, ProjectError> {
    Ok(self.folder(id)?.join("joins"))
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
      versions: Vec::new(),
      words: Vec::new(),
      chapters: Vec::new(),
      export: None,
      speakers: Vec::new(),
      dialogue_dismissed: false,
      mode: Mode::default(),
      natural: false,
      common: self.words.load(),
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

  /// Removes takes nothing needs any more, when the project closes or opens.
  pub fn prune(&self, id: &str) -> Result<(), ProjectError> {
    let folder = self.folder(id)?;
    self.change(id, |project| {
      project.tidy();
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
    let parse = |path: &Path| {
      fs::read(path).ok().map(|data| {
        serde_json::from_slice::<Project>(&data).map(|mut project| {
          project.migrate();
          project.common = self.words.load();
          project
        })
      })
    };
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
    // Compact, since long projects are written after every sentence.
    let data = serde_json::to_vec(project).map_err(|_| ProjectError::Storage)?;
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
    Settings { model: "voice".into(), voice: "af_heart".into(), speed: 1.0, pause: 1.0, steps: 0, delivery: None }
  }

  fn projects(dir: &tempfile::TempDir) -> Projects {
    Projects::new(dir.path().into(), dir.path().into()).unwrap()
  }

  /// Pretends every out-of-date sentence was rendered.
  fn render(project: &mut Project) {
    for (index, key) in project.out_of_date() {
      project.takes.insert(key.clone(), TakeInfo { duration_ms: 1000, text: project.sentences[index].text.clone(), ..Default::default() });
      project.sentences[index].set_take(key);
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
  fn projects_keep_their_mode_and_older_ones_open_in_the_studio() {
    let dir = tempfile::tempdir().unwrap();
    let projects = projects(&dir);
    let project = projects.create("One. Two.", voice()).unwrap();
    assert_eq!(project.mode, Mode::Studio);
    projects.change(&project.id, |project| project.mode = Mode::Quick).unwrap();
    assert_eq!(projects.load(&project.id).unwrap().mode, Mode::Quick);
    assert_eq!(projects.load(&project.id).unwrap().summary().mode, Mode::Quick);
    // A project saved before modes existed has no `mode` and opens in the studio.
    let file = dir.path().join(&project.id).join(FILE);
    let mut json: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    json.as_object_mut().unwrap().remove("mode");
    fs::write(&file, serde_json::to_vec(&json).unwrap()).unwrap();
    assert_eq!(projects.load(&project.id).unwrap().mode, Mode::Studio);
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
    project.current_render = Some(CurrentRender { library_id: 1, keys: project.render_keys(), pause: 1.0, turns: vec![], spans: vec![] });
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
  fn words_change_only_sentences_that_have_them() {
    let dir = tempfile::tempdir().unwrap();
    let projects = projects(&dir);
    let project = projects.create("Try VoxMelody today. Nothing else.", voice()).unwrap();
    let (project, _) = projects.change(&project.id, render).unwrap();
    let rule = Rule { word: "voxmelody".into(), say: "Vox Melody".into(), match_case: false };
    projects.words.change(|list| words::put(list, rule.clone())).unwrap();
    // Words for every project reach it when it is read.
    let changed = projects.load(&project.id).unwrap();
    assert_eq!(changed.out_of_date().iter().map(|(index, _)| *index).collect::<Vec<_>>(), [0]);
    assert_eq!(changed.spoken("Try VoxMelody today."), "Try Vox Melody today.");
    // A project's own word wins; removing it goes back to the take that exists.
    let (mut own, _) = projects
      .change(&project.id, |project| project.words.push(Rule { say: "Voxmelodee".into(), ..rule.clone() }))
      .unwrap();
    assert_eq!(own.spoken("VoxMelody"), "Voxmelodee");
    projects.words.change(Vec::clear).unwrap();
    own.common.clear();
    own.words.clear();
    own.follow_takes();
    assert!(own.out_of_date().is_empty());
  }

  #[test]
  fn titles_follow_the_script_until_renamed() {
    let mut project = projects(&tempfile::tempdir().unwrap()).create("", voice()).unwrap();
    assert_eq!(project.title, UNTITLED);
    project.update("Welcome back to the morning show, everyone. Today", voice());
    assert_eq!(project.title, "Welcome back to the morning show…");
    // A heading on top is passed over once it is a chapter; a book is named by its title line.
    project.update("Chapter 1

The harbour was quiet.", voice());
    assert_eq!(project.title, "Chapter 1");
    project.chapters = vec!["Chapter 1".into()];
    project.retitle();
    assert_eq!(project.title, "The harbour was quiet");
    project.update("The Long Road

Chapter 1

While the town slept.", voice());
    assert_eq!(project.title, "The Long Road");
    project.update("Chapter 1", voice());
    assert_eq!(project.title, "Chapter 1");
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

  fn new_take(project: &mut Project, index: usize, play: bool, created_ms: u64) -> String {
    let base = project.keys()[index].clone();
    let run = project.next_run(&base);
    let key = run_key(&base, run);
    let text = project.sentences[index].text.clone();
    let info = TakeInfo { duration_ms: 900, created_ms, base: base.clone(), run, text, ..Default::default() };
    let id = project.sentences[index].id;
    project.add_take(id, &key, info, play);
    key
  }

  #[test]
  fn new_takes_are_readings_of_the_same_sentence() {
    let mut project = projects(&tempfile::tempdir().unwrap()).create("One. Two.", voice()).unwrap();
    render(&mut project);
    let first = project.sentences[0].take.clone().unwrap();
    assert_eq!(project.next_run(&first), 1);
    let second = new_take(&mut project, 0, true, 5);
    assert_ne!(second, first);
    assert_eq!(project.sentences[0].take.as_ref(), Some(&second));
    // Another reading is still up to date, and survives edits elsewhere and undo.
    assert!(project.out_of_date().is_empty());
    project.update("One. Two changed.", voice());
    project.update("One. Two.", voice());
    assert_eq!(project.sentences[0].take.as_ref(), Some(&second));
    // A take tried but not chosen leaves the one in use alone.
    let third = new_take(&mut project, 0, false, 6);
    assert_eq!(project.sentences[0].take.as_ref(), Some(&second));
    let id = project.sentences[0].id;
    assert_eq!(project.takes_of(id).len(), 3);
    assert!(project.choose(id, &third));
    assert_eq!(project.sentences[0].take.as_ref(), Some(&third));
    assert!(!project.remove_take(id, &third) && project.remove_take(id, &first));
    assert_eq!(project.takes_of(id).len(), 2);
  }

  #[test]
  fn choosing_a_take_brings_back_its_settings() {
    let mut project = projects(&tempfile::tempdir().unwrap()).create("One.", voice()).unwrap();
    let key = take_key("One.", &voice());
    let info = TakeInfo { duration_ms: 1, text: "One.".into(), settings: Some(voice()), ..Default::default() };
    project.add_take(project.sentences[0].id, &key, info, true);
    let script = project.script.clone();
    project.update(&script, Settings { speed: 1.2, ..voice() });
    assert_eq!(project.out_of_date().len(), 1);
    let id = project.sentences[0].id;
    assert!(project.choose(id, &key));
    assert_eq!(project.sentences[0].own.speed, Some(1.0));
    assert!(project.out_of_date().is_empty());
  }

  #[test]
  fn tidying_keeps_ten_recent_takes_and_those_needed() {
    let mut project = projects(&tempfile::tempdir().unwrap()).create("One.", voice()).unwrap();
    render(&mut project);
    let id = project.sentences[0].id;
    let keys: Vec<String> = (1..=14).map(|created| new_take(&mut project, 0, false, created)).collect();
    project.keep_take(&keys[0], true);
    project.tidy();
    // In use, kept, and the ten newest of the rest.
    assert_eq!(project.takes_of(id).len(), 12);
    assert!(project.takes.contains_key(&keys[0]) && !project.takes.contains_key(&keys[1]));
  }

  #[test]
  fn versions_record_and_restore() {
    let mut project = projects(&tempfile::tempdir().unwrap()).create("One. Two.", voice()).unwrap();
    render(&mut project);
    assert!(project.save_version(None));
    assert!(!project.save_version(None));
    let before = project.versions[0].id;
    project.update("One. Two changed.", voice());
    render(&mut project);
    assert!(project.save_version(None));
    assert_eq!(project.versions[1].change, Change::Edited { count: 1 });
    project.update("One. Two changed.", Settings { voice: "bm_george".into(), ..voice() });
    render(&mut project);
    project.save_version(None);
    assert!(matches!(project.versions[2].change, Change::Voice { .. }));
    assert!(project.restore(before));
    assert_eq!(project.script, "One. Two.");
    assert!(project.out_of_date().is_empty());
    // The version that was current stays, and restoring made a new one.
    assert_eq!(project.versions.len(), 4);
    assert!(matches!(project.versions[3].change, Change::Restored { .. }));
    project.tidy();
    let old = project.versions[0].sentences[1].take.clone().unwrap();
    assert!(project.takes.contains_key(&old));
    for _ in 0..30 {
      let script = format!("{} Again.", project.script);
      project.update(&script, voice());
      render(&mut project);
      project.save_version(None);
    }
    assert_eq!(project.versions.len(), RECENT_VERSIONS);
    let json = serde_json::to_value(&project.versions[0].change).unwrap();
    assert_eq!(json["kind"], "edited");
  }
}

#[cfg(test)]
mod timing {
  use super::*;

  /// Run with `cargo test --release -- --ignored long_script_timing --nocapture`.
  #[test]
  #[ignore = "measures speed"]
  fn long_script_timing() {
    let dir = tempfile::tempdir().unwrap();
    let projects = Projects::new(dir.path().into(), dir.path().into()).unwrap();
    let sentence = "The river carried the old garden near the quiet engine at dawn. ";
    let script: String = (0..7_500).map(|index| format!("{index} {sentence}")).collect();
    let voice = Settings { model: "voice".into(), voice: "af_heart".into(), speed: 1.0, pause: 1.0, steps: 0, delivery: None };
    let project = projects.create(&script, voice.clone()).unwrap();
    let edited = script.replacen("3750 The river", "3750 A river", 1);
    let started = std::time::Instant::now();
    let (project, _) = projects.change(&project.id, |project| project.update(&edited, voice.clone())).unwrap();
    let saved = started.elapsed();
    let started = std::time::Instant::now();
    let view = serde_json::to_vec(&crate::projects::commands::ProjectView::from(&project)).unwrap();
    println!("{} characters: save {saved:?}, view {:?} ({} bytes)", script.len(), started.elapsed(), view.len());
  }
}
