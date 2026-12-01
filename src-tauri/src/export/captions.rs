//! SRT and VTT captions, one cue per sentence.

use std::fmt::Write;

use serde::{Deserialize, Serialize};

/// Sentences longer than this are split at commas, by their share of the characters.
const LONGEST_CUE_MS: u64 = 7_000;
/// A piece shorter than this is joined to the one before it.
const SHORTEST_PIECE: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CaptionFormat {
  Srt,
  Vtt,
}

impl CaptionFormat {
  pub fn extension(self) -> &'static str {
    match self {
      Self::Srt => "srt",
      Self::Vtt => "vtt",
    }
  }
}

/// What is heard from `start_ms` to `end_ms`, and who says it.
#[derive(Debug, Clone, PartialEq)]
pub struct Cue {
  pub start_ms: u64,
  pub end_ms: u64,
  pub text: String,
  pub speaker: Option<String>,
}

/// Splits after commas and semicolons, keeping each piece's punctuation.
fn pieces(text: &str) -> Vec<String> {
  let mut pieces: Vec<String> = Vec::new();
  let mut current = String::new();
  let mut chars = text.chars().peekable();
  while let Some(char) = chars.next() {
    current.push(char);
    let breaks = matches!(char, ',' | ';' | '，' | '；') && chars.peek().is_none_or(|next| next.is_whitespace());
    if breaks && current.trim().chars().count() >= SHORTEST_PIECE {
      pieces.push(current.trim().to_string());
      current.clear();
    }
  }
  let rest = current.trim();
  match pieces.last_mut() {
    Some(last) if rest.chars().count() < SHORTEST_PIECE && !rest.is_empty() => {
      last.push(' ');
      last.push_str(rest);
    }
    _ if !rest.is_empty() => pieces.push(rest.to_string()),
    _ => {}
  }
  pieces
}

/// One cue, or several for a long sentence, timed by each piece's share of the characters.
/// Approximate until word timing exists.
pub fn split(cue: Cue) -> Vec<Cue> {
  let length = cue.end_ms.saturating_sub(cue.start_ms);
  let parts = pieces(&cue.text);
  if length <= LONGEST_CUE_MS || parts.len() < 2 {
    return vec![cue];
  }
  let total: usize = parts.iter().map(|part| part.chars().count()).sum();
  let mut start = cue.start_ms;
  let mut counted = 0usize;
  let count = parts.len();
  parts
    .into_iter()
    .enumerate()
    .map(|(index, text)| {
      counted += text.chars().count();
      let end = if index + 1 == count { cue.end_ms } else { cue.start_ms + length * counted as u64 / total.max(1) as u64 };
      let piece = Cue { start_ms: start, end_ms: end, text, speaker: cue.speaker.clone() };
      start = end;
      piece
    })
    .collect()
}

fn time(ms: u64, separator: char) -> String {
  let (hours, minutes, seconds, rest) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000);
  format!("{hours:02}:{minutes:02}:{seconds:02}{separator}{rest:03}")
}

/// Cue text never holds a blank line, which would end the cue early.
fn one_block(text: &str) -> String {
  text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn write(format: CaptionFormat, cues: &[Cue]) -> String {
  let mut out = String::new();
  if format == CaptionFormat::Vtt {
    out.push_str("WEBVTT\n\n");
  }
  for (index, cue) in cues.iter().enumerate() {
    let text = one_block(&cue.text);
    match format {
      CaptionFormat::Srt => {
        let line = cue.speaker.as_ref().map_or(text.clone(), |speaker| format!("{}: {text}", speaker.to_uppercase()));
        let _ = write!(out, "{}\n{} --> {}\n{line}\n\n", index + 1, time(cue.start_ms, ','), time(cue.end_ms, ','));
      }
      CaptionFormat::Vtt => {
        let escaped = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let line = cue.speaker.as_ref().map_or(escaped.clone(), |speaker| {
          format!("<v {}>{escaped}", speaker.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;"))
        });
        let _ = write!(out, "{} --> {}\n{line}\n\n", time(cue.start_ms, '.'), time(cue.end_ms, '.'));
      }
    }
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  fn cue(start_ms: u64, end_ms: u64, text: &str) -> Cue {
    Cue { start_ms, end_ms, text: text.into(), speaker: None }
  }

  #[test]
  fn writes_srt_and_vtt() {
    let cues = [cue(0, 1_500, "Hello there."), cue(3_723_004, 3_725_000, "A <b> & c.")];
    let srt = write(CaptionFormat::Srt, &cues);
    assert_eq!(srt, "1\n00:00:00,000 --> 00:00:01,500\nHello there.\n\n2\n01:02:03,004 --> 01:02:05,000\nA <b> & c.\n\n");
    let vtt = write(CaptionFormat::Vtt, &cues);
    assert!(vtt.starts_with("WEBVTT\n\n00:00:00.000 --> 00:00:01.500\nHello there.\n\n"));
    assert!(vtt.contains("A &lt;b&gt; &amp; c."));
  }

  #[test]
  fn names_speakers() {
    let cues = [Cue { speaker: Some("John".into()), ..cue(0, 1000, "Are you\n\nready?") }];
    assert!(write(CaptionFormat::Srt, &cues).contains("\nJOHN: Are you ready?\n"));
    assert!(write(CaptionFormat::Vtt, &cues).contains("\n<v John>Are you ready?\n"));
  }

  #[test]
  fn splits_long_sentences_at_commas() {
    let text = "When the harbour was silent, the boats lay still in the water, and nobody spoke at all.";
    let parts = split(cue(1_000, 11_000, text));
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0].text, "When the harbour was silent,");
    assert_eq!((parts[0].start_ms, parts[2].end_ms), (1_000, 11_000));
    assert!(parts.windows(2).all(|pair| pair[0].end_ms == pair[1].start_ms));
    // Short sentences and those without commas stay whole.
    assert_eq!(split(cue(0, 3_000, text)).len(), 1);
    assert_eq!(split(cue(0, 9_000, "No commas here at all in this long one")).len(), 1);
    // A tiny tail joins the piece before it.
    assert_eq!(pieces("A long enough opening part, yes."), ["A long enough opening part, yes."]);
  }
}
