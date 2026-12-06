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

/// Families that run in the audio engine rather than the voice engine.
const AUDIO_CPP_FAMILIES: [&str; 3] = ["zonos3", "qwen3_tts", "index_tts2"];
/// The family whose pace the audio engine can set.
const ZONOS3: &str = "zonos3";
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
  /// A preset voice's speaker embedding, or a built-in voice's name, for the audio engine.
  #[serde(skip)]
  pub embedding: Option<&'a str>,
  /// How the sentence is said, for expressive voices.
  #[serde(skip)]
  pub expression: Option<&'a Expression>,
  /// Graphics memory the model needs; zero keeps it on the processor.
  #[serde(skip)]
  pub graphics_memory: u64,
  /// The person chose not to use the graphics card.
  #[serde(skip)]
  pub cpu_only: bool,
  pub output: &'a Path,
}

/// A delivery as an expressive model takes it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Expression {
  /// A written instruction, for Qwen3-TTS.
  pub instruct: Option<String>,
  /// Eight emotion strengths, for IndexTTS2.
  pub emotion: Option<String>,
  /// How strongly the emotion is applied, 0 to 1.
  pub intensity: f32,
}

/// A speech request for the audio engine, which keeps the model loaded for the next one.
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
  /// Raw mono float samples of the voice to copy, and their rate.
  #[serde(skip_serializing_if = "Option::is_none")]
  reference: Option<&'a Path>,
  reference_rate: u32,
  #[serde(skip_serializing_if = "Option::is_none")]
  instruct: Option<&'a str>,
  #[serde(skip_serializing_if = "Option::is_none")]
  emotion: Option<&'a str>,
  intensity: f32,
  graphics_memory: u64,
  cpu_only: bool,
}

/// A clean-up request: noise and room echo taken out of a voice recording.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CleanRequest<'a> {
  op: &'static str,
  family: &'a str,
  file: &'a str,
  models: &'a Path,
  /// Raw mono float samples and their rate.
  audio: &'a Path,
  rate: u32,
  output: &'a Path,
  threads: u32,
}

/// One line of a conversation and who says it, counted from 0.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Turn {
  pub speaker: u32,
  pub text: String,
}

/// A whole conversation spoken in one pass, from one sample recording per speaker.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConverseRequest<'a> {
  op: &'static str,
  family: &'a str,
  file: &'a str,
  models: &'a Path,
  turns: &'a [Turn],
  /// WAV files, one per speaker, in speaker order.
  samples: &'a [PathBuf],
  output: &'a Path,
  threads: u32,
  graphics_memory: u64,
  cpu_only: bool,
  seed: u64,
}

/// What a conversation needs besides its turns.
pub struct Conversation<'a> {
  /// The conversation pack's folder, and a folder for the engine's files.
  pub dir: &'a Path,
  pub work: &'a Path,
  pub model: &'a crate::models::manifest::ConversationModel,
  pub samples: &'a [PathBuf],
  pub cpu_only: bool,
  pub seed: u64,
}

/// The audio engine between sentences, with its model loaded.
struct AudioProcess {
  child: Child,
  stdin: ChildStdin,
  stdout: Lines<BufReader<ChildStdout>>,
  priority: Priority,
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
  audio: Option<AudioProcess>,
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

