use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use super::decode::{self, Watch};
use super::engine::{Installed, TranscribeEngine, Update};
use super::error::TranscribeError;
use super::export::{self, ExportChoices};
use super::live::Live;
use super::store::{Settings, SourceKind, Transcript, Transcripts};
use super::text::{self, Line, Word};
use crate::jobs::Submission;
use crate::jobs::commands::submit;
use crate::library::names;
use crate::models::manager::ModelManager;
use crate::models::manifest::{self, Pack, PackKind, TranscribeRuntime};
use crate::takes::Take;

const CHANGED_EVENT: &str = "transcripts://changed";
const TEXT_EVENT: &str = "transcribe://text";
const DRAG_EVENT: &str = "transcribe://drag";
const DROPPED_EVENT: &str = "transcribe://dropped";
/// The part of the progress that reading a file takes.
const READING: f32 = 0.1;
/// Reading stops when a damaged file gives nothing for this long.
const STALLED: Duration = Duration::from_secs(60);
const MAX_VOCABULARY: usize = 200;
const MAX_TERM: usize = 60;
const MAX_BEAM: u32 = 10;
/// Offered in the file dialog; any file may be chosen, and its contents decide.
const MEDIA: [&str; 30] = [
  "mp3", "wav", "m4a", "aac", "flac", "ogg", "oga", "opus", "wma", "aif", "aiff", "caf", "amr", "m4b", "mka", "mp4", "mov", "mkv", "webm", "m4v", "avi",
  "wmv", "3gp", "mpg", "mpeg", "ts", "mts", "flv", "mp2", "mpga",
];

/// A file dropped on the window, until the page asks for it. The page never names a path.
#[derive(Default)]
pub struct Dropped(Mutex<Option<PathBuf>>);

/// A transcript as the page shows it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
  #[serde(flatten)]
  transcript: Transcript,
  lines: Vec<PageLine>,
}

/// A line without its words, which only Rust needs.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageLine {
  id: u32,
  start_ms: u64,
  end_ms: u64,
  text: String,
  paragraph: bool,
}

/// Text as it is written during a job.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Written<'a> {
  id: &'a str,
  text: String,
  restart: bool,
}

/// What the queue stores; the transcript holds the rest.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscribeRequest {
  pub transcript: String,
}

pub struct Described {
  pub title: String,
  pub model: String,
  pub graphics: bool,
  pub seconds: f64,
}

fn page(transcript: Transcript, lines: Vec<Line>) -> Opened {
  let line = |line: Line| PageLine { id: line.id, start_ms: line.start_ms, end_ms: line.end_ms, text: line.text, paragraph: line.paragraph };
  Opened { transcript, lines: lines.into_iter().map(line).collect() }
}

pub fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
  app.manage(Transcripts::new(crate::models::commands::data_dir(app)?.join("transcripts"))?);
  app.manage(TranscribeEngine::new(crate::engine::path("voxmelody-transcribe")?, crate::engine::path_in("whisper", "voxmelody-whisper")?));
  app.manage(Live::default());
  app.manage(Dropped::default());
  Ok(())
}

pub fn changed(app: &AppHandle, transcript: &Transcript) {
  let _ = app.emit(CHANGED_EVENT, transcript);
}

fn has_name(pack: &Pack, model: &str) -> bool {
  pack.id == model || pack.family.as_deref() == Some(model)
}

/// The installed speech-to-text packs of a model or family, or all of them.
pub async fn installed(app: &AppHandle, model: Option<&str>) -> Vec<(PathBuf, &'static Pack)> {
  let manager = app.state::<ModelManager>();
  let mut found = Vec::new();
  for pack in manifest::packs().iter().filter(|pack| pack.kind == PackKind::Transcribe && model.is_none_or(|model| has_name(pack, model))) {
    found.extend(manager.installed(&pack.id, PackKind::Transcribe).await);
  }
  found
}

fn packs_of(model: &str) -> impl Iterator<Item = &'static Pack> {
  manifest::packs().iter().filter(move |pack| pack.kind == PackKind::Transcribe && has_name(pack, model))
}

