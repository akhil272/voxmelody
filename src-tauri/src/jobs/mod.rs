//! One queue for every render. Rust owns each job, so closing or reloading the window never affects it.

pub mod commands;
pub mod queue;

/// What a studio asks for; the kind of job follows from the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Submission {
  Speech,
  Music,
  Mix,
}
