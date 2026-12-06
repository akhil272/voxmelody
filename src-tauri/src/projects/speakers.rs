//! Speakers: named voices that paragraphs are assigned to. A project has none until a second
//! voice is added; with them, each paragraph has a speaker and new ones take the one before.

use serde::{Deserialize, Serialize};

use super::store::{Project, Settings, now_ms};

/// Colour tokens in `layout.css`; speakers take them in turn.
pub const COLOURS: u8 = 6;
/// Longest speaker name, in characters.
const NAME_LENGTH: usize = 40;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Speaker {
  pub id: u32,
  pub name: String,
  pub model: String,
  pub voice: String,
  /// None uses the project's speed.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub speed: Option<f32>,
  pub colour: u8,
}

/// A speaker as a dialogue is set up: its name and voice.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSpeaker {
  pub name: String,
  pub model: String,
  pub voice: String,
}

/// A change to one speaker. Absent fields stay as they are.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SpeakerChange {
  pub name: Option<String>,
  pub model: Option<String>,
  pub voice: Option<String>,
  /// `Some(None)` returns to the project's speed.
  #[serde(deserialize_with = "present")]
  pub speed: Option<Option<f32>>,
}

/// Tells a field sent as `null` (clear it) from one left out (keep it).
fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(field: D) -> Result<Option<Option<T>>, D::Error> {
  Option::<T>::deserialize(field).map(Some)
}

fn clean_name(name: &str) -> Option<String> {
  let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(NAME_LENGTH).collect();
  (!name.is_empty()).then_some(name)
}

impl Project {
  /// The project's voice as a speaker says it: their voice and speed over the project's.
  pub fn voice_of(&self, speaker: Option<u32>) -> Settings {
    let mut settings = self.voice.clone();
    if let Some(speaker) = speaker.and_then(|id| self.speakers.iter().find(|speaker| speaker.id == id)) {
      settings.model.clone_from(&speaker.model);
      settings.voice.clone_from(&speaker.voice);
      if let Some(speed) = speaker.speed {
        settings.speed = speed;
      }
    }
    settings
  }

  fn next_speaker(&self) -> (u32, u8) {
    let id = self.speakers.iter().map(|speaker| speaker.id + 1).max().unwrap_or(1);
    let used: Vec<u8> = self.speakers.iter().map(|speaker| speaker.colour).collect();
    let colour = (0..COLOURS).find(|colour| !used.contains(colour)).unwrap_or(self.speakers.len() as u8 % COLOURS);
    (id, colour)
  }

  /// Every sentence has a speaker while there are speakers: a paragraph's own, or the one before.
  /// Sentences inside a paragraph share its speaker.
  pub fn assign_speakers(&mut self) {
    if self.speakers.is_empty() {
      self.sentences.iter_mut().for_each(|sentence| sentence.speaker = None);
      return;
    }
    let known = |id: Option<u32>| id.filter(|id| self.speakers.iter().any(|speaker| speaker.id == *id));
    let mut current = self.speakers[0].id;
    let ids: Vec<Option<u32>> = self.sentences.iter().map(|sentence| known(sentence.speaker)).collect();
    for (sentence, id) in self.sentences.iter_mut().zip(ids) {
      if sentence.paragraph {
        current = id.unwrap_or(current);
      }
      sentence.speaker = Some(current);
    }
  }

  /// Adds a speaker. The first one added also makes the project's voice a speaker, "Narrator",
  /// who keeps every line so far. Returns the new speaker's id.
  pub fn add_speaker(&mut self, name: &str, narrator: &str, model: &str, voice: &str) -> Option<u32> {
    let name = clean_name(name)?;
    if self.speakers.is_empty() {
      let (id, colour) = self.next_speaker();
      let first = Speaker {
        id,
        name: clean_name(narrator)?,
        model: self.voice.model.clone(),
        voice: self.voice.voice.clone(),
        speed: None,
        colour,
      };
      self.speakers.push(first);
    }
    let (id, colour) = self.next_speaker();
    self.speakers.push(Speaker { id, name, model: model.into(), voice: voice.into(), speed: None, colour });
    self.assign_speakers();
    self.follow_takes();
    self.updated_ms = now_ms();
    Some(id)
  }