/// Keeps what the page sends within limits.
fn check(mut settings: Settings) -> Result<Settings, TranscribeError> {
  let knows = |pack: &Pack| settings.language.is_empty() || pack.languages.contains(&settings.language);
  if !packs_of(&settings.model).any(knows) || settings.beam > MAX_BEAM {
    return Err(TranscribeError::Request);
  }
  let terms = settings.vocabulary.iter().map(|term| term.split_whitespace().collect::<Vec<_>>().join(" "));
  settings.vocabulary = terms.filter(|term| !term.is_empty() && term.chars().count() <= MAX_TERM).take(MAX_VOCABULARY).collect();
  Ok(settings)
}

pub fn describe(app: &AppHandle, request: &TranscribeRequest) -> Result<Described, TranscribeError> {
  let transcript = app.state::<Transcripts>().load(&request.transcript)?;
  let settings = check(transcript.settings)?;
  let whisper = packs_of(&settings.model).any(|pack| pack.transcribe.as_ref().is_some_and(|model| model.runtime == TranscribeRuntime::Whisper));
  let graphics = whisper && !settings.cpu_only && !crate::preferences::read(app).avoid_graphics;
  Ok(Described { title: transcript.title, model: settings.model, graphics, seconds: transcript.duration_ms as f64 / 1000.0 })
}

/// Set when its job is dropped, so work on another thread stops too.
struct Stop(Arc<AtomicBool>);

impl Drop for Stop {
  fn drop(&mut self) {
    self.0.store(true, Ordering::Relaxed);
  }
}

/// Reads the sound out of the chosen file.
async fn read_source(app: &AppHandle, transcript: &Transcript, report: impl Fn(f32)) -> Result<Transcript, TranscribeError> {
  let store = app.state::<Transcripts>();
  let source = transcript.path.clone().ok_or(TranscribeError::Source)?;
  let target = store.audio(&transcript.id)?;
  let stop = Stop(Arc::new(AtomicBool::new(false)));
  let (stopped, (sender, mut progress)) = (stop.0.clone(), tokio::sync::mpsc::unbounded_channel());
  let steps = Arc::new(AtomicU64::new(0));
  let counted = steps.clone();
  let work = tauri::async_runtime::spawn_blocking(move || {
    let cancelled = || {
      counted.fetch_add(1, Ordering::Relaxed);
      stopped.load(Ordering::Relaxed)
    };
    let watch = Watch { cancelled: &cancelled, progress: &|value| {
      let _ = sender.send(value);
    } };
    decode::convert(&source, &target, &watch)
  });
  let mut before = 0;
  loop {
    match tokio::time::timeout(STALLED, progress.recv()).await {
      Ok(Some(value)) => report(value * READING),
      Ok(None) => break,
      Err(_) => {
        let now = steps.load(Ordering::Relaxed);
        if now == before {
          log::warn!("a file could not be read any further");
          return Err(TranscribeError::Format);
        }
        before = now;
      }
    }
  }
  let samples = work.await.map_err(|_| TranscribeError::Engine)??;
  drop(stop);
  store.measured(&transcript.id, samples)
}

/// Writes one transcript. A failure is noted in it, so it is still explained after a restart.
pub async fn render(app: &AppHandle, request: TranscribeRequest, report: impl Fn(f32)) -> Result<Take, TranscribeError> {
  let store = app.state::<Transcripts>();
  let result = make(app, store.load(&request.transcript)?, report).await;
  if let Err(error) = result
    && error != TranscribeError::Cancelled
    && let Ok(transcript) = store.change(&request.transcript, |transcript| transcript.error = Some(error))
  {
    changed(app, &transcript);
  }
  result
}

