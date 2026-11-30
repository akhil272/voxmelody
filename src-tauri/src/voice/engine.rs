use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::sync::{Mutex, MutexGuard, watch};

use super::error::VoiceError;
use crate::audio::{CHANNELS, wav};
use crate::load::{Plan, Priority};

/// The family that runs in the audio engine rather than the voice engine.
const AUDIO_CPP_FAMILY: &str = "zonos3";
/// ZONOS3's own pace, measured at about 17.6 UTF-8 bytes per second of speech.
const NATURAL_RATE: f32 = 17.6;
const WAVEFORM_BARS: usize = 160;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Request<'a> {
  pub family: &'a str,
  pub model: &'a str,
  pub text: &'a str,
  pub language: &'a str,
  pub speaker: i32,
  pub speed: f32,
  pub pause: f32,
  pub threads: u32,
  pub steps: u32,
  /// A recording of the voice to speak in, for cloned voices.
  pub reference: Option<&'a Path>,
  /// A preset voice's speaker embedding, for the audio engine.
  #[serde(skip)]
  pub embedding: Option<&'a str>,
  pub output: &'a Path,
}

/// A speech request for the audio engine, which exits after it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AudioCppRequest<'a> {
  op: &'static str,
  family: &'a str,
  file: &'a str,
  text: &'a str,
  voice: &'a str,
  /// Zero keeps the model's own pace.
  speaking_rate: f32,
  threads: u32,
  models: &'a Path,
  output: &'a Path,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "event", rename_all = "camelCase")]
enum AudioCppEvent {
  Device,
  Progress { value: f32 },
  Done { rate: u32 },
  Error { code: String },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "event", rename_all = "camelCase")]
enum Event {
  Progress { value: f32 },
  #[serde(rename_all = "camelCase")]
  Done { duration_ms: u64, peaks: Vec<f32> },
  Error { code: VoiceError },
}

#[derive(Debug)]
pub struct Speech {
  pub duration_ms: u64,
  pub peaks: Vec<f32>,
}

struct Process {
  child: Child,
  stdin: ChildStdin,
  stdout: Lines<BufReader<ChildStdout>>,
  dir: PathBuf,
  priority: Priority,
}

#[derive(Default)]
struct Slot {
  process: Option<Process>,
  /// Counts uses so an old idle timer never stops a newer session.
  uses: u64,
}

pub struct VoiceEngine {
  program: PathBuf,
  /// The audio engine, for families the voice engine does not run.
  audio: PathBuf,
  slot: Arc<Mutex<Slot>>,
  cancel: watch::Sender<u64>,
}

/// While held, the engine is stopped and cannot restart.
pub struct Suspended<'a>(#[allow(dead_code)] MutexGuard<'a, Slot>);

impl VoiceEngine {
  pub fn new(program: PathBuf, audio: PathBuf) -> Self {
    Self { program, audio, slot: Arc::default(), cancel: watch::Sender::new(0) }
  }

  /// Stops current and queued requests.
  pub fn cancel(&self) {
    self.cancel.send_modify(|count| *count += 1);
  }

