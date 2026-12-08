use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use super::error::MixError;
use super::render::{self, Settings, Sources};
use crate::audio::{CHANNELS, wav};
use crate::library::commands as library;
use crate::library::store::{Kind, Library};
use crate::takes::{Take, Takes};

const PEAKS: usize = 160;
const VOLUME: std::ops::RangeInclusive<f32> = 0.0..=1.0;
const INTRO: std::ops::RangeInclusive<f32> = 0.0..=10.0;
const OUTRO: std::ops::RangeInclusive<f32> = 1.0..=10.0;

#[derive(Deserialize)]
pub struct MixRequest {
  voice: u64,
  music: u64,
  #[serde(flatten)]
  settings: Settings,
}

impl MixRequest {
  fn is_valid(&self) -> bool {
    let Settings { volume, intro, outro, .. } = self.settings;
    VOLUME.contains(&volume) && INTRO.contains(&intro) && OUTRO.contains(&outro)
  }
}

struct Mixed {
  title: String,
  cloned: bool,
  designed: bool,
  duration_ms: u64,
  peaks: Vec<f32>,
}

fn create(library: &Library, request: &MixRequest, output: &Path) -> Result<Mixed, MixError> {
  let (voice, title) = library.open_kind(request.voice, Kind::Voice)?;
  let (music, _) = library.open_kind(request.music, Kind::Music)?;
  let samples = render::render(wav::read(&voice)?, wav::read(&music)?, &request.settings).ok_or(MixError::Audio)?;
  wav::write(output, &samples, render::RATE)?;
  let frames = (samples.len() / CHANNELS) as u64;
  let (cloned, designed) = library.voice_marks(request.voice)?;
  let duration_ms = frames * 1000 / u64::from(render::RATE);
  Ok(Mixed { title, cloned, designed, duration_ms, peaks: wav::peaks(&samples, PEAKS) })
}

/// The recordings of the last preview, so a change of settings mixes again without reading them.
struct Prepared {
  voice: PathBuf,
  music: PathBuf,
  sources: Sources,
}

/// The newest mix preview. Only one pair of recordings is kept, and only while Mix is open.
pub struct Preview {
  takes: Takes,
  prepared: Mutex<Option<Prepared>>,
}

pub fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
  let dir = crate::models::commands::data_dir(app)?.join("cache").join("mix-preview");
  app.manage(Preview { takes: Takes::new(dir)?, prepared: Mutex::default() });
  Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewTake {
  path: PathBuf,
  #[serde(flatten)]
  take: Take,
}

fn preview(library: &Library, preview: &Preview, request: &MixRequest) -> Result<PreviewTake, MixError> {
  let (voice, _) = library.open_kind(request.voice, Kind::Voice)?;
  let (music, _) = library.open_kind(request.music, Kind::Music)?;
  // One at a time, so an older preview never replaces a newer one; the next reuses these recordings.
  let mut prepared = preview.prepared.lock().map_err(|_| MixError::Output)?;
  if prepared.as_ref().is_none_or(|kept| kept.voice != voice || kept.music != music) {
    *prepared = None;
    let sources = render::prepare(wav::read(&voice)?, wav::read(&music)?).ok_or(MixError::Audio)?;
    *prepared = Some(Prepared { voice, music, sources });
  }
  let sources = &prepared.as_ref().ok_or(MixError::Output)?.sources;
  let samples = render::mix(sources, &request.settings);
  let (id, path) = preview.takes.reserve();
  if let Err(error) = wav::write(&path, &samples, render::RATE) {
    preview.takes.discard(id);
    return Err(error.into());
  }
  preview.takes.keep(id);
  drop(prepared);
  let duration_ms = (samples.len() / CHANNELS) as u64 * 1000 / u64::from(render::RATE);
  Ok(PreviewTake { path, take: Take { id, duration_ms, peaks: wav::peaks(&samples, PEAKS) } })
}