async fn make(app: &AppHandle, transcript: Transcript, report: impl Fn(f32)) -> Result<Take, TranscribeError> {
  let store = app.state::<Transcripts>();
  let id = transcript.id.clone();
  let mut settings = transcript.settings.clone();
  settings.cpu_only |= crate::preferences::read(app).avoid_graphics;
  let found = installed(app, Some(&settings.model)).await;
  if found.is_empty() {
    return Err(TranscribeError::NotInstalled);
  }
  let (transcript, before) = if transcript.duration_ms > 0 { (transcript, 0.0) } else { (read_source(app, &transcript, &report).await?, READING) };
  changed(app, &transcript);

  let audio = store.audio(&id)?;
  let plan = crate::load::current(app);
  let engine = app.state::<TranscribeEngine>();
  let installed_model = |(folder, pack): &(PathBuf, &'static Pack)| {
    pack.transcribe.as_ref().map(|model| Installed { folder: folder.clone(), model }).ok_or(TranscribeError::Model)
  };
  let mut language = settings.language.clone();
  let first = installed_model(&found[0])?;
  if language.is_empty() && !first.model.detector.is_empty() {
    // Every language of the family, so the right pack can be offered when it is missing.
    let all = packs_of(&settings.model).flat_map(|pack| &pack.languages).map(String::as_str).collect();
    language = engine.detect(&first, &audio, all, plan).await?;
    let heard = language.clone();
    changed(app, &store.change(&id, |transcript| transcript.language = heard)?);
  }
  let knows = |(_, pack): &&(PathBuf, &'static Pack)| language.is_empty() || pack.languages.contains(&language);
  let chosen = found.iter().find(knows).ok_or(TranscribeError::Language)?;
  let model = installed_model(chosen)?;

  let mut words: Vec<Word> = Vec::new();
  let mut heard = language.clone();
  let send = |text: String, restart: bool| drop(app.emit(TEXT_EVENT, Written { id: &id, text, restart }));
  send(String::new(), true);
  let listen = engine.transcribe(&model, &audio, &language, &settings, plan, |update| match update {
    Update::Progress(value) => report(before + (1.0 - before) * value),
    Update::Words(new) => {
      let spaced = !words.is_empty() && new.first().is_some_and(|word| !word.join);
      send(format!("{}{}", if spaced { " " } else { "" }, text::join(&new)), false);
      words.extend(new);
    }
    Update::Language(language) => heard = language,
    Update::Restart => {
      words.clear();
      send(String::new(), true);
    }
  });
  listen.await?;
  let written_by = chosen.1.id.clone();
  let (transcript, ..) = store.change_lines(&id, |transcript, lines| {
    *lines = text::lines(words);
    (transcript.language, transcript.model, transcript.edited) = (heard, written_by, false);
    Ok(())
  })?;
  changed(app, &transcript);
  Ok(Take { id: id.parse().unwrap_or_default(), duration_ms: transcript.duration_ms, peaks: Vec::new() })
}

/// Remembers which job writes a transcript, also when an old one is tried again.
pub fn queued(app: &AppHandle, request: &TranscribeRequest, job: u64) {
  let change = |transcript: &mut Transcript| (transcript.job, transcript.error) = (Some(job), None);
  match app.state::<Transcripts>().change(&request.transcript, change) {
    Ok(transcript) => changed(app, &transcript),
    Err(error) => log::warn!("job {job} not noted: {error:?}"),
  }
}

/// Queues a transcript's job.
fn start(app: &AppHandle, transcript: &Transcript) -> Result<Transcript, TranscribeError> {
  let request = serde_json::to_value(TranscribeRequest { transcript: transcript.id.clone() }).map_err(|_| TranscribeError::Request)?;
  submit(app, Submission::Transcribe, request).map_err(|_| TranscribeError::Request)?;
  app.state::<Transcripts>().load(&transcript.id)
}

/// Makes a transcript of a file and starts writing it.
fn import(app: &AppHandle, path: PathBuf, settings: Settings) -> Result<Transcript, TranscribeError> {
  let title = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
  let transcript = app.state::<Transcripts>().create(&title, SourceKind::File, Some(path), settings)?;
  start(app, &transcript)
}

/// Opens the system file picker; the path never comes from the page. `None` when it is closed.
#[tauri::command]
pub async fn transcribe_file(app: AppHandle, settings: Settings) -> Result<Option<Transcript>, TranscribeError> {
  let settings = check(settings)?;
  // Debug builds can skip the picker, so tests can import without a person.
  #[cfg(debug_assertions)]
  if let Some(path) = std::env::var_os("VOXMELODY_TEST_IMPORT").map(PathBuf::from) {
    let path = std::fs::read_to_string(&path).map(|text| PathBuf::from(text.trim())).unwrap_or(path);
    return import(&app, path, settings).map(Some);
  }
  let (sender, receiver) = tokio::sync::oneshot::channel();
  app.dialog().file().add_filter("Audio, video", &MEDIA).add_filter("*", &["*"]).pick_file(move |file| {
    let _ = sender.send(file);
  });
  let Ok(Some(file)) = receiver.await else { return Ok(None) };
  let path = file.into_path().map_err(|_| TranscribeError::Source)?;
  import(&app, path, settings).map(Some)
}

/// Makes a transcript of the file that was dropped on the window.
#[tauri::command]
pub async fn transcribe_dropped(app: AppHandle, dropped: State<'_, Dropped>, settings: Settings) -> Result<Option<Transcript>, TranscribeError> {
  let settings = check(settings)?;
  let path = dropped.0.lock().ok().and_then(|mut path| path.take());
  path.map(|path| import(&app, path, settings)).transpose()
}

/// Tells the page that files are over the window or were dropped on it.
pub fn on_drag(app: &AppHandle, event: &DragDropEvent) {
  match event {
    DragDropEvent::Enter { paths, .. } => drop(app.emit(DRAG_EVENT, !paths.is_empty())),
    DragDropEvent::Leave => drop(app.emit(DRAG_EVENT, false)),
    DragDropEvent::Drop { paths, .. } => {
      let _ = app.emit(DRAG_EVENT, false);
      let Some(path) = paths.iter().find(|path| path.is_file()) else { return };
      if let Some(mut dropped) = app.try_state::<Dropped>().as_ref().and_then(|dropped| dropped.0.lock().ok()) {
        *dropped = Some(path.clone());
      }
      let _ = app.emit(DROPPED_EVENT, ());
    }
    _ => {}
  }
}

/// Writes a transcript again, with other choices.
#[tauri::command]
pub async fn transcribe_again(app: AppHandle, id: String, settings: Settings) -> Result<Transcript, TranscribeError> {
  let settings = check(settings)?;
  let store = app.state::<Transcripts>();
  let transcript = store.change(&id, |transcript| transcript.settings = settings)?;
  if let Some(job) = transcript.job {
    crate::jobs::commands::cancel(&app, job);
  }
  start(&app, &transcript)
}

/// A recording that was cut off when the app stopped gets its length first.
#[tauri::command]
pub async fn list_transcripts(store: State<'_, Transcripts>, live: State<'_, Live>) -> Result<Vec<Transcript>, TranscribeError> {
  let recording = live.current().await;
  let mut all = store.list()?;
  for transcript in &mut all {
    if transcript.source == SourceKind::Microphone && transcript.duration_ms == 0 && Some(&transcript.id) != recording.as_ref() {
      *transcript = store.close_recording(&transcript.id)?;
    }
  }
  Ok(all)
}

#[tauri::command]
pub async fn open_transcript(store: State<'_, Transcripts>, id: String) -> Result<Opened, TranscribeError> {
  Ok(page(store.load(&id)?, store.lines(&id)?))
}

#[tauri::command]
pub async fn rename_transcript(app: AppHandle, id: String, title: String) -> Result<(), TranscribeError> {
  let title = names::title(&title).ok_or(TranscribeError::Request)?;
  let transcript = app.state::<Transcripts>().change(&id, |transcript| transcript.title = title)?;
  changed(&app, &transcript);
  Ok(())
}

#[tauri::command]
pub async fn delete_transcript(app: AppHandle, id: String) -> Result<(), TranscribeError> {
  let store = app.state::<Transcripts>();
  if let Some(job) = store.load(&id).ok().and_then(|transcript| transcript.job) {
    crate::jobs::commands::cancel(&app, job);
  }
  store.delete(&id)
}

/// Where a transcript's recording is, so the page streams it from disk. Only this file is opened to it.
#[tauri::command]
pub async fn transcript_source(app: AppHandle, id: String) -> Result<PathBuf, TranscribeError> {
  let path = app.state::<Transcripts>().audio(&id)?;
  app.asset_protocol_scope().allow_file(&path).map_err(|_| TranscribeError::Storage)?;
  Ok(path)
}

/// A change a person makes to the lines.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Edit {
  Text { line: u32, text: String },
  Split { line: u32, before: String, after: String },
  Merge { line: u32 },
}

