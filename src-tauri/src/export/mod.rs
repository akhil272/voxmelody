//! Writes a project as WAV, MP3 or FLAC at a chosen loudness, with captions timed to its sentences.

pub mod audiobook;
pub mod captions;
pub mod commands;
pub mod encode;
pub mod error;
pub mod m4b;

use serde::{Deserialize, Serialize};

use captions::CaptionFormat;
use encode::{Format, Loudness};

/// Which part of the project to export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Range {
  Whole,
  /// The sentences selected in the editor.
  Selection,
  /// One chapter, by its place in the list.
  Chapter,
}

/// What the export dialog asks; the project remembers the last choices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportChoices {
  pub format: Format,
  /// None leaves captions out.
  pub captions: Option<CaptionFormat>,
  pub loudness: Loudness,
  /// MP3 only, in kbps.
  pub bitrate: u32,
  pub range: Range,
  #[serde(default)]
  pub chapter: usize,
  /// One file for each chapter of the chosen range.
  #[serde(default)]
  pub per_chapter: bool,
  /// One file for each speaker, the length of the whole and silent where others speak.
  #[serde(default)]
  pub per_speaker: bool,
  /// Captions as short phrases timed to their words, where the listening check has heard them.
  #[serde(default)]
  pub phrases: bool,
  /// Prepared for audiobook platforms by Fix: 44.1 kHz with room tone.
  #[serde(default)]
  pub room_tone: bool,
}
