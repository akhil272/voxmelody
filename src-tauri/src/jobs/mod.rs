//! One queue for every render. Rust owns each job, so closing or reloading the window never affects it.

pub mod commands;
pub mod queue;
pub mod speeds;

/// What a studio asks for; the kind of job follows from the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Submission {
  Speech,
  Music,
  Mix,
  /// A recording to write down.
  Transcribe,
  /// A voice project's out-of-date sentences and its Current render.
  Project,
}