/// Mixes straight away into a file the page streams, without adding it to the library.
#[tauri::command]
pub async fn preview_mix(app: AppHandle, request: MixRequest) -> Result<PreviewTake, MixError> {
  check(&request)?;
  let handle = app.clone();
  let mixed = tauri::async_runtime::spawn_blocking(move || {
    preview(&handle.state::<Library>(), &handle.state::<Preview>(), &request)
  })
  .await
  .unwrap_or(Err(MixError::Output))?;
  app.asset_protocol_scope().allow_file(&mixed.path).map_err(|_| MixError::Output)?;
  Ok(mixed)
}

/// Frees the kept recordings when Mix closes.
#[tauri::command]
pub fn end_mix_preview(preview: State<'_, Preview>) {
  if let Ok(mut prepared) = preview.prepared.lock() {
    *prepared = None;
  }
}

/// Refuses a request before it is queued.
pub fn check(request: &MixRequest) -> Result<(), MixError> {
  if request.is_valid() { Ok(()) } else { Err(MixError::Request) }
}

/// Named after its voice recording, as in the library.
pub fn title(app: &AppHandle, request: &MixRequest) -> String {
  app.state::<Library>().open_kind(request.voice, Kind::Voice).map(|(_, title)| title).unwrap_or_default()
}

/// Mixes a queued request; the finished mix goes to the library.
pub async fn render(app: &AppHandle, request: MixRequest) -> Result<Take, MixError> {
  check(&request)?;
  let (library, takes) = (app.state::<Library>(), app.state::<Takes>());
  let (id, output) = takes.reserve();
  let (files, path) = (library.inner().clone(), output.clone());
  let mixed = tauri::async_runtime::spawn_blocking(move || create(&files, &request, &path)).await;
  let kept = match mixed.unwrap_or(Err(MixError::Output)) {
    Ok(mix) => {
      let finished = library::Finished {
        kind: Kind::Mix,
        title: &mix.title,
        source: output,
        duration_ms: mix.duration_ms,
        peaks: mix.peaks,
        cloned: mix.cloned,
        designed: mix.designed,
        model: None,
        project: None,
      };
      library::keep(app, finished).await.map_err(MixError::from)
    }
    Err(error) => Err(error),
  };
  kept.inspect_err(|_| takes.discard(id))
}

/// Queues a mix and returns the job.
#[tauri::command]
pub fn create_mix(app: AppHandle, request: serde_json::Value) -> Result<u64, String> {
  crate::jobs::commands::submit(&app, crate::jobs::Submission::Mix, request)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn checks_every_field() {
    let valid = |settings: &str| {
      let json = format!(r#"{{"voice":1,"music":2,{settings}}}"#);
      serde_json::from_str::<MixRequest>(&json).is_ok_and(|request| request.is_valid())
    };
    assert!(valid(r#""volume":0.5,"intro":0,"outro":3"#));
    assert!(!valid(r#""volume":1.1,"intro":0,"outro":3"#));
    assert!(!valid(r#""volume":1,"intro":11,"outro":3"#));
    assert!(!valid(r#""volume":1,"intro":0,"outro":0"#));
    assert!(!valid(r#""volume":1,"intro":0"#));
    assert!(valid(r#""volume":0.5,"intro":0,"outro":3,"duck":false,"lift":"strong","fit":false"#));
    assert!(!valid(r#""volume":0.5,"intro":0,"outro":3,"lift":"loud""#));
  }

  /// Mixes real recordings when the paths are set, for listening and transcription.
  #[test]
  fn mixes_real_recordings() {
    let path = |name| std::env::var_os(name);
    let (Some(voice), Some(music), Some(output)) = (
      path("VOXMELODY_TEST_MIX_VOICE"),
      path("VOXMELODY_TEST_MIX_MUSIC"),
      path("VOXMELODY_TEST_MIX_OUTPUT"),
    ) else {
      return;
    };
    let volume = std::env::var("VOXMELODY_TEST_MIX_VOLUME").map_or(0.5, |text| text.parse().unwrap());
    let settings = serde_json::from_value(serde_json::json!({ "volume": volume, "intro": 2, "outro": 3 })).unwrap();
    let (voice, music) = (wav::read(voice.as_ref()).unwrap(), wav::read(music.as_ref()).unwrap());
    wav::write(output.as_ref(), &render::render(voice, music, &settings).unwrap(), render::RATE).unwrap();
  }
}
