use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::error::CloneError;
use super::sample::RATE;
use crate::audio::wav;
use crate::models::manifest::PackInfo;
use crate::voice::voices::Voice;

const INDEX: &str = "voices.json";
const TEMPORARY: &str = "voices.part";
const DAMAGED: &str = "voices.damaged";
const LOCK: &str = "voices.lock";
const NAME_LENGTH: usize = 40;
/// Long enough for a detailed description; the model reads only so much.
pub const DESCRIPTION_LENGTH: usize = 300;
const PEAKS: usize = 160;

/// Whose voice it is, as confirmed when the voice was created.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Consent {
  Own,
  Permission,
}

/// Where a voice in My Voices came from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
  /// A recording of a person, with their consent (D035).
  #[default]
  Cloned,
  /// Made from a written description; it is no real person's voice.
  Designed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClonedVoice {
  pub id: String,
  pub name: String,
  #[serde(default)]
  pub origin: Origin,
  /// Whose voice a cloned voice is; designed voices have none.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub consent: Option<Consent>,
  /// What a designed voice was made from.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub description: Option<String>,
  /// When consent was confirmed, or the voice was designed.
  pub created_ms: u64,
  pub duration_ms: u64,
  pub peaks: Vec<f32>,
}

impl ClonedVoice {
  /// How the Voice Studio lists it.
  pub fn voice(&self, model: &PackInfo) -> Voice {
    let languages = model.voice.as_ref().map(|voice| voice.recorded_languages.clone()).unwrap_or_default();
    Voice {
      id: self.id.clone(),
      model: model.id.clone(),
      name: self.name.clone(),
      language: languages.first().cloned().unwrap_or_default(),
      gender: None,
      accent: None,
      languages,
      cloned: true,
      designed: self.origin == Origin::Designed,
      speaker: 0,
    }
  }
}

/// One line, at most `limit` characters.
pub fn one_line(text: &str, limit: usize) -> String {
  let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
  line.chars().take(limit).collect()
}

fn clean(name: &str) -> Result<String, CloneError> {
  let name = one_line(name, NAME_LENGTH);
  if name.is_empty() { Err(CloneError::Name) } else { Ok(name) }
}

/// How a voice is made: from a person's recording with their consent, or from a description.
#[derive(Debug, Clone, PartialEq)]
pub enum Making {
  Cloned(Consent),
  Designed(String),
}

/// Samples and their index stay in the app data folder.
#[derive(Debug, Clone)]
pub struct Clones {
  dir: PathBuf,
}

impl Clones {
  pub fn new(dir: PathBuf) -> std::io::Result<Self> {
    fs::create_dir_all(&dir)?;
    Ok(Self { dir })
  }

  /// The folder holding the samples.
  pub fn dir(&self) -> &std::path::Path {
    &self.dir
  }

  pub fn path(&self, voice: &ClonedVoice) -> PathBuf {
    self.dir.join(format!("{}.wav", voice.id))
  }

  /// Oldest first.
  pub fn list(&self) -> Result<Vec<ClonedVoice>, CloneError> {
    let _lock = self.lock()?;
    self.load()
  }

  pub fn find(&self, id: &str) -> Result<ClonedVoice, CloneError> {
    let voice = self.list()?.into_iter().find(|voice| voice.id == id).ok_or(CloneError::Missing)?;
    if self.path(&voice).exists() { Ok(voice) } else { Err(CloneError::Missing) }
  }