/// Returns the lines after the change, and the line to go on in.
#[tauri::command]
pub async fn edit_transcript(app: AppHandle, id: String, edit: Edit) -> Result<(Opened, Option<u32>), TranscribeError> {
  let (transcript, lines, next) = app.state::<Transcripts>().change_lines(&id, |transcript, lines| {
    transcript.edited = true;
    match edit {
      Edit::Text { line, text } => text::edit(lines, line, &text).then_some(None).ok_or(TranscribeError::Missing),
      Edit::Split { line, before, after } => Ok(text::split(lines, line, &before, &after)),
      Edit::Merge { line } => Ok(text::merge(lines, line)),
    }
  })?;
  Ok((page(transcript, lines), next))
}

/// The text to read aloud in Voice Studio.
#[tauri::command]
pub async fn transcript_script(store: State<'_, Transcripts>, id: String) -> Result<String, TranscribeError> {
  Ok(text::script(&store.lines(&id)?))
}

/// Asks where to save. The path comes from the system dialog, never from the page.
async fn choose(app: &AppHandle, name: &str, extension: &str) -> Option<PathBuf> {
  let file = format!("{}.{extension}", names::stem(name));
  #[cfg(debug_assertions)]
  if let Some(dir) = std::env::var_os("VOXMELODY_TEST_EXPORT_DIR").map(PathBuf::from) {
    return Some(dir.join(file));
  }
  let (sender, receiver) = tokio::sync::oneshot::channel();
  app.dialog().file().add_filter(extension.to_uppercase(), &[extension]).set_file_name(file).save_file(move |picked| {
    let _ = sender.send(picked);
  });
  let mut path = receiver.await.ok()??.into_path().ok()?;
  if path.extension().is_none() {
    path.set_extension(extension);
  }
  Some(path)
}