  /// Releases the model files so they can be moved or deleted.
  pub async fn suspend(&self) -> Suspended<'_> {
    self.cancel();
    let mut slot = self.slot.lock().await;
    stop(&mut slot).await;
    Suspended(slot)
  }

  /// Unloads the model when no request is using it, to make room for a larger job.
  /// Returns whether a loaded engine was stopped.
  pub async fn release_idle(&self) -> bool {
    let Ok(mut slot) = self.slot.try_lock() else { return false };
    let loaded = slot.process.is_some();
    stop(&mut slot).await;
    loaded
  }

  /// `locate` runs once the engine is reserved and returns the voice pack folder.
  /// `plan` sets the engine's priority and how long it stays loaded.
  pub async fn speak<F>(
    &self,
    locate: F,
    request: &Request<'_>,
    plan: Plan,
    on_progress: impl Fn(f32),
  ) -> Result<Speech, VoiceError>
  where
    F: Future<Output = Result<PathBuf, VoiceError>>,
  {
    let mut cancelled = self.cancel.subscribe();
    cancelled.mark_unchanged();
    let mut slot = tokio::select! {
      slot = self.slot.lock() => slot,
      _ = cancelled.changed() => return Err(VoiceError::Cancelled),
    };
    let dir = locate.await?;
    if request.family == AUDIO_CPP_FAMILY {
      // Its own process for each job, so the voice engine stays loaded for other models.
      return tokio::select! {
        result = self.run_audio_cpp(&dir, request, plan, &on_progress) => result,
        _ = cancelled.changed() => Err(VoiceError::Cancelled),
      };
    }
    let result = tokio::select! {
      result = self.run(&mut slot, &dir, request, plan.priority, &on_progress) => result,
      _ = cancelled.changed() => Err(VoiceError::Cancelled),
    };
    slot.uses += 1;
    if matches!(result, Err(VoiceError::Cancelled | VoiceError::Engine)) {
      stop(&mut slot).await;
    } else {
      self.stop_when_idle(slot.uses, plan.voice_idle);
    }
    result
  }

  async fn run(
    &self,
    slot: &mut Slot,
    dir: &Path,
    request: &Request<'_>,
    priority: Priority,
    on_progress: &impl Fn(f32),
  ) -> Result<Speech, VoiceError> {
    let running = match &mut slot.process {
      Some(process) => process.dir == dir && process.priority == priority && process.child.try_wait()?.is_none(),
      None => false,
    };
    if !running {
      stop(slot).await;
      slot.process = Some(self.spawn(dir, priority)?);
    }
    let process = slot.process.as_mut().ok_or(VoiceError::Engine)?;
    let mut line = serde_json::to_vec(request).map_err(|_| VoiceError::Request)?;
    line.push(b'\n');
    process.stdin.write_all(&line).await?;
    process.stdin.flush().await?;
    while let Some(line) = process.stdout.next_line().await? {
      // Libraries may print their own text; only events are JSON.
      match serde_json::from_str(&line) {
        Ok(Event::Progress { value }) => on_progress(value),
        Ok(Event::Done { duration_ms, peaks }) => return Ok(Speech { duration_ms, peaks }),
        Ok(Event::Error { code }) => return Err(code),
        Err(_) => {}
      }
    }
    log::warn!("voice engine stopped unexpectedly");
    Err(VoiceError::Engine)
  }

  async fn run_audio_cpp(
    &self,
    dir: &Path,
    request: &Request<'_>,
    plan: Plan,
    on_progress: &impl Fn(f32),
  ) -> Result<Speech, VoiceError> {
    let voice = request.embedding.ok_or(VoiceError::Request)?;
    let raw = request.output.with_extension("raw");
    let command = AudioCppRequest {
      op: "speak",
      family: request.family,
      file: request.model,
      text: request.text,
      voice,
      speaking_rate: speaking_rate(request.speed),
      threads: request.threads,
      models: dir,
      output: &raw,
    };
    let result = self.audio_cpp_process(&command, plan.priority, on_progress).await;
    let result = match result {
      Ok(rate) => finish_raw(&raw, request.output, rate).await,
      Err(error) => Err(error),
    };
    let _ = tokio::fs::remove_file(&raw).await;
    result
  }

  /// Runs the audio engine and returns the sample rate of the raw audio it wrote.
  async fn audio_cpp_process(
    &self,
    command: &AudioCppRequest<'_>,
    priority: Priority,
    on_progress: &impl Fn(f32),
  ) -> Result<u32, VoiceError> {
    // `kill_on_drop` stops the engine when the job is cancelled.
    let mut child = crate::engine::command(&self.audio, priority).kill_on_drop(true).spawn()?;
    // Held open for the whole job; the engine exits when it closes.
    let mut stdin = child.stdin.take().ok_or(VoiceError::Engine)?;
    let stdout = child.stdout.take().ok_or(VoiceError::Engine)?;
    let mut line = serde_json::to_vec(command).map_err(|_| VoiceError::Request)?;
    line.push(b'\n');
    stdin.write_all(&line).await?;
    stdin.flush().await?;
    let mut events = BufReader::new(stdout).lines();
    on_progress(0.0);
    let result = loop {
      let Some(line) = events.next_line().await? else {
        log::warn!("audio engine stopped unexpectedly");
        break Err(VoiceError::Engine);
      };
      match serde_json::from_str(&line) {
        Ok(AudioCppEvent::Progress { value }) => on_progress(value),
        Ok(AudioCppEvent::Done { rate }) => break Ok(rate),
        Ok(AudioCppEvent::Error { code }) => break Err(audio_cpp_error(&code)),
        Ok(AudioCppEvent::Device) | Err(_) => {}
      }
    };
    let _ = child.kill().await;
    drop(stdin);
    result
  }

  fn spawn(&self, dir: &Path, priority: Priority) -> Result<Process, VoiceError> {
    let mut child = crate::engine::command(&self.program, priority).current_dir(dir).spawn()?;
    let stdin = child.stdin.take().ok_or(VoiceError::Engine)?;
    let stdout = child.stdout.take().ok_or(VoiceError::Engine)?;
    Ok(Process { child, stdin, stdout: BufReader::new(stdout).lines(), dir: dir.into(), priority })
  }

  fn stop_when_idle(&self, uses: u64, idle: Duration) {
    let slot = self.slot.clone();
    tauri::async_runtime::spawn(async move {
      tokio::time::sleep(idle).await;
      let mut slot = slot.lock().await;
      if slot.uses == uses {
        stop(&mut slot).await;
      }
    });
  }
}

/// The audio engine's pace for a speed, where 1 is the model's own.
fn speaking_rate(speed: f32) -> f32 {
  if (speed - 1.0).abs() < f32::EPSILON { 0.0 } else { NATURAL_RATE * speed }
}

fn audio_cpp_error(code: &str) -> VoiceError {
  match code {
    "model" => VoiceError::Model,
    "noSpeech" => VoiceError::NoSpeech,
    "output" => VoiceError::Output,
    "request" | "voice" => VoiceError::Request,
    _ => VoiceError::Engine,
  }
}

/// Turns the engine's raw stereo into a mono recording.
async fn finish_raw(raw: &Path, output: &Path, rate: u32) -> Result<Speech, VoiceError> {
  let (raw, output) = (raw.to_path_buf(), output.to_path_buf());
  let work = move || {
    let samples = wav::read_raw(&raw).map_err(|_| VoiceError::Output)?;
    let mono: Vec<f32> = samples.iter().step_by(CHANNELS).copied().collect();
    if mono.is_empty() || rate == 0 {
      return Err(VoiceError::NoSpeech);
    }
    wav::write_mono(&output, &mono, rate).map_err(|_| VoiceError::Output)?;
    let duration_ms = mono.len() as u64 * 1000 / u64::from(rate);
    Ok(Speech { duration_ms, peaks: wav::peaks(&mono, WAVEFORM_BARS) })
  };
  tauri::async_runtime::spawn_blocking(work).await.map_err(|_| VoiceError::Engine)?
}

async fn stop(slot: &mut Slot) {
  if let Some(mut process) = slot.process.take() {
    let _ = process.child.kill().await;
  }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
