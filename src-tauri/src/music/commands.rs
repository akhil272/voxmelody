use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};

use super::engine::{Graphics, MusicEngine, Options, Request, Song};
use super::error::MusicError;
use super::sessions::{MAX_TAKES, MusicSessions, Session, StoredTake};
use super::song::{self, SongRequest};
use crate::library::commands as library;
use crate::library::names;
use crate::library::store::{Kind, Recording};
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
const SESSIONS_EVENT: &str = "music://sessions";

#[derive(Serialize, Deserialize)]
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
  /// The Music Studio session the take belongs to; none for the assistant and older jobs.
  #[serde(default, skip_serializing)]
  pub session: Option<String>,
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
  app.manage(MusicSessions::new(crate::models::commands::data_dir(app)?)?);
  Ok(())
}

/// Shortens session names made before names were kept to a few words, with their takes' Library names.
pub fn shorten_names(app: &AppHandle) {
  let library = app.state::<crate::library::store::Library>();
  match app.state::<MusicSessions>().shorten_names() {
    Ok(changed) => {
      for (takes, old, new) in changed {
        let _ = library.rename_made(&takes, &old, &new);
      }
    }
    Err(error) => log::warn!("session names not shortened: {error:?}"),
  }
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
  // The request as asked, kept with the take so it can be shown and reused.
  let recipe = serde_json::to_value(&request).unwrap_or(Value::Null);
  let session = request.session.clone();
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
      // A session's takes are named after it, so they read as versions of one song in the Library.
      let sessions = app.state::<MusicSessions>();
      let place = session.as_deref().and_then(|session| sessions.reserve(session, request.prompt).ok());
      let title = match &place {
        Some((number, name)) if !name.is_empty() => format!("{name} · Take {number:02}"),
        _ => request.prompt.to_string(),
      };
      let finished = library::Finished {
        kind: if song.is_some() { Kind::Song } else { Kind::Music },
        title: &title,
        source: output.clone(),
        duration_ms: track.duration_ms,
        peaks: track.peaks,
        cloned: false,
        designed: false,
        model: Some(pack.id.clone()),
        project: None,
      };
      let take = library::keep(app, finished).await.map_err(|_| {
        takes.discard(id);
        MusicError::Output
      })?;
      if let (Some(session), Some((number, _))) = (session, place) {
        add_to_session(app, &session, number, take.id, recipe).await;
      }
      Ok(take)
    }
    Err(error) => {
      takes.discard(id);
      Err(error)
    }
  }
}

/// Files a finished take with its session and deletes the takes that no longer fit.
async fn add_to_session(app: &AppHandle, session: &str, number: u32, recording: u64, recipe: Value) {
  let take = StoredTake { number, recording, kept: false, created_ms: crate::projects::store::now_ms(), recipe };
  match app.state::<MusicSessions>().add_take(session, take) {
    Ok(pruned) => {
      if let Err(error) = library::discard(app, pruned).await {
        log::warn!("a take that made room was not deleted: {error:?}");
      }
    }
    // The session was deleted while the take rendered; it stays in the Library.
    Err(error) => log::warn!("take not added to its session: {error:?}"),
  }
  let _ = app.emit(SESSIONS_EVENT, session);
}

