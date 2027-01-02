use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct ModelFile {
  pub path: String,
  pub size: u64,
  pub sha256: String,
  /// Where this file downloads from, when not from the pack's own sources.
  #[serde(default)]
  pub source: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PackKind {
  #[default]
  Voice,
  Music,
  /// Turns speech into text.
  Transcribe,
  /// Helps the studios, such as the listening check.
  Tool,
}

/// A model that hears speech back.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListeningModel {
  pub family: String,
  /// Hears what was said.
  pub file: String,
  /// Times the words it heard.
  pub aligner: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceModel {
  pub family: String,
  /// Main model file, where the family has one.
  pub file: String,
  /// Reads the same text differently each time, measured before it is set.
  #[serde(default, rename = "variesEachTake")]
  pub varies_each_take: bool,
  /// Graphics memory it uses on the card; zero for a model that stays on the processor.
  #[serde(default, rename = "graphicsMemory")]
  pub graphics_memory: u64,
  /// Speed changes how it speaks; false for models without a pace control.
  #[serde(default = "yes")]
  pub speed: bool,
  /// How a sentence can be said, for expressive voices.
  #[serde(default)]
  pub delivery: Option<DeliveryOptions>,
  /// The languages a voice from My Voices speaks with this model; empty when it speaks none.
  #[serde(default, rename = "recordedLanguages")]
  pub recorded_languages: Vec<String>,
}

fn yes() -> bool {
  true
}

/// The delivery choices an expressive model can tell apart, measured before they are offered.
/// A model that makes a voice from a written description, for My Voices.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignModel {
  pub family: String,
  pub file: String,
  /// Graphics memory it uses on the card; zero keeps it on the processor.
  #[serde(default)]
  pub graphics_memory: u64,
}

/// A model that takes noise and room echo out of a voice recording, for My Voices.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupModel {
  pub family: String,
  pub file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryOptions {
  pub choices: Vec<String>,
  /// A strength from subtle to strong.
  #[serde(default)]
  pub intensity: bool,
  /// A written instruction, in Advanced.
  #[serde(default)]
  pub instruction: bool,
}

/// A licence with conditions that must be accepted before the model downloads.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conditions {
  /// The licence's name.
  pub licence: String,
  /// The pinned commit of the licence file; a new one asks again.
  pub version: String,
  pub url: String,
}

/// The engine process a music model runs in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MusicRuntime {
  #[default]
  AceStep,
  AudioCpp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicModel {
  pub runtime: MusicRuntime,
  /// ACE-Step's planner and synthesizer files.
  #[serde(default)]
  pub lm: String,
  #[serde(default)]
  pub dit: String,
  /// audio.cpp's model family and its single model file.
  #[serde(default)]
  pub family: String,
  #[serde(default)]
  pub file: String,
  /// Zero when the model has no quality steps to choose.
  pub steps: u32,
  /// True when the model responds to prompt strength.
  pub guidance: bool,
  /// What the model can make and which controls it follows.
  pub instrumental: bool,
  pub song: bool,
  pub tempo: bool,
  pub language: bool,
  pub creativity: bool,
  /// Graphics memory below which the CPU is used.
  pub graphics_memory: u64,
}

/// The engine process a speech-to-text model runs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TranscribeRuntime {
  TinyAsr,
  Whisper,
}

/// A model that writes down what is said. The pack's languages are the codes its engine takes.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscribeModel {
  pub runtime: TranscribeRuntime,
  pub file: String,
  /// Finds the speech in a recording.
  pub vad: String,
  /// Hears which language is spoken; empty when the model itself does.
  #[serde(default)]
  pub detector: String,
  /// Splits long text into paragraphs; empty when the model has none.
  #[serde(default)]
  pub paragraphs: String,
  /// Writes while someone speaks.
  #[serde(default)]
  pub live: bool,
  /// Graphics memory it needs on the card; zero keeps it on the processor.
  #[serde(default)]
  pub graphics_memory: u64,
}

/// Where a model runs well.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunsOn {
  #[default]
  Processor,
  /// A graphics card when one can hold it, otherwise the processor.
  Either,
  /// The processor is a very slow fallback.
  Graphics,
}

