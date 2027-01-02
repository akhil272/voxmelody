//! Every render waits here for its lane, so the page never holds a job.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Notify;

use crate::takes::Take;

const FILE: &str = "jobs.json";
const TEMPORARY: &str = "jobs.part";
/// Finished jobs kept for the activity list.
const HISTORY: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JobKind {
  /// A short sample someone is waiting to hear.
  Preview,
  Voice,
  Music,
  Song,
  Mix,
  Transcript,
}

impl JobKind {
  /// Jobs someone is waiting for go ahead of the rest in their lane.
  fn is_interactive(self) -> bool {
    self == Self::Preview
  }
}

/// Two jobs in one lane never run at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Lane {
  Processor,
  Graphics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JobState {
  Waiting,
  Running,
  Finished,
  Failed,
  Cancelled,
  /// Interrupted by quitting or a crash; offered again at the next start.
  Stopped,
}

impl JobState {
  pub fn is_done(self) -> bool {
    !matches!(self, Self::Waiting | Self::Running)
  }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
  pub id: u64,
  pub kind: JobKind,
  pub lane: Lane,
  pub title: String,
  pub state: JobState,
  pub progress: f32,
  /// A stable error code when the job failed.
  pub error: Option<String>,
  pub result: Option<Take>,
  pub created_ms: u64,
  pub finished_ms: Option<u64>,
  /// System memory the job is expected to use.
  #[serde(default)]
  pub memory: u64,
}

/// A job with what it needs to run again.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
  job: Job,
  request: Value,
}

#[derive(Default)]
struct Inner {
  records: Vec<Record>,
  next: u64,
  /// Running jobs asked to stop.
  cancelling: HashSet<u64>,
  /// No job starts but samples someone is waiting to hear; the running one finishes.
  paused: bool,
}

impl Inner {
  fn get(&mut self, id: u64) -> Option<&mut Job> {
    self.records.iter_mut().map(|record| &mut record.job).find(|job| job.id == id)
  }

  /// True when the other lane is running a job.
  fn other_lane_busy(&self, lane: Lane) -> bool {
    self.records.iter().any(|record| record.job.lane != lane && record.job.state == JobState::Running)
  }

  /// The job that may start next in a lane, if the lane is free.
  fn next_in(&self, lane: Lane) -> Option<u64> {
    let jobs = self.records.iter().map(|record| &record.job).filter(|job| job.lane == lane);
    if jobs.clone().any(|job| job.state == JobState::Running) {
      return None;
    }
    // Waiting jobs start in the order listed, which the user may change.
    let waiting = jobs.enumerate().filter(|(_, job)| job.state == JobState::Waiting);
    let allowed = waiting.filter(|(_, job)| !self.paused || job.kind.is_interactive());
    allowed.min_by_key(|(position, job)| (!job.kind.is_interactive(), *position)).map(|(_, job)| job.id)
  }

  /// Keeps unfinished jobs and the newest finished ones.
  fn prune(&mut self) {
    let mut kept = 0;
    let mut newest_first: Vec<_> = self.records.drain(..).rev().collect();
    newest_first.retain(|record| {
      let job = &record.job;
      if !job.state.is_done() || job.state == JobState::Stopped {
        return true;
      }
      // A sample is heard once, never listed.
      if job.kind.is_interactive() {
        return false;
      }
      kept += 1;
      kept <= HISTORY
    });
    newest_first.reverse();
    self.records = newest_first;
  }
}

pub type Listener = Box<dyn Fn(&Job) + Send + Sync>;
/// Decides whether a job may start while the other lane is busy. Never touches the queue.
pub type Gate = Box<dyn Fn(&Job) -> bool + Send + Sync>;

/// How often a job held back for memory looks again.
const RECHECK: std::time::Duration = std::time::Duration::from_secs(2);

pub struct Queue {
  inner: Mutex<Inner>,
  changed: Notify,
  file: Option<PathBuf>,
  listener: Listener,
  gate: Gate,
}

fn now_ms() -> u64 {
  SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis() as u64)
}

fn load(file: &Path) -> Vec<Record> {
  std::fs::read(file).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default()
}

impl Queue {
  /// `dir` keeps jobs across restarts; jobs that were running are marked stopped.
  pub fn new(dir: Option<&Path>, listener: Listener, gate: Gate) -> Self {
    let file = dir.map(|dir| dir.join(FILE));
    let mut records = file.as_deref().map(load).unwrap_or_default();
    for record in &mut records {
      if !record.job.state.is_done() {
        record.job.state = JobState::Stopped;
        record.job.progress = 0.0;
      }
    }
    let next = records.iter().map(|record| record.job.id).max().unwrap_or(0) + 1;
    let queue = Self { inner: Mutex::new(Inner { records, next, cancelling: HashSet::new(), paused: false }), changed: Notify::new(), file, listener, gate };
    if let Ok(mut inner) = queue.inner.lock() {
      inner.prune();
      queue.save(&inner);
    }
    queue
  }