  /// Takes noise and room echo out of mono `samples`, returning the cleaned audio and its rate.
  /// `dir` is the clean-up pack's folder and `work` a folder for the engine's files; the audio
  /// engine runs it on the processor.
  #[allow(clippy::too_many_arguments)]
  pub async fn clean(
    &self,
    dir: &Path,
    work: &Path,
    family: &str,
    file: &str,
    samples: &[f32],
    rate: u32,
    plan: Plan,
  ) -> Result<(Vec<f32>, u32), VoiceError> {
    let mut cancelled = self.cancel.subscribe();
    cancelled.mark_unchanged();
    let mut slot = tokio::select! {
      slot = self.slot.lock() => slot,
      _ = cancelled.changed() => return Err(VoiceError::Cancelled),
    };
    let (input, output) = (work.join("clean-input.raw"), work.join("clean-output.raw"));
    let bytes: Vec<u8> = samples.iter().flat_map(|sample| sample.to_le_bytes()).collect();
    tokio::fs::write(&input, bytes).await.map_err(|_| VoiceError::Output)?;
    let command =
      CleanRequest { op: "clean", family, file, models: dir, audio: &input, rate, output: &output, threads: plan.threads };
    let result = tokio::select! {
      result = self.audio_cpp_request(&mut slot, &command, plan.priority, &|_| {}) => result,
      _ = cancelled.changed() => Err(VoiceError::Cancelled),
    };
    slot.uses += 1;
    if matches!(result, Err(VoiceError::Cancelled | VoiceError::Engine)) {
      stop(&mut slot).await;
    } else {
      self.stop_when_idle(slot.uses, plan.voice_idle);
    }
    let samples = wav::read_raw(&output).map_err(|_| VoiceError::Output);
    let _ = tokio::fs::remove_file(&input).await;
    let _ = tokio::fs::remove_file(&output).await;
    let (rate, samples) = (result?, samples?);
    let mono: Vec<f32> = samples.iter().step_by(CHANNELS).copied().collect();
    if mono.is_empty() || rate == 0 { Err(VoiceError::NoSpeech) } else { Ok((mono, rate)) }
  }

