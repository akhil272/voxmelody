use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::sync::{Mutex, MutexGuard, OnceCell, watch};

use super::error::MusicError;
use super::master;
use crate::audio::{CHANNELS, wav};
use crate::engine;
use crate::load::{Plan, Priority};
use crate::models::manifest::{MusicModel, MusicRuntime};

/// A take that ends early is composed once more before it is extended.
const ATTEMPTS: u32 = 2;
/// audio.cpp songs take many minutes, so they are never composed twice.
const SLOW_SONG_ATTEMPTS: u32 = 1;
/// Room to trim a silent start without shortening the track.
const SPARE_SECONDS: u32 = 2;
/// ACE-Step often ends short tracks early, so it composes at least this much and the rest is cut.
const SHORTEST_COMPOSED: u32 = 20;
const WAVEFORM_BARS: usize = 160;

/// Fine control; zero or `None` keeps the model's own choice.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
  pub seed: Option<u32>,
  pub steps: u32,
  pub guidance: f32,
  pub creativity: f32,
  pub cpu_only: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Song<'a> {
  pub lyrics: &'a str,
  /// Empty lets the model tell.
  pub language: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
  pub prompt: &'a str,
  pub seconds: u32,
  /// Zero lets the model choose.
  pub bpm: u32,
  /// Empty lets the model choose.
  pub key: &'a str,
  /// What is sung; `None` makes an instrumental.
  pub song: Option<Song<'a>>,
  pub options: Options,
  pub model: &'a MusicModel,
  pub output: &'a Path,
}

#[derive(Serialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Command<'a> {
  Devices,
  /// For ACE-Step.
  Compose {
    prompt: &'a str,
    seconds: u32,
    bpm: u32,
    key: &'a str,
    song: bool,
    lyrics: &'a str,
    language: &'a str,
    seed: Option<u32>,
    steps: u32,
    guidance: f32,
    creativity: f32,
    lm: &'a str,
    dit: &'a str,
    graphics_memory: u64,
    cpu_only: bool,
    /// Plans on the processor and makes the sound on the card: about 1 GB less graphics memory, but slower.
    planner_on_processor: bool,
    models: &'a Path,
    output: &'a Path,
  },
  /// For audio.cpp, which reads its own settings from the model.
  #[serde(rename = "compose")]
  Generate {
    family: &'a str,
    file: &'a str,
    prompt: &'a str,
    lyrics: &'a str,
    seconds: u32,
    seed: Option<u32>,
    graphics_memory: u64,
    cpu_only: bool,
    threads: u32,
    mem_saver: bool,
    models: &'a Path,
    output: &'a Path,
  },
}

/// The graphics card in the hardware summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Graphics {
  pub name: String,
  pub memory_bytes: u64,
  pub free_bytes: u64,
  /// Built into the processor, sharing system memory.
  pub integrated: bool,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "event", rename_all = "camelCase")]
enum Event {
  Device { gpu: Option<String> },
  Graphics { name: Option<String>, #[serde(default)] memory: u64, #[serde(default)] free: u64, #[serde(default)] integrated: bool },
  Progress { value: f32 },
  Done { rate: u32 },
  Error { code: MusicError },
}

#[derive(Debug)]
pub struct Track {
  pub duration_ms: u64,
  pub peaks: Vec<f32>,
}

struct Process {
  child: Child,
  events: Lines<BufReader<ChildStdout>>,
  /// Held open while the job runs; the engine exits when it closes, as when the app is gone.
  _stdin: ChildStdin,
}

impl Process {
  /// The next event, or `None` once the engine has exited.
  async fn next(&mut self) -> Option<Event> {
    // Libraries may print their own text; only events are JSON.
    while let Ok(Some(line)) = self.events.next_line().await {
      if let Ok(event) = serde_json::from_str(&line) {
        return Some(event);
      }
    }
    None
  }

  /// Waits for exit, so no model file is still open afterwards.
  async fn stop(mut self) {
    let _ = self.child.kill().await;
  }
}

/// Only one track is made at a time.
#[derive(Default)]
struct Slot {
  /// Models whose GPU run fails where the CPU succeeds.
  cpu_only: HashSet<PathBuf>,
}

pub struct MusicEngine {
  /// ACE-Step's engine, which also names the graphics card.
  program: PathBuf,
  audio: PathBuf,
  slot: Mutex<Slot>,
  cancel: watch::Sender<u64>,
  graphics: OnceCell<Option<Graphics>>,
}

/// While held, the engine is stopped and cannot restart.
pub struct Suspended<'a>(#[allow(dead_code)] MutexGuard<'a, Slot>);

