use serde::Deserialize;
use tauri::{AppHandle, Manager, State};

use super::engine::{Graphics, MusicEngine, Options, Request, Song};
use super::error::MusicError;
use super::song::{self, SongRequest};
use crate::library::commands as library;
use crate::library::names;
use crate::library::store::Kind;
use crate::models::manager::ModelManager;
use crate::models::manifest::{self, MusicModel, PackKind};
use crate::takes::{Take, Takes};

const MAX_CHARACTERS: usize = 500;
const SECONDS: std::ops::RangeInclusive<u32> = 10..=240;
const BPM: std::ops::RangeInclusive<u32> = 30..=300;
const MAX_STEPS: u32 = 100;
const GUIDANCE: std::ops::RangeInclusive<f32> = 0.0..=15.0;
const CREATIVITY: std::ops::RangeInclusive<f32> = 0.0..=1.5;
const NOTES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
const MODES: [&str; 2] = ["major", "minor"];

#[derive(Deserialize)]
pub struct MusicRequest {
  pub model: String,
  pub prompt: String,
  /// Zero fits a song to its lyrics.
  pub seconds: u32,
  /// Zero lets the model choose.
  pub bpm: u32,
  /// Empty lets the model choose.
  pub key: String,
  /// What is sung; left out for an instrumental.
  pub song: Option<SongRequest>,
  pub options: Options,
}

impl MusicRequest {
  fn has_valid_length(&self) -> bool {
    match &self.song {
      None => SECONDS.contains(&self.seconds),
      Some(song) => song.is_valid() && (self.seconds == 0 || song::SECONDS.contains(&self.seconds)),
    }
  }

  /// The model can make this kind of track.
  pub fn suits(&self, model: &MusicModel) -> bool {
    if self.song.is_some() { model.song } else { model.instrumental }
  }

  fn is_valid(&self) -> bool {
    let prompt = self.prompt.trim();
    let key = self.key.split_once(' ').is_some_and(|(note, mode)| NOTES.contains(&note) && MODES.contains(&mode));
    !prompt.is_empty()
      && prompt.chars().count() <= MAX_CHARACTERS
      && self.has_valid_length()
      && (self.bpm == 0 || BPM.contains(&self.bpm))
      && (self.key.is_empty() || key)
      && self.options.steps <= MAX_STEPS
      && GUIDANCE.contains(&self.options.guidance)
      && CREATIVITY.contains(&self.options.creativity)
  }
}

pub fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
  let audio = crate::engine::path_in("audio", "voxmelody-audio")?;
  app.manage(MusicEngine::new(crate::engine::path("voxmelody-music")?, audio));
  Ok(())
}

/// Refuses a request before it is queued.
pub fn check(request: &MusicRequest) -> Result<(), MusicError> {
  let pack = manifest::find(&request.model).ok_or(MusicError::Request)?;
  let suits = pack.music.as_ref().is_some_and(|model| request.suits(model));
  if request.is_valid() && suits { Ok(()) } else { Err(MusicError::Request) }
}

/// System memory a track is expected to use: about half the model's recommended memory.
pub fn memory(request: &MusicRequest) -> u64 {
  manifest::find(&request.model).map_or(0, |pack| pack.info.recommended_memory / 2)
}

/// The length of the track; a song without one fits its lyrics.
pub fn seconds(request: &MusicRequest) -> u32 {
  request.song.as_ref().filter(|_| request.seconds == 0).map_or(request.seconds, SongRequest::seconds)
}

pub fn title(request: &MusicRequest) -> String {
  names::title(&request.prompt).unwrap_or_default()
}

/// Composes a queued request; the finished track goes to the library.
pub async fn render(app: &AppHandle, request: MusicRequest, report: impl Fn(f32)) -> Result<Take, MusicError> {
  check(&request)?;
  let (engine, models, takes) = (app.state::<MusicEngine>(), app.state::<ModelManager>(), app.state::<Takes>());
  let pack = manifest::find(&request.model).ok_or(MusicError::Request)?;
  let model = pack.music.as_ref().ok_or(MusicError::Request)?;
  let (id, output) = takes.reserve();
  let locate = async {
    models.installed(&pack.id, PackKind::Music).await.map(|(dir, _)| dir).ok_or(MusicError::NotInstalled)
  };
  let song = request.song.as_ref();
  let mut options = request.options;
  // "Don't use the graphics card" on the Models page applies to every track.
  options.cpu_only |= crate::preferences::read(app).avoid_graphics;
  let request = Request {
    prompt: request.prompt.trim(),
    seconds: seconds(&request),
    song: song.map(|song| Song { lyrics: song.lyrics.trim(), language: &song.language }),
    bpm: request.bpm,
    key: &request.key,
    options,
    model,
    output: &output,
  };
  match engine.compose(locate, &request, crate::load::current(app), report).await {
    Ok(track) => {
      let finished = library::Finished {
        kind: if song.is_some() { Kind::Song } else { Kind::Music },
        title: request.prompt,
        source: output.clone(),
        duration_ms: track.duration_ms,
        peaks: track.peaks,
        cloned: false,
        designed: false,
        model: Some(pack.id.clone()),
        project: None,
      };
      library::keep(app, finished).await.map_err(|_| {
        takes.discard(id);
        MusicError::Output
      })
    }
    Err(error) => {
      takes.discard(id);
      Err(error)
    }
  }
}

/// Queues a track and returns the job.
#[tauri::command]
pub fn compose(app: AppHandle, request: serde_json::Value) -> Result<u64, String> {
  crate::jobs::commands::submit(&app, crate::jobs::Submission::Music, request)
}

#[tauri::command]
pub async fn graphics_info(engine: State<'_, MusicEngine>) -> Result<Option<Graphics>, MusicError> {
  Ok(engine.graphics().await)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn request(prompt: &str, seconds: u32, bpm: u32, key: &str) -> MusicRequest {
    MusicRequest { model: "music".into(), prompt: prompt.into(), seconds, bpm, key: key.into(), song: None, options: Options::default() }
  }

  #[test]
  fn checks_every_field() {
    assert!(request("Jazz", 30, 0, "").is_valid());
    assert!(request(&"é".repeat(500), 240, 120, "F# minor").is_valid());
    assert!(!request(" ", 30, 0, "").is_valid());
    assert!(!request(&"a".repeat(501), 30, 0, "").is_valid());
    assert!(!request("Jazz", 9, 0, "").is_valid());
    assert!(!request("Jazz", 30, 301, "").is_valid());
    assert!(!request("Jazz", 30, 0, "H major").is_valid());
    assert!(!request("Jazz", 30, 0, "C major extra").is_valid());
    let sing = |seconds| {
      let song = Some(SongRequest { lyrics: "Hello there".into(), language: "en".into() });
      MusicRequest { song, ..request("Jazz", seconds, 0, "") }.is_valid()
    };
    assert!(sing(0) && sing(240) && !sing(10) && !sing(241));
    assert!(!request("Jazz", 0, 0, "").is_valid());
  }
}
