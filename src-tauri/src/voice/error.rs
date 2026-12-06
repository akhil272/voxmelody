use serde::{Deserialize, Serialize};

/// Stable codes the UI maps to user-facing copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoiceError {
  NotInstalled,
  NoSpeech,
  TooLong,
  Model,
  Output,
  /// The recording of a cloned voice is gone or unreadable.
  Reference,
  Request,
  Engine,
  Cancelled,
  /// The model's licence conditions have not been accepted (D059, D091).
  Licence,
}

impl From<std::io::Error> for VoiceError {
  fn from(error: std::io::Error) -> Self {
    log::warn!("voice engine error: {error}");
    Self::Engine
  }
}
