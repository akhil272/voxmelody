//! The speech-to-text engines. Each request runs in its own process, so a model never stays in
//! memory afterwards and a cancelled one is gone at once.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::sync::{Mutex, MutexGuard, watch};

use super::error::TranscribeError;
use super::store::Settings;
use super::text::Word;
use crate::engine;
use crate::load::{Plan, Priority};
use crate::models::manifest::{TranscribeModel, TranscribeRuntime};

/// A model file of TinyASR and the languages it is used for.
#[derive(Debug, Serialize)]
pub struct LanguagePack {
  pub model: PathBuf,
  pub languages: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Command<'a> {
  Transcribe {
    audio: &'a Path,
    model: PathBuf,
    vad: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    paragraphs: Option<PathBuf>,
    language: &'a str,
    vocabulary: &'a [String],
    beam: u32,
    threads: u32,
    graphics_memory: u64,
    cpu_only: bool,
  },
  Detect {
    audio: &'a Path,
    detector: PathBuf,
    vad: PathBuf,
    languages: Vec<&'a str>,
    threads: u32,
  },
  Live {
    audio: &'a Path,
    vad: PathBuf,
    language: String,
    packs: Vec<LanguagePack>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detector: Option<PathBuf>,
    vocabulary: &'a [String],
    threads: u32,
  },
  More,
  Finish,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum Event {
  Device { gpu: Option<String> },
  Progress { value: f32 },
  Words { words: Vec<Word> },
  Partial { words: Vec<Word> },
  Language { language: Option<String> },
  Restart,
  Done,
  Error { code: EngineCode },
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EngineCode {
  Request,
  Model,
  Audio,
  NoSpeech,
  #[serde(other)]
  Engine,
}

impl From<EngineCode> for TranscribeError {
  fn from(code: EngineCode) -> Self {
    match code {
      EngineCode::Request => Self::Request,
      EngineCode::Model => Self::Model,
      EngineCode::Audio => Self::Storage,
      EngineCode::NoSpeech => Self::NoSpeech,
      EngineCode::Engine => Self::Engine,
    }
  }
}

/// What a running request tells whoever asked.
pub enum Update {
  Progress(f32),
  Words(Vec<Word>),
  Language(String),
  /// It starts again from the beginning, on the processor.
  Restart,
}

pub struct Process {
  child: Child,
  events: Lines<BufReader<ChildStdout>>,
  /// The engine exits when this closes, as when the app is gone.
  stdin: ChildStdin,
}

impl Process {
  pub async fn start(program: &Path, priority: Priority) -> Result<Self, TranscribeError> {
    let started = engine::spawn(&mut engine::command(program, priority));
    let mut child = started.map_err(|error| {
      log::warn!("transcribe engine not started: {error}");
      TranscribeError::Engine
    })?;
    let stdin = child.stdin.take().ok_or(TranscribeError::Engine)?;
    let stdout = child.stdout.take().ok_or(TranscribeError::Engine)?;
    Ok(Self { child, events: BufReader::new(stdout).lines(), stdin })
  }

  pub async fn send(&mut self, command: &Command<'_>) -> Result<(), TranscribeError> {
    let mut line = serde_json::to_vec(command).map_err(|_| TranscribeError::Request)?;
    line.push(b'\n');
    self.stdin.write_all(&line).await.map_err(|_| TranscribeError::Engine)
  }

  /// The next event, or `None` once the engine has exited. Nothing is lost when this is dropped
  /// before it is ready.
  pub async fn next(&mut self) -> Option<Event> {
    while let Ok(Some(line)) = self.events.next_line().await {
      if let Ok(event) = serde_json::from_str(&line) {
        return Some(event);
      }
    }
    None
  }

  /// Waits for exit, so no model file is still open afterwards.
  pub async fn stop(mut self) {
    let _ = self.child.kill().await;
  }
}

/// A model on disk.
pub struct Installed<'a> {
  pub folder: PathBuf,
  pub model: &'a TranscribeModel,
}

impl Installed<'_> {
  pub fn path(&self, file: &str) -> PathBuf {
    self.folder.join(file)
  }

  /// A file not every model has.
  pub fn optional(&self, file: &str) -> Option<PathBuf> {
    (!file.is_empty()).then(|| self.path(file))
  }
}

/// Models whose run on the graphics card fails where the processor succeeds.
#[derive(Default)]
struct Slot {
  cpu_only: HashSet<PathBuf>,
}

pub struct TranscribeEngine {
  tiny: PathBuf,
  whisper: PathBuf,
  /// One request at a time in each engine, since one may be on the graphics card.
  tiny_slot: Mutex<Slot>,
  whisper_slot: Mutex<Slot>,
  cancel: watch::Sender<u64>,
}

/// While held, the engines are stopped and cannot restart.
pub struct Suspended<'a>(#[allow(dead_code)] [MutexGuard<'a, Slot>; 2]);

impl TranscribeEngine {
  pub fn new(tiny: PathBuf, whisper: PathBuf) -> Self {
    Self { tiny, whisper, tiny_slot: Mutex::default(), whisper_slot: Mutex::default(), cancel: watch::Sender::new(0) }
  }

  /// The engine that writes while someone speaks.
  pub fn live_program(&self) -> &Path {
    &self.tiny
  }

  /// Stops every request.
  pub fn cancel(&self) {
    self.cancel.send_modify(|count| *count += 1);
  }