  /// Whether a running job was asked to stop, for jobs that check between steps.
  pub fn is_cancelling(&self, id: u64) -> bool {
    self.lock().cancelling.contains(&id)
  }

  fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
    self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
  }

  /// Written whole after every change of state, so a crash never leaves half a file.
  fn save(&self, inner: &Inner) {
    let Some(file) = &self.file else { return };
    let write = || -> std::io::Result<()> {
      let temporary = file.with_file_name(TEMPORARY);
      std::fs::write(&temporary, serde_json::to_vec(&inner.records)?)?;
      std::fs::rename(temporary, file)
    };
    if let Err(error) = write() {
      log::warn!("jobs not saved: {error}");
    }
  }

  fn changed(&self, inner: &mut Inner, id: u64, persist: bool) {
    if let Some(job) = inner.get(id) {
      (self.listener)(job);
    }
    if persist {
      inner.prune();
      self.save(inner);
    }
    self.changed.notify_waiters();
  }

  pub fn add(&self, kind: JobKind, lane: Lane, memory: u64, title: &str, request: Value) -> u64 {
    let mut inner = self.lock();
    let id = inner.next;
    inner.next += 1;
    let job = Job {
      id,
      kind,
      lane,
      title: title.to_string(),
      state: JobState::Waiting,
      progress: 0.0,
      error: None,
      result: None,
      created_ms: now_ms(),
      finished_ms: None,
      memory,
    };
    inner.records.push(Record { job, request });
    self.changed(&mut inner, id, true);
    id
  }

  /// Waits for the job's turn in its lane, and for room beside the other lane.
  /// False when it was cancelled first. A job alone never waits for memory.
  pub async fn start(&self, id: u64) -> bool {
    loop {
      let notified = self.changed.notified();
      tokio::pin!(notified);
      notified.as_mut().enable();
      {
        let mut inner = self.lock();
        let Some(job) = inner.get(id) else { return false };
        if job.state != JobState::Waiting {
          return false;
        }
        let lane = job.lane;
        let turn = inner.next_in(lane) == Some(id);
        let room = !inner.other_lane_busy(lane) || inner.get(id).is_some_and(|job| (self.gate)(job));
        if turn && room {
          if let Some(job) = inner.get(id) {
            job.state = JobState::Running;
          }
          self.changed(&mut inner, id, true);
          return true;
        }
      }
      // Free memory changes without the queue knowing.
      tokio::select! {
        () = &mut notified => {}
        () = tokio::time::sleep(RECHECK) => {}
      }
    }
  }

  pub fn progress(&self, id: u64, value: f32) {
    let mut inner = self.lock();
    if let Some(job) = inner.get(id).filter(|job| job.state == JobState::Running) {
      job.progress = value.clamp(0.0, 1.0);
      self.changed(&mut inner, id, false);
    }
  }

  /// `error` is a stable code; "cancelled" ends the job as cancelled.
  pub fn finish(&self, id: u64, result: Result<Take, String>) {
    let mut inner = self.lock();
    inner.cancelling.remove(&id);
    let Some(job) = inner.get(id) else { return };
    if job.state.is_done() {
      return;
    }
    job.finished_ms = Some(now_ms());
    match result {
      Ok(take) => {
        job.state = JobState::Finished;
        job.progress = 1.0;
        job.result = Some(take);
      }
      Err(code) if code == "cancelled" => job.state = JobState::Cancelled,
      Err(code) => {
        job.state = JobState::Failed;
        job.error = Some(code);
      }
    }
    self.changed(&mut inner, id, true);
  }

  /// Cancels a waiting job and returns the running one's kind, which its engine must stop.
  pub fn cancel(&self, id: u64) -> Option<JobKind> {
    let mut inner = self.lock();
    let job = inner.get(id)?;
    match job.state {
      JobState::Waiting | JobState::Stopped => {
        job.state = JobState::Cancelled;
        job.finished_ms = Some(now_ms());
        self.changed(&mut inner, id, true);
        None
      }
      JobState::Running => {
        let kind = job.kind;
        inner.cancelling.insert(id);
        self.changed.notify_waiters();
        Some(kind)
      }
      _ => None,
    }
  }

  /// Waits until a running job is asked to stop.
  pub async fn cancelled(&self, id: u64) {
    loop {
      let notified = self.changed.notified();
      tokio::pin!(notified);
      notified.as_mut().enable();
      if self.lock().cancelling.contains(&id) {
        return;
      }
      notified.await;
    }
  }

  /// Holds every waiting job, or lets them start again.
  pub fn set_paused(&self, paused: bool) {
    self.lock().paused = paused;
    self.changed.notify_waiters();
  }

  pub fn is_paused(&self) -> bool {
    self.lock().paused
  }

  /// Moves a waiting job to just before `before`, or to the end. False when it is not waiting.
  pub fn move_before(&self, id: u64, before: Option<u64>) -> bool {
    let mut inner = self.lock();
    let Some(from) = inner.records.iter().position(|record| record.job.id == id && record.job.state == JobState::Waiting)
    else {
      return false;
    };
    let record = inner.records.remove(from);
    let to = before
      .and_then(|before| inner.records.iter().position(|record| record.job.id == before))
      .unwrap_or(inner.records.len());
    inner.records.insert(to, record);
    self.save(&inner);
    self.changed.notify_waiters();
    true
  }

  /// Jobs that are running or waiting, with their kinds.
  pub fn active(&self) -> Vec<(u64, JobKind)> {
    let inner = self.lock();
    let active = inner.records.iter().map(|record| &record.job).filter(|job| !job.state.is_done());
    active.map(|job| (job.id, job.kind)).collect()
  }

  /// Marks every unfinished job stopped, so it is offered again at the next start.
  pub fn stop_all(&self) {
    let mut inner = self.lock();
    let ids: Vec<_> = inner.records.iter().filter(|record| !record.job.state.is_done()).map(|r| r.job.id).collect();
    for id in ids {
      if let Some(job) = inner.get(id) {
        job.state = JobState::Stopped;
        job.progress = 0.0;
        self.changed(&mut inner, id, false);
      }
    }
    inner.prune();
    self.save(&inner);
    self.changed.notify_waiters();
  }

  /// Removes a job that is not running and returns what it needs to run again.
  pub fn take(&self, id: u64) -> Option<(JobKind, Value)> {
    let mut inner = self.lock();
    let index = inner.records.iter().position(|record| record.job.id == id && record.job.state.is_done())?;
    let record = inner.records.remove(index);
    inner.prune();
    self.save(&inner);
    Some((record.job.kind, record.request))
  }

  pub fn stopped(&self) -> Vec<u64> {
    let inner = self.lock();
    let stopped = inner.records.iter().filter(|record| record.job.state == JobState::Stopped);
    stopped.map(|record| record.job.id).collect()
  }

  pub fn list(&self) -> Vec<Job> {
    self.lock().records.iter().map(|record| record.job.clone()).collect()
  }

  pub fn is_busy(&self) -> bool {
    !self.active().is_empty()
  }

  /// Waits until the job ends.
  pub async fn wait(&self, id: u64) -> Option<Job> {
    loop {
      let notified = self.changed.notified();
      tokio::pin!(notified);
      notified.as_mut().enable();
      {
        let mut inner = self.lock();
        let job = inner.get(id)?;
        if job.state.is_done() {
          return Some(job.clone());
        }
      }
      notified.await;
    }
  }
}

