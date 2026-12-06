use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Deserialize;
use tauri::ipc::Response;
use tauri::State;

use super::error::VoiceError;
use crate::models::manifest;

const TEMPORARY: &str = "part";
/// Space the samples may take, about 550 of them; the oldest go first and render again when played.
const MAX_BYTES: u64 = 64 * 1024 * 1024;

/// A voice sample: the same sentence in the same voice at the same speed is rendered once.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SampleKey {
  pub model: String,
  pub voice: String,
  pub speed: f32,
  pub text: String,
}

/// Rendered voice samples in the app data folder, kept until their model or voice is removed
/// or they no longer fit in `MAX_BYTES`.
pub struct Samples {
  dir: PathBuf,
  limit: u64,
}

/// Model and voice ids become folder names, so only plain ids are accepted.
fn is_plain(id: &str) -> bool {
  !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    && !id.starts_with('.')
}

/// FNV-1a, so a changed sample sentence never plays an old recording.
fn fingerprint(text: &str) -> u64 {
  text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

impl Samples {
  pub fn new(dir: PathBuf) -> std::io::Result<Self> {
    Self::with_limit(dir, MAX_BYTES)
  }

  fn with_limit(dir: PathBuf, limit: u64) -> std::io::Result<Self> {
    std::fs::create_dir_all(&dir)?;
    Ok(Self { dir, limit })
  }

  /// Where a sample lives; None for a key that could leave the folder.
  fn path(&self, key: &SampleKey) -> Option<PathBuf> {
    if !is_plain(&key.model) || !is_plain(&key.voice) || !key.speed.is_finite() {
      return None;
    }
    // Hundredths are the slider's finest step.
    let speed = (key.speed * 100.0).round() as i64;
    let file = format!("{speed}-{:016x}.wav", fingerprint(&key.text));
    Some(self.dir.join(&key.model).join(&key.voice).join(file))
  }

  pub fn find(&self, key: &SampleKey) -> Option<PathBuf> {
    self.path(key).filter(|path| path.is_file())
  }

  /// Keeps a finished render; written aside first so a half-copied sample never plays.
  pub fn store(&self, key: &SampleKey, source: &Path) -> std::io::Result<()> {
    let path = self.path(key).ok_or(std::io::ErrorKind::InvalidInput)?;
    if let Some(parent) = path.parent() {
      std::fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension(TEMPORARY);
    std::fs::copy(source, &temporary)?;
    std::fs::rename(&temporary, &path)?;
    self.trim(&path);
    Ok(())
  }

  /// Removes the oldest samples while they take more than the limit, never the one just kept.
  fn trim(&self, kept: &Path) {
    let mut files = Vec::new();
    list_files(&self.dir, &mut files);
    let mut total: u64 = files.iter().map(|(_, bytes, _)| bytes).sum();
    if total <= self.limit {
      return;
    }
    files.sort_by_key(|(_, _, modified)| *modified);
    for (path, bytes, _) in files {
      if total <= self.limit {
        break;
      }
      if path != kept && std::fs::remove_file(&path).is_ok() {
        total -= bytes;
        // An emptied voice folder goes too; one still holding samples stays.
        if let Some(parent) = path.parent() {
          let _ = std::fs::remove_dir(parent);
        }
      }
    }
  }

  /// Drops every sample of a model, when it is removed.
  pub fn forget_model(&self, model: &str) {
    if is_plain(model) {
      let _ = std::fs::remove_dir_all(self.dir.join(model));
    }
  }

  /// Drops every sample of a voice, such as a deleted cloned voice.
  pub fn forget_voice(&self, voice: &str) {
    if !is_plain(voice) {
      return;
    }
    let Ok(models) = std::fs::read_dir(&self.dir) else { return };
    for model in models.flatten() {
      let _ = std::fs::remove_dir_all(model.path().join(voice));
    }
  }
}

/// Every file under `dir`, with its size and when it was written.
fn list_files(dir: &Path, files: &mut Vec<(PathBuf, u64, SystemTime)>) {
  let Ok(entries) = std::fs::read_dir(dir) else { return };
  for entry in entries.flatten() {
    let Ok(meta) = entry.metadata() else { continue };
    if meta.is_dir() {
      list_files(&entry.path(), files);
    } else {
      files.push((entry.path(), meta.len(), meta.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
    }
  }
}

/// A cached sample's audio; an error when it has not been rendered yet.
#[tauri::command]
pub async fn read_voice_sample(samples: State<'_, Samples>, key: SampleKey) -> Result<Response, VoiceError> {
  manifest::find(&key.model).ok_or(VoiceError::Request)?;
  let path = samples.find(&key).ok_or(VoiceError::NotInstalled)?;
  Ok(Response::new(tokio::fs::read(path).await.map_err(|_| VoiceError::Output)?))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn key(voice: &str, speed: f32, text: &str) -> SampleKey {
    SampleKey { model: "voice".into(), voice: voice.into(), speed, text: text.into() }
  }

  #[test]
  fn keeps_samples_until_their_model_or_voice_goes() {
    let dir = tempfile::tempdir().unwrap();
    let samples = Samples::new(dir.path().into()).unwrap();
    let source = dir.path().join("take.wav");
    std::fs::write(&source, "x").unwrap();
    let heart = key("af_heart", 1.0, "Hello.");
    assert!(samples.find(&heart).is_none());
    samples.store(&heart, &source).unwrap();
    assert!(samples.find(&heart).is_some());
    // Another speed or sentence is another sample.
    assert!(samples.find(&key("af_heart", 1.05, "Hello.")).is_none());
    assert!(samples.find(&key("af_heart", 1.0, "Hi.")).is_none());
    samples.store(&key("bm_george", 1.0, "Hello."), &source).unwrap();
    samples.forget_voice("af_heart");
    assert!(samples.find(&heart).is_none());
    assert!(samples.find(&key("bm_george", 1.0, "Hello.")).is_some());
    samples.forget_model("voice");
    assert!(samples.find(&key("bm_george", 1.0, "Hello.")).is_none());
  }

  #[test]
  fn drops_the_oldest_samples_beyond_the_limit() {
    let dir = tempfile::tempdir().unwrap();
    let samples = Samples::with_limit(dir.path().join("samples"), 2).unwrap();
    let source = dir.path().join("take.wav");
    std::fs::write(&source, "x").unwrap();
    let (first, second, third) = (key("a", 1.0, "Hello."), key("b", 1.0, "Hello."), key("c", 1.0, "Hello."));
    samples.store(&first, &source).unwrap();
    samples.store(&second, &source).unwrap();
    let old = SystemTime::now() - std::time::Duration::from_secs(60);
    std::fs::File::options().write(true).open(samples.find(&first).unwrap()).unwrap().set_modified(old).unwrap();
    samples.store(&third, &source).unwrap();
    assert!(samples.find(&first).is_none());
    assert!(!dir.path().join("samples/voice/a").exists());
    assert!(samples.find(&second).is_some() && samples.find(&third).is_some());
  }

  #[test]
  fn refuses_paths_outside_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let samples = Samples::new(dir.path().into()).unwrap();
    for voice in ["", "..", "../x", "a/b", "a\\b", ".hidden"] {
      assert!(samples.path(&key(voice, 1.0, "Hello.")).is_none(), "{voice}");
    }
    assert!(samples.path(&key("af_heart", f32::NAN, "Hello.")).is_none());
    assert!(samples.path(&key("en-us-3", 1.0, "Hello.")).is_some());
  }
}
