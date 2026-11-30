use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};

use super::queue::{Job, JobKind, Lane, Queue};
use super::Submission;
use crate::mix::commands::{self as mix, MixRequest};
use crate::music::commands::{self as music, MusicRequest};
use crate::music::engine::MusicEngine;
use crate::voice::commands::{self as voice, SpeechRequest};
use crate::voice::engine::VoiceEngine;

const CHANGED_EVENT: &str = "jobs://changed";
const REQUEST: &str = "request";
const CANCELLED: &str = "cancelled";

/// `persist` keeps jobs across restarts; a second copy of the app, such as the assistant, never does.
pub fn setup(app: &AppHandle, persist: bool) -> Result<(), Box<dyn std::error::Error>> {
  let dir = crate::models::commands::data_dir(app)?;
  std::fs::create_dir_all(&dir)?;
  let handle = app.clone();
  let listener = Box::new(move |job: &Job| {
    let _ = handle.emit(CHANGED_EVENT, job);
    crate::background::report(&handle, job);
  });
  app.manage(Queue::new(persist.then_some(dir.as_path()), listener));
  Ok(())
}

/// The stable code of a studio's error.
fn code(error: impl Serialize) -> String {
  serde_json::to_value(error).ok().and_then(|value| value.as_str().map(String::from)).unwrap_or_else(|| "engine".into())
}

fn parse<T: DeserializeOwned>(request: &Value) -> Result<T, String> {
  serde_json::from_value(request.clone()).map_err(|_| REQUEST.to_string())
}

/// The job's kind, lane and title, or the reason it cannot be queued.
fn describe(app: &AppHandle, submission: Submission, request: &Value) -> Result<(JobKind, Lane, String), String> {
  match submission {
    Submission::Speech => {
      let request: SpeechRequest = parse(request)?;
      voice::check(&request).map_err(code)?;
      let kind = if request.preview { JobKind::Preview } else { JobKind::Voice };
      Ok((kind, Lane::Processor, voice::title(&request)))
    }
    Submission::Music => {
      let request: MusicRequest = parse(request)?;
      music::check(&request).map_err(code)?;
      let kind = if request.song.is_some() { JobKind::Song } else { JobKind::Music };
      let lane = if request.options.cpu_only { Lane::Processor } else { Lane::Graphics };
      Ok((kind, lane, music::title(&request)))
    }
    Submission::Mix => {
      let request: MixRequest = parse(request)?;
      mix::check(&request).map_err(code)?;
      Ok((JobKind::Mix, Lane::Processor, mix::title(app, &request)))
    }
  }
}

fn submission(kind: JobKind) -> Submission {
  match kind {
    JobKind::Preview | JobKind::Voice => Submission::Speech,
    JobKind::Music | JobKind::Song => Submission::Music,
    JobKind::Mix => Submission::Mix,
  }
}

async fn run(app: &AppHandle, id: u64, submission: Submission, request: Value) -> Result<crate::takes::Take, String> {
  let queue = app.state::<Queue>();
  let report = |value: f32| queue.progress(id, value);
  match submission {
    Submission::Speech => voice::render(app, parse(&request)?, report).await.map_err(code),
    Submission::Music => music::render(app, parse(&request)?, report).await.map_err(code),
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
  let (kind, lane, title) = describe(app, submission, &request)?;
  let id = app.state::<Queue>().add(kind, lane, &title, request.clone());
  let app = app.clone();
  tauri::async_runtime::spawn(async move {
    let queue = app.state::<Queue>();
    if queue.start(id).await {
      let result = run(&app, id, submission, request).await;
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
    Some(JobKind::Mix) | None => {}
  }
}

/// Stops every job, for quitting; they are offered again at the next start.
pub fn stop_all(app: &AppHandle) {
  let queue = app.state::<Queue>();
  queue.stop_all();
  app.state::<VoiceEngine>().cancel();
  app.state::<MusicEngine>().cancel();
}

/// Queues a finished, failed or stopped job again.
fn again(app: &AppHandle, id: u64) -> Result<u64, String> {
  let (kind, request) = app.state::<Queue>().take(id).ok_or_else(|| REQUEST.to_string())?;
  submit(app, submission(kind), request)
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

#[tauri::command]
pub fn discard_jobs(queue: State<'_, Queue>) {
  for id in queue.stopped() {
    queue.take(id);
  }
}