#[cfg(test)]
mod tests {
  use std::sync::Arc;

  use super::*;

  fn queue(dir: Option<&Path>) -> Arc<Queue> {
    Arc::new(Queue::new(dir, Box::new(|_| {}), Box::new(|_| true)))
  }

  fn take() -> Take {
    Take { id: 7, duration_ms: 1000, peaks: vec![] }
  }

  fn state(queue: &Queue, id: u64) -> JobState {
    queue.list().into_iter().find(|job| job.id == id).unwrap().state
  }

  #[tokio::test]
  async fn runs_one_job_per_lane() {
    let queue = queue(None);
    let first = queue.add(JobKind::Voice, Lane::Processor, 0, "One", Value::Null);
    let second = queue.add(JobKind::Voice, Lane::Processor, 0, "Two", Value::Null);
    let music = queue.add(JobKind::Music, Lane::Graphics, 0, "Song", Value::Null);
    assert!(queue.start(first).await);
    assert!(queue.start(music).await);
    let waiting = tokio::spawn({
      let queue = queue.clone();
      async move { queue.start(second).await }
    });
    tokio::task::yield_now().await;
    assert_eq!(state(&queue, second), JobState::Waiting);
    queue.finish(first, Ok(take()));
    assert!(waiting.await.unwrap());
    assert_eq!(state(&queue, second), JobState::Running);
  }

  #[tokio::test]
  async fn holds_the_other_lane_without_room() {
    let queue = Arc::new(Queue::new(None, Box::new(|_| {}), Box::new(|_| false)));
    let music = queue.add(JobKind::Music, Lane::Graphics, 0, "Song", Value::Null);
    assert!(queue.start(music).await, "a job alone never waits for memory");
    let voice = queue.add(JobKind::Voice, Lane::Processor, 0, "Voice", Value::Null);
    let held = tokio::spawn({
      let queue = queue.clone();
      async move { queue.start(voice).await }
    });
    tokio::task::yield_now().await;
    assert_eq!(state(&queue, voice), JobState::Waiting);
    queue.finish(music, Ok(take()));
    assert!(held.await.unwrap());
  }