/// Returns false when the user closes the save dialog.
#[tauri::command]
pub async fn export_transcript(app: AppHandle, id: String, choices: ExportChoices) -> Result<bool, TranscribeError> {
  let store = app.state::<Transcripts>();
  let (transcript, lines) = (store.load(&id)?, store.lines(&id)?);
  if lines.is_empty() {
    return Err(TranscribeError::Missing);
  }
  let Some(path) = choose(&app, &transcript.title, choices.format.extension()).await else { return Ok(false) };
  tokio::fs::write(&path, export::write(&transcript, &lines, choices)).await?;
  if let Err(error) = app.opener().reveal_item_in_dir(&path) {
    log::warn!("export folder not shown: {error}");
  }
  Ok(true)
}

#[tauri::command]
pub async fn start_recording(app: AppHandle, live: State<'_, Live>, settings: Settings) -> Result<Transcript, TranscribeError> {
  let transcript = live.start(&app, check(settings)?).await?;
  changed(&app, &transcript);
  Ok(transcript)
}

/// The body is 16 kHz mono 16-bit samples.
#[tauri::command]
pub async fn push_recording(live: State<'_, Live>, request: Request<'_>) -> Result<(), TranscribeError> {
  match request.body() {
    InvokeBody::Raw(samples) if samples.len().is_multiple_of(2) => live.push(samples).await,
    _ => Err(TranscribeError::Request),
  }
}

/// Ends the recording, then writes it once more as a whole, which is more accurate than live.
#[tauri::command]
pub async fn stop_recording(app: AppHandle, live: State<'_, Live>) -> Result<Transcript, TranscribeError> {
  let transcript = live.stop(&app).await?;
  if transcript.duration_ms == 0 || installed(&app, Some(&transcript.settings.model)).await.is_empty() {
    return Ok(transcript);
  }
  start(&app, &transcript)
}