/// A session as Music Studio shows it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
  pub id: String,
  pub name: String,
  pub named: bool,
  pub created_ms: u64,
  pub updated_ms: u64,
  pub draft: Value,
  /// Newest first.
  pub takes: Vec<TakeView>,
  pub next_take: u32,
  pub max_takes: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TakeView {
  pub number: u32,
  pub kept: bool,
  pub created_ms: u64,
  pub recipe: Value,
  pub recording: Recording,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
  pub id: String,
  pub name: String,
  pub updated_ms: u64,
  pub takes: usize,
  pub current: bool,
  /// Its takes' Library recordings, so the Library can show their artwork and numbers.
  pub recordings: Vec<FiledTake>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FiledTake {
  pub recording: u64,
  pub number: u32,
}

/// Pairs each take with its recording; takes whose recordings were deleted are dropped.
async fn view(app: &AppHandle, session: Session) -> Result<SessionView, MusicError> {
  let ids = session.takes.iter().map(|take| take.recording).collect();
  let mut recordings = library::find(app, ids).await.map_err(|_| MusicError::Storage)?;
  let gone: Vec<u64> =
    session.takes.iter().map(|take| take.recording).filter(|id| !recordings.iter().any(|found| found.id == *id)).collect();
  app.state::<MusicSessions>().forget(&gone)?;
  let takes = session
    .takes
    .into_iter()
    .rev()
    .filter_map(|take| {
      let position = recordings.iter().position(|found| found.id == take.recording)?;
      let recording = recordings.swap_remove(position);
      Some(TakeView { number: take.number, kept: take.kept, created_ms: take.created_ms, recipe: take.recipe, recording })
    })
    .collect();
  Ok(SessionView {
    id: session.id,
    name: session.name,
    named: session.named,
    created_ms: session.created_ms,
    updated_ms: session.updated_ms,
    draft: session.draft,
    takes,
    next_take: session.next_take,
    max_takes: MAX_TAKES,
  })
}

#[tauri::command]
pub fn list_music_sessions(sessions: State<'_, MusicSessions>) -> Result<Vec<SessionSummary>, MusicError> {
  let (current, list) = sessions.list()?;
  Ok(
    list
      .into_iter()
      .map(|session| SessionSummary {
        current: current.as_deref() == Some(session.id.as_str()),
        takes: session.takes.len(),
        recordings: session
          .takes
          .iter()
          .map(|take| FiledTake { recording: take.recording, number: take.number })
          .collect(),
        id: session.id,
        name: session.name,
        updated_ms: session.updated_ms,
      })
      .collect(),
  )
}

/// Opens a session, or the current one when none is given.
#[tauri::command]
pub async fn open_music_session(app: AppHandle, id: Option<String>) -> Result<SessionView, MusicError> {
  let session = app.state::<MusicSessions>().open(id.as_deref())?;
  view(&app, session).await
}

#[tauri::command]
pub async fn create_music_session(app: AppHandle, name: String, draft: Value) -> Result<SessionView, MusicError> {
  let session = app.state::<MusicSessions>().create(&name, draft)?;
  view(&app, session).await
}

#[tauri::command]
pub fn save_music_draft(sessions: State<'_, MusicSessions>, id: String, draft: Value) -> Result<(), MusicError> {
  sessions.save_draft(&id, draft)
}

#[tauri::command]
pub fn rename_music_session(sessions: State<'_, MusicSessions>, id: String, name: String) -> Result<(), MusicError> {
  sessions.rename(&id, &name)
}

/// Deletes a session and the audio of its takes that are not kept.
#[tauri::command]
pub async fn delete_music_session(app: AppHandle, id: String) -> Result<(), MusicError> {
  let recordings = app.state::<MusicSessions>().delete(&id)?;
  library::discard(&app, recordings).await.map_err(|_| MusicError::Output)
}

#[tauri::command]
pub fn keep_music_take(sessions: State<'_, MusicSessions>, id: String, number: u32, kept: bool) -> Result<(), MusicError> {
  sessions.keep(&id, number, kept)
}

/// Removes takes from a session and deletes their audio.
#[tauri::command]
pub async fn remove_music_takes(app: AppHandle, id: String, numbers: Vec<u32>) -> Result<SessionView, MusicError> {
  let recordings = app.state::<MusicSessions>().remove(&id, &numbers)?;
  library::discard(&app, recordings).await.map_err(|_| MusicError::Output)?;
  let session = app.state::<MusicSessions>().open(Some(&id))?;
  view(&app, session).await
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
    MusicRequest {
      model: "music".into(),
      prompt: prompt.into(),
      seconds,
      bpm,
      key: key.into(),
      song: None,
      options: Options::default(),
      session: None,
    }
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
    assert!(sing(0) && sing(240) && sing(10) && !sing(9) && !sing(241));
    assert!(!request("Jazz", 0, 0, "").is_valid());
  }
}
