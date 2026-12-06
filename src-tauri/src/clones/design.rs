//! Voices made from a written description (Phase 21). Each request speaks the sample line in a new
//! version of the described voice; the person keeps one, which is saved like a recording, so every
//! model that speaks My Voices can use it.

use std::path::PathBuf;

use serde::Serialize;
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, State};

use super::error::CloneError;
use super::sample::{self, RATE};
use super::store::{ClonedVoice, Clones, DESCRIPTION_LENGTH, Making, one_line};
use crate::audio::{CHANNELS, resample, wav};
use crate::models::manager::ModelManager;
use crate::models::manifest::{self, Pack, PackKind};
use crate::voice::engine::{Expression, Request, VoiceEngine};
use crate::voice::error::VoiceError;

/// The versions offered for one description.
pub const VERSIONS: usize = 3;
const LINE_LENGTH: usize = 200;
const FOLDER: &str = "design";

/// Words that ask for a particular person's voice. A description must describe, not name.
const NAMING: [&str; 10] = [
  "sounds like",
  "sound like",
  "sounding like",
  "voice of",
  "impersonat",
  "imitat",
  "mimic",
  "celebrity",
  "famous",
  "same as",
];

/// True when a description seems to ask for a real person: it says so in words, or compares the
/// voice to someone by name ("like Morgan").
pub fn names_a_person(description: &str) -> bool {
  let lower = description.to_lowercase();
  if NAMING.iter().any(|phrase| lower.contains(phrase)) {
    return true;
  }
  let words: Vec<&str> = description.split_whitespace().collect();
  words.windows(2).any(|pair| {
    let compares = matches!(pair[0].to_lowercase().trim_matches(|c: char| !c.is_alphanumeric()), "like" | "as");
    compares && pair[1].chars().next().is_some_and(char::is_uppercase)
  })
}

/// The installed model that designs voices.
async fn designer(app: &AppHandle) -> Result<(PathBuf, &'static Pack), CloneError> {
  let models = app.state::<ModelManager>();
  for pack in manifest::packs().iter().filter(|pack| pack.design.is_some()) {
    if let Some(found) = models.installed(&pack.id, PackKind::Tool).await {
      return Ok(found);
    }
  }
  Err(CloneError::NotInstalled)
}

fn folder(clones: &Clones) -> PathBuf {
  clones.dir().join(FOLDER)
}

fn version_path(clones: &Clones, index: usize) -> Result<PathBuf, CloneError> {
  if index >= VERSIONS {
    return Err(CloneError::Audio);
  }
  Ok(folder(clones).join(format!("version-{index}.wav")))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
  index: usize,
  duration_ms: u64,
  peaks: Vec<f32>,
}

fn checked(description: &str) -> Result<String, CloneError> {
  let description = one_line(description, DESCRIPTION_LENGTH);
  if description.is_empty() {
    return Err(CloneError::Description);
  }
  if names_a_person(&description) {
    return Err(CloneError::RealPerson);
  }
  Ok(description)
}

/// Speaks the sample line in a new version of the described voice, replacing version `index`.
#[tauri::command]
pub async fn design_voice(
  app: AppHandle,
  clones: State<'_, Clones>,
  index: usize,
  description: String,
  line: String,
) -> Result<Version, CloneError> {
  let description = checked(&description)?;
  let line = one_line(&line, LINE_LENGTH);
  if line.is_empty() {
    return Err(CloneError::Line);
  }
  let output = version_path(&clones, index)?;
  std::fs::create_dir_all(folder(&clones))?;
  let (dir, pack) = designer(&app).await?;
  let model = pack.design.as_ref().ok_or(CloneError::NotInstalled)?;
  let expression = Expression { instruct: Some(description), ..Expression::default() };
  let plan = crate::load::current(&app);
  let request = Request {
    family: &model.family,
    model: &model.file,
    text: &line,
    language: "",
    speaker: 0,
    speed: 1.0,
    pause: 0.0,
    threads: plan.threads,
    steps: 0,
    reference: None,
    embedding: None,
    expression: Some(&expression),
    graphics_memory: model.graphics_memory,
    cpu_only: crate::preferences::read(&app).avoid_graphics,
    output: &output,
  };
  let engine = app.state::<VoiceEngine>();
  let speech = engine.speak(async { Ok(dir) }, &request, plan, |_| {}).await.map_err(|error| match error {
    VoiceError::Cancelled => CloneError::Cancelled,
    _ => CloneError::Engine,
  })?;
  Ok(Version { index, duration_ms: speech.duration_ms, peaks: speech.peaks })
}

/// A version, to play.
#[tauri::command]
pub async fn read_design(clones: State<'_, Clones>, index: usize) -> Result<Response, CloneError> {
  Ok(Response::new(tokio::fs::read(version_path(&clones, index)?).await?))
}

/// Keeps a version in My Voices, with its description.
#[tauri::command]
pub async fn save_design(
  clones: State<'_, Clones>,
  index: usize,
  name: String,
  description: String,
) -> Result<ClonedVoice, CloneError> {
  let description = checked(&description)?;
  let path = version_path(&clones, index)?;
  let audio = wav::read(&path).map_err(|_| CloneError::Audio)?;
  let mono: Vec<f32> = audio.samples.iter().step_by(CHANNELS).copied().collect();
  let samples = sample::prepare_short(&resample::convert(mono, audio.rate, RATE))?;
  let voice = clones.add(&name, Making::Designed(description), &samples)?;
  discard(&clones);
  Ok(voice)
}

fn discard(clones: &Clones) {
  let _ = std::fs::remove_dir_all(folder(clones));
}

/// Drops the versions made so far.
#[tauri::command]
pub fn discard_design(clones: State<'_, Clones>) {
  discard(&clones);
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn descriptions_that_name_a_person_are_refused() {
    for named in [
      "Sounds like a famous actor",
      "A deep voice like Morgan",
      "The voice of the president",
      "Do an impersonation of my boss",
      "warm, as Oprah would say it",
    ] {
      assert!(names_a_person(named), "{named}");
    }
    for described in [
      "A calm, older narrator with a low voice",
      "A composed middle-aged British woman, like a documentary presenter",
      "A bright young woman with a New York accent",
      "Gravelly, as if he had just woken up",
    ] {
      assert!(!names_a_person(described), "{described}");
    }
  }

  #[test]
  fn descriptions_are_checked_before_speaking() {
    assert_eq!(checked("  "), Err(CloneError::Description));
    assert_eq!(checked("Sounds like my neighbour"), Err(CloneError::RealPerson));
    assert_eq!(checked(" A calm\nnarrator ").unwrap(), "A calm narrator");
  }
}
