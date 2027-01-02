use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};

use super::queue::{Job, JobKind, Lane, Queue};
use super::speeds::{self, Speeds};
use super::Submission;
use crate::mix::commands::{self as mix, MixRequest};
use crate::music::commands::{self as music, MusicRequest};
use crate::music::engine::MusicEngine;
use crate::projects::render::{self as project, ProjectRequest};
use crate::projects::store::Projects;
use crate::transcribe::commands::{self as transcribe, TranscribeRequest};
use crate::transcribe::engine::TranscribeEngine;
use crate::voice::commands::{self as voice, SpeechRequest};
use crate::voice::engine::VoiceEngine;

const CHANGED_EVENT: &str = "jobs://changed";
const REQUEST: &str = "request";
const CANCELLED: &str = "cancelled";
/// Speech and mixes are small beside any music model.
const SMALL_JOB_MEMORY: u64 = 1024 * 1024 * 1024;

/// What the queue needs to know about a request.
struct Described {
  kind: JobKind,
  lane: Lane,
  title: String,
  /// System memory the job is expected to use.
  memory: u64,
  /// The model, for render speeds; empty for a mix.
  model: String,
  /// How much there is to render: characters of speech, or seconds of music or of a recording.
  units: f64,
}

/// What a render's speed is filed under.
fn speed_key(app: &AppHandle, model: &str, lane: Lane) -> String {
  let load = serde_json::to_value(crate::preferences::read(app).load).ok();
  let load = load.as_ref().and_then(Value::as_str).unwrap_or_default().to_string();
  let device = if lane == Lane::Graphics { "graphics" } else { "processor" };
  speeds::key(model, device, &load)
}

/// `persist` keeps jobs across restarts; a second copy of the app, such as the assistant, never does.
pub fn setup(app: &AppHandle, persist: bool) -> Result<(), Box<dyn std::error::Error>> {
  let dir = crate::models::commands::data_dir(app)?;
  std::fs::create_dir_all(&dir)?;
  let handle = app.clone();
  let listener = Box::new(move |job: &Job| {
    let _ = handle.emit(CHANGED_EVENT, job);
    crate::background::report(&handle, job);
  });
  let handle = app.clone();
  // Both lanes run together only when the load setting allows it and memory is free.
  let gate = Box::new(move |job: &Job| {
    crate::load::current(&handle).both_lanes && crate::load::fits(job.memory, crate::load::Computer::now())
  });
  app.manage(Queue::new(persist.then_some(dir.as_path()), listener, gate));
  app.manage(Speeds::new(persist.then_some(dir.as_path())));
  Ok(())
}

/// The stable code of a studio's error.
fn code(error: impl Serialize) -> String {
  serde_json::to_value(error).ok().and_then(|value| value.as_str().map(String::from)).unwrap_or_else(|| "engine".into())
}

fn parse<T: DeserializeOwned>(request: &Value) -> Result<T, String> {
  serde_json::from_value(request.clone()).map_err(|_| REQUEST.to_string())
}