/// What people see about a model.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackInfo {
  pub id: String,
  pub kind: PackKind,
  pub name: String,
  pub author: String,
  pub released: String,
  pub licence: String,
  /// True when the licence limits what the model may be used for.
  pub restricted: bool,
  pub page_url: String,
  pub parameters: String,
  pub precision: String,
  pub languages: Vec<String>,
  pub recommended_memory: u64,
  #[serde(default)]
  pub runs_on: RunsOn,
  /// Seconds of rendering per second of audio on the test PC's processor, where measured.
  #[serde(default)]
  pub processor_seconds: Option<f32>,
  /// Packs of one family differ only in size; the page shows them as one model.
  #[serde(default)]
  pub family: Option<String>,
  #[serde(default)]
  pub variant: Option<String>,
  #[serde(default)]
  pub variant_order: Option<u32>,
  pub voice: Option<VoiceModel>,
  pub music: Option<MusicModel>,
  #[serde(default)]
  pub transcribe: Option<TranscribeModel>,
  #[serde(default)]
  pub listening: Option<ListeningModel>,
  #[serde(default)]
  pub design: Option<DesignModel>,
  #[serde(default)]
  pub cleanup: Option<CleanupModel>,
  /// Conditions to accept before downloading; none for open licences.
  #[serde(default)]
  pub conditions: Option<Conditions>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pack {
  #[serde(flatten)]
  pub info: PackInfo,
  /// Base URLs tried in order; each ends with a slash.
  pub sources: Vec<String>,
  pub files: Vec<ModelFile>,
}

#[derive(Debug, Deserialize)]
struct Manifest {
  packs: Vec<Pack>,
}

impl std::ops::Deref for Pack {
  type Target = PackInfo;

  fn deref(&self) -> &PackInfo {
    &self.info
  }
}

impl Pack {
  pub fn total_bytes(&self) -> u64 {
    self.files.iter().map(|file| file.size).sum()
  }
}

/// The manifest is compiled in, and a unit test parses it.
pub fn packs() -> &'static [Pack] {
  static MANIFEST: OnceLock<Manifest> = OnceLock::new();
  &MANIFEST
    .get_or_init(|| serde_json::from_str(include_str!("../../models.json")).expect("valid models.json"))
    .packs
}

pub fn find(id: &str) -> Option<&'static Pack> {
  packs().iter().find(|pack| pack.id == id)
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::path::{Component, Path};

  /// The files the engine opens by name.
  fn model_files(music: &MusicModel) -> impl Iterator<Item = &str> {
    [&music.lm, &music.dit, &music.file].into_iter().map(String::as_str).filter(|name| !name.is_empty())
  }

  fn transcribe_files(model: &TranscribeModel) -> impl Iterator<Item = &str> {
    [&model.file, &model.vad, &model.detector, &model.paragraphs].into_iter().map(String::as_str).filter(|name| !name.is_empty())
  }

  #[test]
  fn manifest_is_safe_and_complete() {
    let ids: std::collections::HashSet<_> = packs().iter().map(|pack| &pack.id).collect();
    assert_eq!(ids.len(), packs().len());
    for pack in packs() {
      assert!(pack.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'), "{}", pack.id);
      assert_eq!(pack.voice.is_some(), pack.kind == PackKind::Voice);
      assert_eq!(pack.music.is_some(), pack.kind == PackKind::Music);
      assert_eq!(pack.transcribe.is_some(), pack.kind == PackKind::Transcribe);
      for name in pack.transcribe.iter().flat_map(transcribe_files) {
        assert!(pack.files.iter().any(|file| file.path == name) && !pack.languages.is_empty(), "{name}");
      }
      // A tool does exactly one job: listening, voice design or clean-up.
      let jobs = [pack.listening.is_some(), pack.design.is_some(), pack.cleanup.is_some()];
      assert_eq!(jobs.iter().filter(|job| **job).count(), usize::from(pack.kind == PackKind::Tool), "{}", pack.id);
      let tool_files = [
        pack.design.as_ref().map(|design| design.file.as_str()),
        pack.cleanup.as_ref().map(|cleanup| cleanup.file.as_str()),
      ];
      for name in tool_files.into_iter().flatten() {
        assert!(pack.files.iter().any(|file| file.path == name), "{name}");
      }
      assert!(!pack.author.is_empty() && !pack.licence.is_empty() && pack.released.len() == 10);
      assert!(pack.page_url.starts_with("https://"));
      let voice_file = pack.voice.iter().map(|voice| voice.file.as_str()).filter(|name| !name.is_empty());
      let music_files = pack.music.iter().flat_map(model_files);
      for name in voice_file.chain(music_files) {
        assert!(pack.files.iter().any(|file| file.path == name), "{name}");
      }
      if let Some(music) = &pack.music {
        assert!(music.instrumental || music.song, "{}", pack.id);
        match music.runtime {
          MusicRuntime::AceStep => assert!(!music.lm.is_empty() && !music.dit.is_empty() && music.file.is_empty()),
          MusicRuntime::AudioCpp => assert!(!music.family.is_empty() && !music.file.is_empty() && music.lm.is_empty()),
        }
      }
      assert!(!pack.sources.is_empty());
      assert!(pack.sources.iter().all(|s| s.starts_with("https://") && s.ends_with('/')));
      for file in &pack.files {
        assert_eq!(file.sha256.len(), 64, "{}", file.path);
        assert!(file.size > 0);
        assert!(Path::new(&file.path).components().all(|c| matches!(c, Component::Normal(_))));
      }
    }
  }
}
