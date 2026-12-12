use std::sync::Mutex;

use serde::Serialize;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{AppHandle, Manager, State};

use super::error::CloneError;
use super::sample::{self, RATE};
use super::store::{ClonedVoice, Clones, Consent, Making};
use crate::audio::{resample, wav};
use crate::models::manager::ModelManager;
use crate::models::manifest::{self, PackKind};
use crate::voice::engine::VoiceEngine;
use crate::voice::error::VoiceError;

const PEAKS: usize = 160;
/// Five minutes of audio; the sample itself is far shorter.
const MAX_BYTES: usize = 5 * 60 * RATE as usize * size_of::<f32>();

/// A checked recording waiting for a name and consent, and its cleaned copy once made.
#[derive(Clone, Default)]
struct Pending {
  original: Vec<f32>,
  cleaned: Option<Vec<f32>>,
}

#[derive(Default)]
pub struct PendingSample(Mutex<Option<Pending>>);

impl PendingSample {
  fn set(&self, pending: Option<Pending>) {
    *self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = pending;
  }

  fn get(&self) -> Option<Pending> {
    self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
  }

  /// The original, or the cleaned copy when asked for and made.
  fn samples(&self, cleaned: bool) -> Option<Vec<f32>> {
    let pending = self.get()?;
    if cleaned { pending.cleaned } else { Some(pending.original) }
  }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
  duration_ms: u64,
  peaks: Vec<f32>,
  /// Noise or room echo is heard in the pauses, so Clean up is offered.
  noisy: bool,
}

fn describe(samples: &[f32]) -> Sample {
  let duration_ms = samples.len() as u64 * 1000 / u64::from(RATE);
  Sample { duration_ms, peaks: wav::peaks(samples, PEAKS), noisy: sample::is_noisy(samples) }
}

pub fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
  app.manage(Clones::new(crate::models::commands::data_dir(app)?.join("voices"))?);
  app.manage(PendingSample::default());
  Ok(())
}

/// Takes mono float samples and keeps the prepared recording until it is saved.
#[tauri::command]
pub async fn check_sample(request: Request<'_>, pending: State<'_, PendingSample>) -> Result<Sample, CloneError> {
  pending.set(None);
  let InvokeBody::Raw(data) = request.body() else { return Err(CloneError::Audio) };
  let samples = sample::prepare(&sample::decode(&data[..data.len().min(MAX_BYTES)])?)?;
  let found = describe(&samples);
  pending.set(Some(Pending { original: samples, cleaned: None }));
  Ok(found)
}

/// The prepared recording, or its cleaned copy, so people hear what will be used.
#[tauri::command]
pub async fn read_sample(pending: State<'_, PendingSample>, cleaned: Option<bool>) -> Result<Response, CloneError> {
  let samples = pending.samples(cleaned.unwrap_or(false)).ok_or(CloneError::Audio)?;
  Ok(Response::new(wav::mono(&samples, RATE)?))
}

/// Takes noise and room echo out of the checked recording, keeping the original to compare.
#[tauri::command]
pub async fn clean_sample(
  app: AppHandle,
  clones: State<'_, Clones>,
  pending: State<'_, PendingSample>,
) -> Result<Sample, CloneError> {
  let original = pending.samples(false).ok_or(CloneError::Audio)?;
  let models = app.state::<ModelManager>();
  let mut found = None;
  for pack in manifest::packs().iter().filter(|pack| pack.cleanup.is_some()) {
    if let Some(installed) = models.installed(&pack.id, PackKind::Tool).await {
      found = Some(installed);
      break;
    }
  }
  let (dir, pack) = found.ok_or(CloneError::NotInstalled)?;
  let model = pack.cleanup.as_ref().ok_or(CloneError::NotInstalled)?;
  let engine = app.state::<VoiceEngine>();
  let plan = crate::load::current(&app);
  let cleaned = engine.clean(&dir, clones.dir(), &model.family, &model.file, &original, RATE, plan).await;
  let (cleaned, rate) = cleaned.map_err(|error| match error {
    VoiceError::Cancelled => CloneError::Cancelled,
    _ => CloneError::Engine,
  })?;
  // Levelled and trimmed again, as the original was.
  let cleaned = sample::prepare_short(&resample::convert(cleaned, rate, RATE))?;
  let result = describe(&cleaned);
  let Some(mut current) = pending.get() else { return Err(CloneError::Audio) };
  current.cleaned = Some(cleaned);
  pending.set(Some(current));
  Ok(result)
}

#[tauri::command]
pub fn discard_sample(pending: State<'_, PendingSample>) {
  pending.set(None);
}

/// Saves the checked recording, or its cleaned copy. Consent is required.
#[tauri::command]
pub async fn create_clone(
  clones: State<'_, Clones>,
  pending: State<'_, PendingSample>,
  name: String,
  consent: Option<Consent>,
  cleaned: Option<bool>,
) -> Result<ClonedVoice, CloneError> {
  let consent = consent.ok_or(CloneError::Consent)?;
  let samples = pending.samples(cleaned.unwrap_or(false)).ok_or(CloneError::Audio)?;
  let voice = clones.add(&name, Making::Cloned(consent), &samples)?;
  pending.set(None);
  Ok(voice)
}

#[tauri::command]
pub async fn list_clones(clones: State<'_, Clones>) -> Result<Vec<ClonedVoice>, CloneError> {
  clones.list()
}

#[tauri::command]
pub async fn read_clone(clones: State<'_, Clones>, id: String) -> Result<Response, CloneError> {
  Ok(Response::new(tokio::fs::read(clones.path(&clones.find(&id)?)).await?))
}

#[tauri::command]
pub async fn rename_clone(clones: State<'_, Clones>, id: String, name: String) -> Result<(), CloneError> {
  clones.rename(&id, &name)
}

#[tauri::command]
pub async fn delete_clone(
  clones: State<'_, Clones>,
  samples: State<'_, crate::voice::samples::Samples>,
  id: String,
) -> Result<(), CloneError> {
  clones.delete(&id)?;
  samples.forget_voice(&id);
  Ok(())
}