/// What the queue needs to know, or the reason the request cannot be queued.
fn describe(app: &AppHandle, submission: Submission, request: &Value) -> Result<Described, String> {
  match submission {
    Submission::Speech => {
      let request: SpeechRequest = parse(request)?;
      voice::check(&request).map_err(code)?;
      let kind = if request.is_preview() { JobKind::Preview } else { JobKind::Voice };
      let units = voice::spoken(&request).chars().count() as f64;
      let title = voice::title(&request);
      let lane = if voice::uses_graphics(app, [request.model.as_str()]) { Lane::Graphics } else { Lane::Processor };
      Ok(Described { kind, lane, title, memory: SMALL_JOB_MEMORY, model: request.model, units })
    }
    Submission::Music => {
      let request: MusicRequest = parse(request)?;
      music::check(&request).map_err(code)?;
      let kind = if request.song.is_some() { JobKind::Song } else { JobKind::Music };
      let processor = request.options.cpu_only || crate::preferences::read(app).avoid_graphics;
      let lane = if processor { Lane::Processor } else { Lane::Graphics };
      let (title, memory, units) = (music::title(&request), music::memory(&request), f64::from(music::seconds(&request)));
      Ok(Described { kind, lane, title, memory, model: request.model, units })
    }
    Submission::Project => {
      let request: ProjectRequest = parse(request)?;
      let found = app.state::<Projects>().load(&request.project).map_err(|_| REQUEST.to_string())?;
      let pending = found.out_of_date();
      let units = pending.iter().map(|(index, _)| found.sentences[*index].text.chars().count()).sum::<usize>() as f64;
      let (title, model) = (found.title.clone(), found.voice.model.clone());
      let kind = if request.interactive { JobKind::Preview } else { JobKind::Voice };
      let models: Vec<String> = found.sentences.iter().map(|sentence| found.settings_of(sentence).model).collect();
      let graphics = voice::uses_graphics(app, models.iter().map(String::as_str));
      let lane = if graphics { Lane::Graphics } else { Lane::Processor };
      Ok(Described { kind, lane, title, memory: SMALL_JOB_MEMORY, model, units })
    }
    Submission::Transcribe => {
      let request: TranscribeRequest = parse(request)?;
      let found = transcribe::describe(app, &request).map_err(code)?;
      let lane = if found.graphics { Lane::Graphics } else { Lane::Processor };
      let (title, model, units) = (found.title, found.model, found.seconds);
      Ok(Described { kind: JobKind::Transcript, lane, title, memory: SMALL_JOB_MEMORY, model, units })
    }
    Submission::Mix => {
      let request: MixRequest = parse(request)?;
      mix::check(&request).map_err(code)?;
      let title = mix::title(app, &request);
      let (model, units) = (String::new(), 0.0);
      Ok(Described { kind: JobKind::Mix, lane: Lane::Processor, title, memory: SMALL_JOB_MEMORY, model, units })
    }
  }
}

/// What a stored job asked for; a project render is a voice job with a project in its request.
fn submission(kind: JobKind, request: &Value) -> Submission {
  match kind {
    JobKind::Preview | JobKind::Voice if request.get("project").is_some() => Submission::Project,
    JobKind::Preview | JobKind::Voice => Submission::Speech,
    JobKind::Music | JobKind::Song => Submission::Music,
    JobKind::Mix => Submission::Mix,
    JobKind::Transcript => Submission::Transcribe,
  }
}

async fn run(app: &AppHandle, id: u64, submission: Submission, request: Value) -> Result<crate::takes::Take, String> {
  let queue = app.state::<Queue>();
  let report = |value: f32| queue.progress(id, value);
  match submission {
    Submission::Speech => voice::render(app, parse(&request)?, report).await.map_err(code),
    Submission::Music => music::render(app, parse(&request)?, report).await.map_err(code),
    Submission::Project => project::render(app, parse(&request)?, id, report).await.map_err(code),
    // Its engine lives only as long as the work, so both end together.
    Submission::Transcribe => {
      let request = parse(&request)?;
      tokio::select! {
        result = transcribe::render(app, request, report) => result.map_err(code),
        () = queue.cancelled(id) => Err(CANCELLED.into()),
      }
    }
    // A mix holds no engine, so it is simply dropped when cancelled.
    Submission::Mix => {
      let request = parse(&request)?;
      tokio::select! {
        result = mix::render(app, request) => result.map_err(code),
        () = queue.cancelled(id) => Err(CANCELLED.into()),
      }
    }
  }
}