  /// Releases the model files so they can be moved or deleted.
  pub async fn suspend(&self) -> Suspended<'_> {
    self.cancel();
    Suspended([self.tiny_slot.lock().await, self.whisper_slot.lock().await])
  }

  fn parts(&self, runtime: TranscribeRuntime) -> (&Path, &Mutex<Slot>) {
    match runtime {
      TranscribeRuntime::TinyAsr => (&self.tiny, &self.tiny_slot),
      TranscribeRuntime::Whisper => (&self.whisper, &self.whisper_slot),
    }
  }

  /// Runs one request to its end.
  async fn run(
    &self,
    runtime: TranscribeRuntime,
    command: &Command<'_>,
    priority: Priority,
    used_gpu: &mut bool,
    update: &mut impl FnMut(Update),
  ) -> Result<(), TranscribeError> {
    let mut cancelled = self.cancel.subscribe();
    cancelled.mark_unchanged();
    let mut process = Process::start(self.parts(runtime).0, priority).await?;
    process.send(command).await?;
    let result = loop {
      let event = tokio::select! {
        event = process.next() => event,
        _ = cancelled.changed() => break Err(TranscribeError::Cancelled),
      };
      match event {
        Some(Event::Device { gpu }) => *used_gpu = gpu.is_some(),
        Some(Event::Progress { value }) => update(Update::Progress(value)),
        Some(Event::Words { words }) => update(Update::Words(words)),
        Some(Event::Language { language }) => match language {
          Some(language) => update(Update::Language(language)),
          None => break Err(TranscribeError::NoSpeech),
        },
        Some(Event::Done) => break Ok(()),
        Some(Event::Error { code }) => break Err(code.into()),
        // Only live sessions send these.
        Some(Event::Partial { .. } | Event::Restart) => {}
        None => {
          log::warn!("transcribe engine stopped unexpectedly");
          break Err(TranscribeError::Engine);
        }
      }
    };
    process.stop().await;
    result
  }

  /// Which of `languages` is spoken in a recording.
  pub async fn detect(&self, installed: &Installed<'_>, audio: &Path, languages: Vec<&str>, plan: Plan) -> Result<String, TranscribeError> {
    let model = installed.model;
    let _slot = self.parts(model.runtime).1.lock().await;
    let command = Command::Detect {
      audio,
      detector: installed.path(&model.detector),
      vad: installed.path(&model.vad),
      languages,
      threads: plan.threads,
    };
    let mut found = Err(TranscribeError::NoSpeech);
    self
      .run(model.runtime, &command, plan.priority, &mut false, &mut |update| {
        if let Update::Language(language) = update {
          found = Ok(language);
        }
      })
      .await?;
    found
  }

  /// Writes down a recording. An empty language is heard by the model itself.
  pub async fn transcribe(
    &self,
    installed: &Installed<'_>,
    audio: &Path,
    language: &str,
    settings: &Settings,
    plan: Plan,
    mut update: impl FnMut(Update),
  ) -> Result<(), TranscribeError> {
    let model = installed.model;
    let mut slot = self.parts(model.runtime).1.lock().await;
    let command = |cpu_only: bool| Command::Transcribe {
      audio,
      model: installed.path(&model.file),
      vad: installed.path(&model.vad),
      paragraphs: installed.optional(&model.paragraphs),
      language,
      vocabulary: &settings.vocabulary,
      beam: settings.beam,
      threads: plan.threads,
      graphics_memory: model.graphics_memory,
      cpu_only,
    };
    let mut used_gpu = false;
    let cpu_only = settings.cpu_only || slot.cpu_only.contains(&installed.folder);
    let result = self.run(model.runtime, &command(cpu_only), plan.priority, &mut used_gpu, &mut update).await;
    // Too little graphics memory or a driver fault falls back to the processor.
    if !used_gpu || !matches!(result, Err(TranscribeError::Engine | TranscribeError::Model)) {
      return result;
    }
    log::warn!("transcribe engine failed on the graphics card; using the processor");
    update(Update::Restart);
    let result = self.run(model.runtime, &command(true), plan.priority, &mut used_gpu, &mut update).await;
    if result.is_ok() {
      slot.cpu_only.insert(installed.folder.clone());
    }
    result
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn speaks_the_engines_language() {
    let command = Command::Transcribe {
      audio: Path::new("a.wav"),
      model: "m".into(),
      vad: "v".into(),
      paragraphs: None,
      language: "",
      vocabulary: &["VoxMelody".into()],
      beam: 0,
      threads: 4,
      graphics_memory: 1,
      cpu_only: false,
    };
    let json = serde_json::to_value(&command).unwrap();
    assert_eq!((json["op"].as_str(), json["graphicsMemory"].as_u64(), json["cpuOnly"].as_bool()), (Some("transcribe"), Some(1), Some(false)));
    assert!(json.get("paragraphs").is_none());
    assert_eq!(serde_json::to_string(&Command::Finish).unwrap(), r#"{"op":"finish"}"#);
    let parse = |line: &str| serde_json::from_str::<Event>(line).unwrap();
    assert!(matches!(parse(r#"{"event":"words","words":[{"text":"a","startMs":1,"endMs":2}]}"#), Event::Words { words } if words[0].end_ms == 2));
    assert!(matches!(parse(r#"{"event":"error","code":"somethingNew"}"#), Event::Error { code: EngineCode::Engine }));
    assert!(matches!(parse(r#"{"event":"language","language":null,"probability":0}"#), Event::Language { language: None }));
  }
}
