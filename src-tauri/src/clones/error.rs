use serde::Serialize;

/// Stable codes the UI maps to user-facing copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CloneError {
  TooShort,
  TooQuiet,
  Audio,
  Consent,
  Name,
  /// A designed voice needs a description.
  Description,
  /// A description that names a real person.
  RealPerson,
  /// A designed voice needs a line to speak.
  Line,
  /// The model this needs is not installed.
  NotInstalled,
  /// Stopped before it finished.
  Cancelled,
  Engine,
  Missing,
  Storage,
}

impl From<std::io::Error> for CloneError {
  fn from(error: std::io::Error) -> Self {
    log::warn!("cloned voice storage error: {error}");
    match error.kind() {
      std::io::ErrorKind::NotFound => Self::Missing,
      _ => Self::Storage,
    }
  }
}