/// Checks and queues a request; it runs once its lane is free.
pub fn submit(app: &AppHandle, submission: Submission, request: Value) -> Result<u64, String> {
  let Described { kind, lane, title, memory, model, units } = describe(app, submission, &request)?;
  let id = app.state::<Queue>().add(kind, lane, memory, &title, request.clone());
  if submission == Submission::Transcribe {
    transcribe::queued(app, &parse(&request)?, id);
  }
  let app = app.clone();
  tauri::async_runtime::spawn(async move {
    let queue = app.state::<Queue>();
    if queue.start(id).await {
      // An idle voice engine gives its memory to a music job that would otherwise be tight.
      if submission == Submission::Music && !crate::load::fits(memory, crate::load::Computer::now()) {
        app.state::<crate::voice::engine::VoiceEngine>().release_idle().await;
      }
      let started = std::time::Instant::now();
      let result = run(&app, id, submission, request).await;
      // Samples include the engine starting, so only full renders teach the estimate.
      if result.is_ok() && kind != JobKind::Preview && submission != Submission::Project && !model.is_empty() {
        let key = speed_key(&app, &model, lane);
        app.state::<Speeds>().record(&key, units, started.elapsed().as_secs_f64());
      }
      queue.finish(id, result);
    }
  });
  Ok(id)
}

/// Queues a request and waits for it, for the assistant.
pub async fn render(app: &AppHandle, submission: Submission, request: Value) -> Result<crate::takes::Take, String> {
  let id = submit(app, submission, request)?;
  let job = app.state::<Queue>().wait(id).await.ok_or_else(|| REQUEST.to_string())?;
  job.result.ok_or_else(|| job.error.unwrap_or_else(|| CANCELLED.into()))
}

/// Stops a job; a running one's engine is stopped too.
pub fn cancel(app: &AppHandle, id: u64) {
  match app.state::<Queue>().cancel(id) {
    Some(JobKind::Preview | JobKind::Voice) => app.state::<VoiceEngine>().cancel(),
    Some(JobKind::Music | JobKind::Song) => app.state::<MusicEngine>().cancel(),
    Some(JobKind::Mix | JobKind::Transcript) | None => {}
  }
}

/// Stops every job, for quitting; they are offered again at the next start.
pub fn stop_all(app: &AppHandle) {
  let queue = app.state::<Queue>();
  queue.stop_all();
  app.state::<VoiceEngine>().cancel();
  app.state::<MusicEngine>().cancel();
  app.state::<TranscribeEngine>().cancel();
}

/// Queues a finished, failed or stopped job again.
fn again(app: &AppHandle, id: u64) -> Result<u64, String> {
  let (kind, request) = app.state::<Queue>().take(id).ok_or_else(|| REQUEST.to_string())?;
  submit(app, submission(kind, &request), request)
}

/// Seconds a request is expected to take, once its model has run on this computer.
#[tauri::command]
pub fn estimate_render(app: AppHandle, submission: Submission, request: Value) -> Option<u64> {
  let described = describe(&app, submission, &request).ok()?;
  if described.model.is_empty() {
    return None;
  }
  let key = speed_key(&app, &described.model, described.lane);
  app.state::<Speeds>().estimate(&key, described.units)
}

#[tauri::command]
pub fn list_jobs(queue: State<'_, Queue>) -> Vec<Job> {
  queue.list()
}

#[tauri::command]
pub fn cancel_job(app: AppHandle, id: u64) {
  cancel(&app, id);
}

#[tauri::command]
pub fn retry_job(app: AppHandle, id: u64) -> Result<u64, String> {
  again(&app, id)
}

/// Starts every job that was stopped by quitting or a crash.
#[tauri::command]
pub fn resume_jobs(app: AppHandle) {
  for id in app.state::<Queue>().stopped() {
    if let Err(code) = again(&app, id) {
      log::warn!("job {id} not resumed: {code}");
    }
  }
}

/// Holds the queue: the running job finishes and the rest wait.
#[tauri::command]
pub fn pause_queue(queue: State<'_, Queue>, paused: bool) {
  queue.set_paused(paused);
}

#[tauri::command]
pub fn queue_paused(queue: State<'_, Queue>) -> bool {
  queue.is_paused()
}

/// Moves a waiting job to just before another, or to the end.
#[tauri::command]
pub fn move_job(queue: State<'_, Queue>, id: u64, before: Option<u64>) -> bool {
  queue.move_before(id, before)
}

#[tauri::command]
pub fn discard_jobs(queue: State<'_, Queue>) {
  for id in queue.stopped() {
    queue.take(id);
  }
}