  /// Speaks `turns` as one conversation, returning mono audio and its rate.
  pub async fn converse(
    &self,
    conversation: &Conversation<'_>,
    turns: &[Turn],
    plan: Plan,
    on_progress: impl Fn(f32),
  ) -> Result<(Vec<f32>, u32), VoiceError> {
    let mut cancelled = self.cancel.subscribe();
    cancelled.mark_unchanged();
    let mut slot = tokio::select! {
      slot = self.slot.lock() => slot,
      _ = cancelled.changed() => return Err(VoiceError::Cancelled),
    };
    let output = conversation.work.join("conversation.raw");
    let model = conversation.model;
    let command = ConverseRequest {
      op: "converse",
      family: &model.family,
      file: &model.file,
      models: conversation.dir,
      turns,
      samples: conversation.samples,
      output: &output,
      threads: plan.threads,
      graphics_memory: model.graphics_memory,
      cpu_only: conversation.cpu_only,
      seed: conversation.seed,
    };
    let result = tokio::select! {
      result = self.audio_cpp_request(&mut slot, &command, plan.priority, &on_progress) => result,
      _ = cancelled.changed() => Err(VoiceError::Cancelled),
    };
    slot.uses += 1;
    if matches!(result, Err(VoiceError::Cancelled | VoiceError::Engine)) {
      stop(&mut slot).await;
    } else {
      self.stop_when_idle(slot.uses, plan.voice_idle);
    }
    let samples = wav::read_raw(&output).map_err(|_| VoiceError::Output);
    let _ = tokio::fs::remove_file(&output).await;
    let (rate, samples) = (result?, samples?);
    let mono: Vec<f32> = samples.iter().step_by(CHANNELS).copied().collect();
    if mono.is_empty() || rate == 0 { Err(VoiceError::NoSpeech) } else { Ok((mono, rate)) }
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
    let audio = AUDIO_CPP_FAMILIES.contains(&request.family);
    let result = if audio {
      // Its own process, so the voice engine stays loaded for other models.
      tokio::select! {
        result = self.run_audio_cpp(&mut slot, &dir, request, plan, &on_progress) => result,
        _ = cancelled.changed() => Err(VoiceError::Cancelled),
      }
    } else {
      tokio::select! {
        result = self.run(&mut slot, &dir, request, plan.priority, &on_progress) => result,
        _ = cancelled.changed() => Err(VoiceError::Cancelled),
      }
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
    slot: &mut Slot,
    dir: &Path,
    request: &Request<'_>,
    plan: Plan,
    on_progress: &impl Fn(f32),
  ) -> Result<Speech, VoiceError> {
    let raw = request.output.with_extension("raw");
    let reference_raw = request.output.with_extension("ref");
    let reference_rate = match request.reference {
      Some(path) => write_reference(path, &reference_raw).await?,
      None => 0,
    };
    let expression = request.expression.cloned().unwrap_or_default();
    let voice = request.embedding.unwrap_or_default();
    let command = AudioCppRequest {
      op: "speak",
      family: request.family,
      file: request.model,
      text: request.text,
      voice,
      speaking_rate: if request.family == ZONOS3 { speaking_rate(request.speed) } else { 0.0 },
      threads: request.threads,
      models: dir,
      output: &raw,
      reference: request.reference.map(|_| reference_raw.as_path()),
      reference_rate,
      instruct: expression.instruct.as_deref(),
      emotion: expression.emotion.as_deref(),
      intensity: expression.intensity,
      graphics_memory: request.graphics_memory,
      cpu_only: request.graphics_memory == 0 || request.cpu_only,
    };
    let result = self.audio_cpp_request(slot, &command, plan.priority, on_progress).await;
    let result = match result {
      Ok(rate) => finish_raw(&raw, request.output, rate).await,
      Err(error) => Err(error),
    };
    let _ = tokio::fs::remove_file(&raw).await;
    let _ = tokio::fs::remove_file(&reference_raw).await;
    result
  }

  /// Sends one request to the audio engine, starting it if needed, and returns the sample rate of
  /// the raw audio it wrote. The engine keeps its model loaded for the next sentence.
  async fn audio_cpp_request(
    &self,
    slot: &mut Slot,
    command: &impl Serialize,
    priority: Priority,
    on_progress: &impl Fn(f32),
  ) -> Result<u32, VoiceError> {
    let running = match &mut slot.audio {
      Some(process) => process.priority == priority && process.child.try_wait()?.is_none(),
      None => false,
    };
    if !running {
      stop_audio(slot).await;
      // `kill_on_drop` stops the engine when the job is cancelled.
      let mut child = crate::engine::command(&self.audio, priority).kill_on_drop(true).spawn()?;
      let stdin = child.stdin.take().ok_or(VoiceError::Engine)?;
      let stdout = child.stdout.take().ok_or(VoiceError::Engine)?;
      slot.audio = Some(AudioProcess { child, stdin, stdout: BufReader::new(stdout).lines(), priority });
    }
    let process = slot.audio.as_mut().ok_or(VoiceError::Engine)?;
    let mut line = serde_json::to_vec(command).map_err(|_| VoiceError::Request)?;
    line.push(b'\n');
    process.stdin.write_all(&line).await?;
    process.stdin.flush().await?;
    on_progress(0.0);
    loop {
      let Some(line) = process.stdout.next_line().await? else {
        log::warn!("audio engine stopped unexpectedly");
        return Err(VoiceError::Engine);
      };
      match serde_json::from_str(&line) {
        Ok(AudioCppEvent::Progress { value }) => on_progress(value),
        Ok(AudioCppEvent::Done { rate }) => return Ok(rate),
        Ok(AudioCppEvent::Error { code }) => return Err(audio_cpp_error(&code)),
        Ok(AudioCppEvent::Device) | Err(_) => {}
      }
    }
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
  stop_audio(slot).await;
}

async fn stop_audio(slot: &mut Slot) {
  if let Some(mut process) = slot.audio.take() {
    let _ = process.child.kill().await;
  }
}

/// The longest part of a recording an expressive model copies a voice from; longer ones only
/// cost graphics memory.
const REFERENCE_SECONDS: f32 = 12.0;

/// Writes the opening of a voice recording as raw mono floats and returns their rate.
async fn write_reference(source: &Path, target: &Path) -> Result<u32, VoiceError> {
  let (source, target) = (source.to_path_buf(), target.to_path_buf());
  let work = move || -> Result<u32, VoiceError> {
    let audio = wav::read(&source).map_err(|_| VoiceError::Reference)?;
    let limit = crate::audio::frames(REFERENCE_SECONDS, audio.rate);
    let bytes: Vec<u8> =
      audio.samples.iter().step_by(CHANNELS).take(limit).flat_map(|sample| sample.to_le_bytes()).collect();
    std::fs::write(&target, bytes).map_err(|_| VoiceError::Output)?;
    Ok(audio.rate)
  };
  tauri::async_runtime::spawn_blocking(work).await.map_err(|_| VoiceError::Engine)?
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