impl MusicEngine {
  pub fn new(program: PathBuf, audio: PathBuf) -> Self {
    Self { program, audio, slot: Mutex::default(), cancel: watch::Sender::new(0), graphics: OnceCell::new() }
  }

  fn program(&self, runtime: MusicRuntime) -> &Path {
    match runtime {
      MusicRuntime::AceStep => &self.program,
      MusicRuntime::AudioCpp => &self.audio,
    }
  }

  /// Stops current and queued requests.
  pub fn cancel(&self) {
    self.cancel.send_modify(|count| *count += 1);
  }

  /// Releases the model files so they can be moved or deleted.
  pub async fn suspend(&self) -> Suspended<'_> {
    self.cancel();
    Suspended(self.slot.lock().await)
  }

  /// The computer's graphics card, if there is one. Asked once per run.
  pub async fn graphics(&self) -> Option<Graphics> {
    self.graphics.get_or_init(|| self.find_graphics()).await.clone()
  }

  async fn find_graphics(&self) -> Option<Graphics> {
    let mut process = self.start(&self.program, &Command::Devices, Priority::Normal).await.ok()?;
    let mut found = None;
    while let Some(event) = process.next().await {
      if let Event::Graphics { name, memory, free, integrated } = event {
        found = name.map(|name| Graphics { name, memory_bytes: memory, free_bytes: free, integrated });
        break;
      }
    }
    process.stop().await;
    found
  }

  /// `locate` runs once the engine is reserved and returns the music pack folder.
  /// `plan` sets the engine's threads, priority and memory saving.
  pub async fn compose<F>(
    &self,
    locate: F,
    request: &Request<'_>,
    plan: Plan,
    on_progress: impl Fn(f32),
  ) -> Result<Track, MusicError>
  where
    F: Future<Output = Result<PathBuf, MusicError>>,
  {
    let mut cancelled = self.cancel.subscribe();
    cancelled.mark_unchanged();
    let mut slot = tokio::select! {
      slot = self.slot.lock() => slot,
      _ = cancelled.changed() => return Err(MusicError::Cancelled),
    };
    let models = locate.await?;
    let raw = request.output.with_extension("raw");
    let mut job = Job { engine: self, models: &models, raw: &raw, request, plan, on_progress, cancelled };
    let result = job.run(&mut slot).await;
    let _ = tokio::fs::remove_file(&raw).await;
    result
  }

  async fn start(&self, program: &Path, command: &Command<'_>, priority: Priority) -> Result<Process, MusicError> {
    let mut child = engine::spawn(&mut engine::command(program, priority))?;
    let mut stdin = child.stdin.take().ok_or(MusicError::Engine)?;
    let stdout = child.stdout.take().ok_or(MusicError::Engine)?;
    let mut line = serde_json::to_vec(command).map_err(|_| MusicError::Request)?;
    line.push(b'\n');
    stdin.write_all(&line).await?;
    Ok(Process { child, events: BufReader::new(stdout).lines(), _stdin: stdin })
  }
}

struct Job<'a, P> {
  engine: &'a MusicEngine,
  models: &'a Path,
  raw: &'a Path,
  request: &'a Request<'a>,
  plan: Plan,
  on_progress: P,
  cancelled: watch::Receiver<u64>,
}