  /// Changes a speaker's name, voice or speed; their lines follow.
  pub fn change_speaker(&mut self, id: u32, change: &SpeakerChange) -> bool {
    let Some(speaker) = self.speakers.iter_mut().find(|speaker| speaker.id == id) else { return false };
    if let Some(name) = change.name.as_deref() {
      let Some(name) = clean_name(name) else { return false };
      speaker.name = name;
    }
    if let (Some(model), Some(voice)) = (&change.model, &change.voice) {
      speaker.model.clone_from(model);
      speaker.voice.clone_from(voice);
    }
    if let Some(speed) = change.speed {
      speaker.speed = speed;
    }
    self.follow_takes();
    self.updated_ms = now_ms();
    true
  }

  /// Removes a speaker; their lines go to `to`. With one speaker left, the project has a single
  /// voice again: theirs.
  pub fn remove_speaker(&mut self, id: u32, to: u32) -> bool {
    if id == to || !self.speakers.iter().any(|speaker| speaker.id == to) {
      return false;
    }
    let Some(index) = self.speakers.iter().position(|speaker| speaker.id == id) else { return false };
    self.speakers.remove(index);
    for sentence in self.sentences.iter_mut().filter(|sentence| sentence.speaker == Some(id)) {
      sentence.speaker = Some(to);
    }
    if let [last] = self.speakers.as_slice() {
      let voice = self.voice_of(Some(last.id));
      self.voice = voice;
      self.speakers.clear();
    }
    self.assign_speakers();
    self.follow_takes();
    self.updated_ms = now_ms();
    true
  }

  /// Gives these sentences' paragraphs to a speaker.
  pub fn set_speaker(&mut self, ids: &[u64], speaker: u32) -> bool {
    if !self.speakers.iter().any(|known| known.id == speaker) {
      return false;
    }
    let mut paragraph = None;
    let starts: Vec<usize> = self
      .sentences
      .iter()
      .enumerate()
      .filter_map(|(index, sentence)| {
        if sentence.paragraph {
          paragraph = Some(index);
        }
        ids.contains(&sentence.id).then_some(paragraph).flatten()
      })
      .collect();
    for index in starts {
      self.sentences[index].speaker = Some(speaker);
    }
    self.assign_speakers();
    self.follow_takes();
    self.updated_ms = now_ms();
    true
  }

  /// Takes a script whose labels were removed, with a speaker for each paragraph in order.
  /// Speakers with the same name are one speaker.
  pub fn set_up_dialogue(&mut self, script: &str, speakers: &[NewSpeaker], paragraphs: &[usize]) -> bool {
    if speakers.len() < 2 || paragraphs.iter().any(|index| *index >= speakers.len()) {
      return false;
    }
    let voice = self.voice.clone();
    self.update(script, voice);
    self.speakers.clear();
    let mut ids = Vec::new();
    for speaker in speakers {
      let Some(name) = clean_name(&speaker.name) else { return false };
      let (id, colour) = self.next_speaker();
      let speaker = Speaker { id, name, model: speaker.model.clone(), voice: speaker.voice.clone(), speed: None, colour };
      self.speakers.push(speaker);
      ids.push(id);
    }
    let mut number = 0usize;
    for sentence in &mut self.sentences {
      if sentence.paragraph {
        sentence.speaker = paragraphs.get(number).map(|index| ids[*index]);
        number += 1;
      }
    }
    self.dialogue_dismissed = true;
    self.assign_speakers();
    self.follow_takes();
    true
  }

  /// How each sentence's level is matched when the takes are joined.
  pub fn levels(&self) -> std::collections::HashMap<u64, crate::projects::render::Level> {
    self
      .sentences
      .iter()
      .map(|sentence| {
        // A sentence cut from a conversation keeps the level the conversation gave it.
        let windowed = sentence.take.as_ref().and_then(|key| self.takes.get(key)).is_some_and(|take| take.window.is_some());
        let own = windowed || self.settings_of(sentence).delivery.is_some();
        (sentence.id, crate::projects::render::Level { speaker: sentence.speaker, own })
      })
      .collect()
  }

