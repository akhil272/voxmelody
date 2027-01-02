//! Speech to text: files and the microphone become transcripts to edit and export.

pub mod commands;
mod decode;
pub mod engine;
mod error;
mod export;
pub mod live;
pub mod store;
mod text;
