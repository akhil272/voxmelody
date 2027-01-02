//! What the app and the engine say to each other, one JSON object per line.

use std::io::Write;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tinyasr::Word;

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Request {
  /// A finished recording, in one known language.
  Transcribe(Transcribe),
  /// Which of several languages a recording is in.
  Detect(Detect),
  /// A recording still being made; `more` follows each time its file has grown, then `finish`.
  Live(Live),
  More,
  Finish,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transcribe {
  /// 16 kHz mono 16-bit WAV.
  pub audio: PathBuf,
  pub model: PathBuf,
  pub vad: PathBuf,
  /// Splits long text into paragraphs.
  #[serde(default)]
  pub paragraphs: Option<PathBuf>,
  pub language: String,
  /// Names and rare words to listen for.
  #[serde(default)]
  pub vocabulary: Vec<String>,
  /// Zero keeps the model's own choice; 1 is fastest.
  #[serde(default)]
  pub beam: usize,
  #[serde(default)]
  pub threads: usize,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Detect {
  pub audio: PathBuf,
  pub detector: PathBuf,
  pub vad: PathBuf,
  pub languages: Vec<String>,
  #[serde(default)]
  pub threads: usize,
}

/// A model file and the languages it is used for.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pack {
  pub model: PathBuf,
  pub languages: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Live {
  pub audio: PathBuf,
  pub vad: PathBuf,
  /// The language to start in; one of the packs has it.
  pub language: String,
  pub packs: Vec<Pack>,
  /// Hears which language is spoken; without it the first language stays.
  #[serde(default)]
  pub detector: Option<PathBuf>,
  #[serde(default)]
  pub vocabulary: Vec<String>,
  #[serde(default)]
  pub threads: usize,
}

/// Stable codes, the same as the other engines'.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Code {
  Request,
  Model,
  /// The audio file is missing or is not what the app writes.
  Audio,
  NoSpeech,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeardWord {
  pub text: String,
  pub start_ms: u64,
  pub end_ms: u64,
  /// Written without a space before it.
  #[serde(skip_serializing_if = "std::ops::Not::not")]
  pub join: bool,
}

#[derive(Debug, Serialize)]
#[serde(tag = "event", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Event<'a> {
  Progress { value: f32 },
  /// Words that will not change. `\n` words mark a new line or paragraph.
  Words { words: Vec<HeardWord> },
  /// Live words that may still change, replacing the previous ones.
  Partial { words: Vec<HeardWord> },
  /// The language heard, or none when there is no speech.
  Language { language: Option<&'a str>, probability: f32 },
  /// The live session starts again from the beginning in another language.
  Restart { language: &'a str },
  Done,
  Error { code: Code },
}

pub fn emit(event: &Event<'_>) {
  let mut out = std::io::stdout().lock();
  // A closed output means the app is gone; the input closes too, which ends the process.
  let _ = serde_json::to_writer(&mut out, event);
  let _ = out.write_all(b"\n");
  let _ = out.flush();
}

fn milliseconds(seconds: f32) -> u64 {
  (f64::from(seconds.max(0.0)) * 1000.0).round() as u64
}

pub fn heard(words: Vec<Word>) -> Vec<HeardWord> {
  words
    .into_iter()
    .map(|word| HeardWord {
      start_ms: milliseconds(word.start),
      end_ms: milliseconds(word.end.max(word.start)),
      text: word.text,
      join: word.join,
    })
    .collect()
}