  #[tokio::test]
  async fn previews_go_first() {
    let queue = queue(None);
    let running = queue.add(JobKind::Voice, Lane::Processor, 0, "Long", Value::Null);
    assert!(queue.start(running).await);
    let bulk = queue.add(JobKind::Voice, Lane::Processor, 0, "Bulk", Value::Null);
    let preview = queue.add(JobKind::Preview, Lane::Processor, 0, "Sample", Value::Null);
    queue.finish(running, Ok(take()));
    assert_eq!(queue.lock().next_in(Lane::Processor), Some(preview));
    assert!(queue.start(preview).await);
    queue.finish(preview, Ok(take()));
    assert!(queue.start(bulk).await);
  }

  #[tokio::test]
  async fn cancels_waiting_and_reports_running() {
    let queue = queue(None);
    let running = queue.add(JobKind::Music, Lane::Graphics, 0, "A", Value::Null);
    let waiting = queue.add(JobKind::Music, Lane::Graphics, 0, "B", Value::Null);
    assert!(queue.start(running).await);
    assert_eq!(queue.cancel(waiting), None);
    assert!(!queue.start(waiting).await);
    assert_eq!(queue.cancel(running), Some(JobKind::Music));
    queue.finish(running, Err("cancelled".into()));
    assert_eq!(state(&queue, running), JobState::Cancelled);
    assert!(queue.wait(running).await.is_some());
  }

  #[tokio::test]
  async fn offers_interrupted_jobs_after_restart() {
    let dir = tempfile::tempdir().unwrap();
    let request = serde_json::json!({ "text": "Hello" });
    {
      let queue = queue(Some(dir.path()));
      let done = queue.add(JobKind::Voice, Lane::Processor, 0, "Done", Value::Null);
      assert!(queue.start(done).await);
      queue.finish(done, Ok(take()));
      let running = queue.add(JobKind::Voice, Lane::Processor, 0, "Running", request.clone());
      assert!(queue.start(running).await);
      queue.add(JobKind::Voice, Lane::Processor, 0, "Waiting", Value::Null);
    }
    let queue = queue(Some(dir.path()));
    let stopped = queue.stopped();
    assert_eq!(stopped.len(), 2);
    assert_eq!(queue.take(stopped[0]), Some((JobKind::Voice, request)));
    let next = queue.add(JobKind::Voice, Lane::Processor, 0, "New", Value::Null);
    assert!(next > stopped[1]);
    std::fs::write(dir.path().join(FILE), "{broken").unwrap();
    assert!(Queue::new(Some(dir.path()), Box::new(|_| {}), Box::new(|_| true)).list().is_empty());
  }

  #[tokio::test]
  async fn keeps_ten_finished_and_no_previews() {
    let queue = queue(None);
    for kind in [JobKind::Preview].into_iter().chain(std::iter::repeat_n(JobKind::Voice, 12)) {
      let id = queue.add(kind, Lane::Processor, 0, "Job", Value::Null);
      assert!(queue.start(id).await);
      queue.finish(id, Err("engine".into()));
    }
    let jobs = queue.list();
    assert_eq!(jobs.len(), HISTORY);
    assert!(jobs.iter().all(|job| job.kind == JobKind::Voice && job.error.as_deref() == Some("engine")));
    assert!(jobs.windows(2).all(|pair| pair[0].id < pair[1].id));
  }

  #[test]
  fn waits_while_paused_and_starts_in_the_order_set() {
    let queue = Queue::new(None, Box::new(|_| {}), Box::new(|_| true));
    let first = queue.add(JobKind::Voice, Lane::Processor, 0, "One", Value::Null);
    let second = queue.add(JobKind::Voice, Lane::Processor, 0, "Two", Value::Null);
    let third = queue.add(JobKind::Voice, Lane::Processor, 0, "Three", Value::Null);
    queue.set_paused(true);
    assert_eq!(queue.lock().next_in(Lane::Processor), None);
    let sample = queue.add(JobKind::Preview, Lane::Processor, 0, "Sample", Value::Null);
    assert_eq!(queue.lock().next_in(Lane::Processor), Some(sample));
    queue.cancel(sample);
    queue.set_paused(false);
    assert!(queue.move_before(third, Some(first)));
    assert_eq!(queue.lock().next_in(Lane::Processor), Some(third));
    assert!(queue.move_before(third, None));
    assert_eq!(queue.lock().next_in(Lane::Processor), Some(first));
    let order: Vec<u64> = queue.list().iter().filter(|job| job.state == JobState::Waiting).map(|job| job.id).collect();
    assert_eq!(order, vec![first, second, third]);
  }
}