  /// Sentences that start a turn: a paragraph whose speaker differs from the one before.
  pub fn turns(&self) -> Vec<u64> {
    turns(self.sentences.iter().map(|sentence| (sentence.id, sentence.paragraph, sentence.speaker)))
  }
}

/// Of sentences given as id, paragraph and speaker, those that start a turn.
pub fn turns(sentences: impl Iterator<Item = (u64, bool, Option<u32>)>) -> Vec<u64> {
  let mut last = None;
  let mut turns = Vec::new();
  for (id, paragraph, speaker) in sentences {
    if paragraph && last.is_some() && speaker != last {
      turns.push(id);
    }
    last = speaker;
  }
  turns
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::projects::store::Projects;

  fn project(script: &str) -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let projects = Projects::new(dir.path().join("projects"), dir.path().to_path_buf()).unwrap();
    let voice = Settings { model: "kokoro".into(), voice: "af_heart".into(), speed: 1.0, pause: 1.0, steps: 0, delivery: None };
    let project = projects.create(script, voice).unwrap();
    (dir, project)
  }

  fn speakers(project: &Project) -> Vec<Option<u32>> {
    project.sentences.iter().map(|sentence| sentence.speaker).collect()
  }

  #[test]
  fn adding_a_speaker_makes_the_narrator() {
    let (_dir, mut project) = project("One. Two.\n\nThree.");
    let keys = project.keys();
    let john = project.add_speaker("John", "Narrator", "kokoro", "am_adam").unwrap();
    assert_eq!(project.speakers.len(), 2);
    assert_eq!(project.speakers[0].name, "Narrator");
    // Every line stays with the narrator, so nothing renders again.
    assert_eq!(project.keys(), keys);
    assert!(speakers(&project).iter().all(|id| *id == Some(project.speakers[0].id)));
    let three = project.sentences[2].id;
    assert!(project.set_speaker(&[three], john));
    assert_eq!(speakers(&project)[2], Some(john));
    // Only John's line has a new key.
    let changed: Vec<bool> = project.keys().iter().zip(&keys).map(|(new, old)| new != old).collect();
    assert_eq!(changed, [false, false, true]);
    assert_eq!(project.turns(), [three]);
    assert_ne!(project.speakers[0].colour, project.speakers[1].colour);
  }

  #[test]
  fn natural_conversation_renders_unlocked_lines_and_joins_a_window_without_gaps() {
    use crate::projects::render::Start;
    use crate::projects::store::{OwnChange, TakeInfo, Window};
    let (_dir, mut project) = project("One.

Two.

Three.");
    let john = project.add_speaker("John", "Narrator", "kokoro", "am_adam").unwrap();
    project.set_speaker(&[project.sentences[1].id], john);
    let locked = project.sentences[2].id;
    project.change_own(&[locked], &OwnChange { lock: Some(true), ..OwnChange::default() });
    let keys = project.keys();
    // On, every line but the locked one calls for audio from a conversation.
    project.natural = true;
    let changed: Vec<bool> = project.keys().iter().zip(&keys).map(|(new, old)| new != old).collect();
    assert_eq!(changed, [true, true, false]);
    // Off again, the lines play their own takes as before.
    project.natural = false;
    assert_eq!(project.keys(), keys);
    // Takes cut from one window follow each other with the timing the conversation gave them.
    project.natural = true;
    let window = Window { id: "w".into(), first: project.sentences[0].id, last: project.sentences[1].id };
    for (index, key) in project.keys().into_iter().take(2).enumerate() {
      let id = project.sentences[index].id;
      let info = TakeInfo { duration_ms: 1000, window: Some(window.clone()), ..TakeInfo::default() };
      project.add_take(id, &key, info, true);
    }
    let turns = project.turns();
    assert_eq!(project.start_of(1, &turns), Start::Flowing);
    assert_eq!(project.start_of(2, &turns), Start::Turn);
    assert!(project.levels().values().filter(|level| level.own).count() == 2);
    // Locking a line cut from the conversation keeps its audio.
    let keys = project.keys();
    project.change_own(&[project.sentences[1].id], &OwnChange { lock: Some(true), ..OwnChange::default() });
    assert_eq!(project.keys(), keys);
    assert!(project.out_of_date().is_empty() || project.out_of_date().iter().all(|(index, _)| *index == 2));
  }

  #[test]
  fn changing_a_speaker_changes_only_their_lines() {
    let (_dir, mut project) = project("One.\n\nTwo.\n\nThree.");
    let john = project.add_speaker("John", "Narrator", "kokoro", "am_adam").unwrap();
    project.set_speaker(&[project.sentences[1].id], john);
    let keys = project.keys();
    let change = SpeakerChange { model: Some("kokoro".into()), voice: Some("am_michael".into()), ..SpeakerChange::default() };
    assert!(project.change_speaker(john, &change));
    let changed: Vec<bool> = project.keys().iter().zip(&keys).map(|(new, old)| new != old).collect();
    assert_eq!(changed, [false, true, false]);
    let faster = SpeakerChange { speed: Some(Some(1.1)), ..SpeakerChange::default() };
    project.change_speaker(john, &faster);
    assert!((project.voice_of(Some(john)).speed - 1.1).abs() < 0.001);
    assert!(!project.change_speaker(john, &SpeakerChange { name: Some("  ".into()), ..SpeakerChange::default() }));
  }

  #[test]
  fn new_paragraphs_take_the_speaker_before() {
    let (_dir, mut project) = project("One.\n\nTwo.");
    let john = project.add_speaker("John", "Narrator", "kokoro", "am_adam").unwrap();
    project.set_speaker(&[project.sentences[1].id], john);
    let voice = project.voice.clone();
    project.update("One.\n\nTwo. More.\n\nThree.", voice);
    project.assign_speakers();
    assert_eq!(speakers(&project)[1..], [Some(john), Some(john), Some(john)]);
  }

  #[test]
  fn removing_down_to_one_speaker_returns_to_one_voice() {
    let (_dir, mut project) = project("One.\n\nTwo.");
    let narrator_voice = project.voice.voice.clone();
    let john = project.add_speaker("John", "Narrator", "kokoro", "am_adam").unwrap();
    let narrator = project.speakers[0].id;
    project.set_speaker(&[project.sentences[1].id], john);
    assert!(!project.remove_speaker(john, john));
    assert!(project.remove_speaker(narrator, john));
    assert!(project.speakers.is_empty());
    assert_eq!(project.voice.voice, "am_adam");
    assert_ne!(project.voice.voice, narrator_voice);
    assert!(speakers(&project).iter().all(Option::is_none));
  }

  #[test]
  fn sets_up_a_dialogue() {
    let (_dir, mut project) = project("John: Hi.\n\nSarah: Hello. How are you?\n\nJohn: Fine.");
    let new = |name: &str, voice: &str| NewSpeaker { name: name.into(), model: "kokoro".into(), voice: voice.into() };
    let speakers_list = [new("John", "am_adam"), new("Sarah", "af_heart")];
    assert!(project.set_up_dialogue("Hi.\n\nHello. How are you?\n\nFine.", &speakers_list, &[0, 1, 0]));
    let names: Vec<String> = project
      .sentences
      .iter()
      .map(|sentence| project.speakers.iter().find(|speaker| Some(speaker.id) == sentence.speaker).unwrap().name.clone())
      .collect();
    assert_eq!(names, ["John", "Sarah", "Sarah", "John"]);
    assert_eq!(project.script, "Hi.\n\nHello. How are you?\n\nFine.");
    assert!(project.dialogue_dismissed);
    assert!(!project.set_up_dialogue("x", &speakers_list[..1], &[0]));
  }
}
