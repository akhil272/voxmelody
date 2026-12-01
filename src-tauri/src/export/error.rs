use serde::Serialize;

/// Stable codes the UI maps to user-facing copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportError {
  /// Nothing in the chosen range has audio yet.
  Empty,
  /// Some of the range is out of date and the user has not chosen to export it anyway.
  OutOfDate,
  /// A take's file is missing or unreadable.
  Missing,
  DiskFull,
  Output,
  Request,
}

impl From<std::io::Error> for ExportError {
  fn from(error: std::io::Error) -> Self {
    match error.kind() {
      std::io::ErrorKind::StorageFull => Self::DiskFull,
      std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidData => Self::Missing,
      _ => Self::Output,
    }
  }
}