  pub fn add(&self, name: &str, making: Making, samples: &[f32]) -> Result<ClonedVoice, CloneError> {
    let name = clean(name)?;
    let (origin, consent, description) = match making {
      Making::Cloned(consent) => (Origin::Cloned, Some(consent), None),
      Making::Designed(description) => {
        let description = one_line(&description, DESCRIPTION_LENGTH);
        if description.is_empty() {
          return Err(CloneError::Description);
        }
        (Origin::Designed, None, Some(description))
      }
    };
    let _lock = self.lock()?;
    let mut voices = self.load()?;
    let created_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |age| age.as_millis() as u64);
    let taken = |number: &u64| voices.iter().any(|voice| voice.id == number.to_string());
    let id = (created_ms..).find(|number| !taken(number)).ok_or(CloneError::Storage)?.to_string();
    let duration_ms = samples.len() as u64 * 1000 / u64::from(RATE);
    let peaks = wav::peaks(samples, PEAKS);
    let voice = ClonedVoice { id, name, origin, consent, description, created_ms, duration_ms, peaks };
    voices.push(voice.clone());
    let saved = wav::write_mono(&self.path(&voice), samples, RATE).map_err(CloneError::from).and_then(|()| self.save(&voices));
    if saved.is_err() {
      let _ = fs::remove_file(self.path(&voice));
    }
    saved.map(|()| voice)
  }

  pub fn rename(&self, id: &str, name: &str) -> Result<(), CloneError> {
    let name = clean(name)?;
    let _lock = self.lock()?;
    let mut voices = self.load()?;
    voices.iter_mut().find(|voice| voice.id == id).ok_or(CloneError::Missing)?.name = name;
    self.save(&voices)
  }

  /// Deletes the voice and its sample. A missing sample is not an error.
  pub fn delete(&self, id: &str) -> Result<(), CloneError> {
    let _lock = self.lock()?;
    let mut voices = self.load()?;
    let index = voices.iter().position(|voice| voice.id == id).ok_or(CloneError::Missing)?;
    let voice = voices.remove(index);
    match fs::remove_file(self.path(&voice)) {
      Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
      _ => {}
    }
    self.save(&voices)
  }

  fn lock(&self) -> Result<File, CloneError> {
    let file = File::options().create(true).truncate(false).write(true).open(self.dir.join(LOCK))?;
    file.lock()?;
    Ok(file)
  }

  fn load(&self) -> Result<Vec<ClonedVoice>, CloneError> {
    let path = self.dir.join(INDEX);
    let data = match fs::read(&path) {
      Ok(data) => data,
      Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
      Err(error) => return Err(error.into()),
    };
    let voices: Result<Vec<ClonedVoice>, _> = serde_json::from_slice(&data);
    // Ids become file names, so anything else is damage.
    let is_safe = |voice: &ClonedVoice| !voice.id.is_empty() && voice.id.bytes().all(|byte| byte.is_ascii_digit());
    if let Some(voices) = voices.ok().filter(|voices| voices.iter().all(is_safe)) {
      return Ok(voices);
    }
    log::warn!("cloned voices index is damaged");
    fs::rename(&path, self.dir.join(DAMAGED))?;
    Ok(Vec::new())
  }

  fn save(&self, voices: &[ClonedVoice]) -> Result<(), CloneError> {
    let data = serde_json::to_vec(voices).map_err(|_| CloneError::Storage)?;
    let temporary = self.dir.join(TEMPORARY);
    fs::write(&temporary, data)?;
    File::options().write(true).open(&temporary)?.sync_all()?;
    Ok(fs::rename(temporary, self.dir.join(INDEX))?)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn clones(dir: &tempfile::TempDir) -> Clones {
    Clones::new(dir.path().join("vöices")).unwrap()
  }

  #[test]
  fn survives_restart_rename_and_delete() {
    let dir = tempfile::tempdir().unwrap();
    let first = clones(&dir).add("  Ana\nMaría ", Making::Cloned(Consent::Own), &[0.5; 24_000]).unwrap();
    let second = clones(&dir).add("Sam", Making::Cloned(Consent::Permission), &[0.5; 24_000]).unwrap();
    assert_ne!(first.id, second.id);
    let clones = clones(&dir);
    assert_eq!(clones.list().unwrap(), [first.clone(), second.clone()]);
    assert_eq!((first.name.as_str(), first.duration_ms), ("Ana María", 1000));
    clones.rename(&first.id, "Ana").unwrap();
    assert_eq!(clones.find(&first.id).unwrap().name, "Ana");
    assert_eq!(clones.rename(&first.id, " "), Err(CloneError::Name));
    let path = clones.path(&first);
    clones.delete(&first.id).unwrap();
    assert!(!path.exists());
    assert_eq!(clones.list().unwrap(), [second]);
    assert_eq!(clones.find(&first.id), Err(CloneError::Missing));
  }

  #[test]
  fn missing_samples_and_damage() {
    let dir = tempfile::tempdir().unwrap();
    let clones = clones(&dir);
    let voice = clones.add("Sam", Making::Cloned(Consent::Own), &[0.5; 10]).unwrap();
    fs::remove_file(clones.path(&voice)).unwrap();
    assert_eq!(clones.find(&voice.id), Err(CloneError::Missing));
    clones.delete(&voice.id).unwrap();
    let unsafe_id = serde_json::to_string(&[ClonedVoice { id: "../x".into(), ..voice }]).unwrap();
    for damage in ["{broken", unsafe_id.as_str()] {
      fs::write(clones.dir.join(INDEX), damage).unwrap();
      assert!(clones.list().unwrap().is_empty());
      assert!(clones.add("Next", Making::Cloned(Consent::Own), &[0.5; 10]).is_ok());
    }
  }

  #[test]
  fn designed_voices_keep_their_description_and_no_consent() {
    let dir = tempfile::tempdir().unwrap();
    let clones = clones(&dir);
    let making = Making::Designed("  A calm,\nolder narrator ".into());
    let voice = clones.add("Night narrator", making, &[0.5; 24_000]).unwrap();
    assert_eq!((voice.origin, voice.consent), (Origin::Designed, None));
    assert_eq!(voice.description.as_deref(), Some("A calm, older narrator"));
    assert_eq!(clones.find(&voice.id).unwrap(), voice);
    assert_eq!(clones.add("Empty", Making::Designed(" ".into()), &[0.5; 10]), Err(CloneError::Description));
  }

  #[test]
  fn voices_saved_before_designing_read_as_cloned() {
    let dir = tempfile::tempdir().unwrap();
    let clones = clones(&dir);
    let old = r#"[{"id":"1","name":"Ana","consent":"own","createdMs":1,"durationMs":1000,"peaks":[]}]"#;
    fs::write(clones.dir.join(INDEX), old).unwrap();
    let voice = &clones.list().unwrap()[0];
    assert_eq!((voice.origin, voice.consent), (Origin::Cloned, Some(Consent::Own)));
  }
}
