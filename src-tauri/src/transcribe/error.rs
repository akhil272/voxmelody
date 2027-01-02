use serde::{Deserialize, Serialize};

/// Stable codes the UI maps to user-facing copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TranscribeError {
  NotInstalled,
  /// The language that was heard has no model on this computer yet.
  Language,
  Model,
  Request,
  Engine,
  Cancelled,
  /// No speech was heard.
  NoSpeech,
  /// The chosen file was moved or deleted before it was read.
  Source,
  /// The chosen file is not audio or video that can be read.
  Format,
  /// A video without sound.
  NoAudio,
  /// A transcript that is gone.
  Missing,
  Storage,
}

impl From<std::io::Error> for TranscribeError {
  fn from(error: std::io::Error) -> Self {
    log::warn!("transcribe: {error}");
    Self::Storage
  }
}