impl<P: Fn(f32)> Job<'_, P> {
  async fn run(&mut self, slot: &mut Slot) -> Result<Track, MusicError> {
    let slow_song = self.request.song.is_some() && self.request.model.runtime == MusicRuntime::AudioCpp;
    let attempts = if slow_song { SLOW_SONG_ATTEMPTS } else { ATTEMPTS };
    for attempt in 1..=attempts {
      let rate = self.generate(slot, attempt).await?;
      if let Some(track) = self.finish(rate, attempt == attempts).await? {
        return Ok(track);
      }
    }
    Err(MusicError::Engine)
  }

  /// Too little graphics memory or a driver fault falls back to the CPU.
  async fn generate(&mut self, slot: &mut Slot, attempt: u32) -> Result<u32, MusicError> {
    let mut used_gpu = false;
    let cpu_only = self.request.options.cpu_only || slot.cpu_only.contains(self.models);
    let result = self.process(cpu_only, attempt, &mut used_gpu).await;
    if !used_gpu || !matches!(result, Err(MusicError::Engine)) {
      return result;
    }
    log::warn!("music engine failed on the GPU; using the CPU");
    let result = self.process(true, attempt, &mut used_gpu).await;
    if result.is_ok() {
      slot.cpu_only.insert(self.models.to_path_buf());
    }
    result
  }

  /// How much to compose. A song that was cut off gets more time.
  fn seconds(&self, attempt: u32) -> u32 {
    let seconds = self.request.seconds;
    match self.request.song {
      None if self.request.model.runtime == MusicRuntime::AceStep => (seconds + SPARE_SECONDS).max(SHORTEST_COMPOSED),
      None => seconds + SPARE_SECONDS,
      Some(_) => seconds + seconds / 4 * (attempt - 1),
    }
  }

  fn command(&self, cpu_only: bool, attempt: u32) -> Command<'_> {
    let (options, model) = (self.request.options, self.request.model);
    let lyrics = self.request.song.map_or("", |song| song.lyrics);
    // Composing again needs other choices, but stays repeatable.
    let seed = options.seed.map(|seed| seed.wrapping_add(attempt - 1));
    match model.runtime {
      MusicRuntime::AceStep => Command::Compose {
        prompt: self.request.prompt,
        seconds: self.seconds(attempt),
        bpm: self.request.bpm,
        key: self.request.key,
        song: self.request.song.is_some(),
        lyrics,
        language: self.request.song.map_or("", |song| song.language),
        seed,
        steps: if options.steps == 0 { model.steps } else { options.steps },
        guidance: options.guidance,
        creativity: options.creativity,
        lm: &model.lm,
        dit: &model.dit,
        graphics_memory: model.graphics_memory,
        cpu_only,
        planner_on_processor: self.plan.save_graphics_memory,
        models: self.models,
        output: self.raw,
      },
      MusicRuntime::AudioCpp => Command::Generate {
        family: &model.family,
        file: &model.file,
        prompt: self.request.prompt,
        lyrics,
        seconds: self.seconds(attempt),
        seed,
        graphics_memory: model.graphics_memory,
        cpu_only,
        threads: self.plan.threads,
        mem_saver: self.plan.save_graphics_memory,
        models: self.models,
        output: self.raw,
      },
    }
  }

  /// Runs one engine process and returns the sample rate of the raw audio.
  async fn process(&mut self, cpu_only: bool, attempt: u32, used_gpu: &mut bool) -> Result<u32, MusicError> {
    let program = self.engine.program(self.request.model.runtime);
    let mut process = self.engine.start(program, &self.command(cpu_only, attempt), self.plan.priority).await?;
    (self.on_progress)(0.0);
    let result = loop {
      let event = tokio::select! {
        event = process.next() => event,
        _ = self.cancelled.changed() => break Err(MusicError::Cancelled),
      };
      match event {
        Some(Event::Device { gpu }) => *used_gpu = gpu.is_some(),
        Some(Event::Progress { value }) => (self.on_progress)(value),
        Some(Event::Done { rate }) => break Ok(rate),
        Some(Event::Error { code }) => break Err(code),
        // Only the device listing reports the card itself.
        Some(Event::Graphics { .. }) => {}
        None => {
          log::warn!("music engine stopped unexpectedly");
          break Err(MusicError::Engine);
        }
      }
    };
    process.stop().await;
    result
  }

  /// Writes the finished track, or returns `None` when it should be composed again.
  async fn finish(&self, rate: u32, accept_short: bool) -> Result<Option<Track>, MusicError> {
    let (raw, output) = (self.raw.to_path_buf(), self.request.output.to_path_buf());
    let (seconds, is_song) = (self.request.seconds, self.request.song.is_some());
    let work = move || {
      let samples = wav::read_raw(&raw).map_err(|_| MusicError::Output)?;
      let is_complete = if is_song {
        master::ends_naturally(&samples, rate)
      } else {
        master::is_long_enough(&samples, rate, seconds)
      };
      if !accept_short && !is_complete {
        return Ok(None);
      }
      let track = if is_song { master::finish_song(&samples, rate) } else { master::finish(&samples, rate, seconds) };
      let track = track.ok_or(MusicError::Engine)?;
      wav::write(&output, &track, rate).map_err(|_| MusicError::Output)?;
      let duration_ms = (track.len() / CHANNELS) as u64 * 1000 / u64::from(rate);
      Ok(Some(Track { duration_ms, peaks: wav::peaks(&track, WAVEFORM_BARS) }))
    };
    tauri::async_runtime::spawn_blocking(work).await.map_err(|_| MusicError::Engine)?
  }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
