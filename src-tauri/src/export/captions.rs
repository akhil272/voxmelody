//! SRT and VTT captions, one cue per sentence.

use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::listening::WordTime;

/// A phrase timed to its words ends at punctuation, or once it holds this many words or lasts this long.
const PHRASE_WORDS: usize = 7;
const PHRASE_MS: u64 = 3_000;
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

/// The text between two UTF-16 positions, as the editor counts them.
fn slice_utf16(text: &str, from: u32, to: u32) -> String {
  let mut at = 0u32;
  let mut out = String::new();
  for c in text.chars() {
    if at >= from && at < to {
      out.push(c);
    }
    at += c.len_utf16() as u32;
  }
  out
}

/// Short cues timed to the words, for a sentence the listening check has heard. `words` count
/// from the start of the sentence's audio.
pub fn phrases(cue: &Cue, words: &[WordTime]) -> Vec<Cue> {
  let mut out: Vec<Cue> = Vec::new();
  let mut group: Vec<&WordTime> = Vec::new();
  let close = |group: &mut Vec<&WordTime>, out: &mut Vec<Cue>| {
    if let (Some(first), Some(last)) = (group.first(), group.last()) {
      out.push(Cue {
        start_ms: cue.start_ms + u64::from(first.start_ms),
        end_ms: (cue.start_ms + u64::from(last.end_ms)).min(cue.end_ms.max(cue.start_ms)),
        text: slice_utf16(&cue.text, first.from, last.to),
        speaker: cue.speaker.clone(),
      });
    }
    group.clear();
  };
  for (index, word) in words.iter().enumerate() {
    group.push(word);
    let text = slice_utf16(&cue.text, word.from, word.to);
    // "Dr." and "St." end in a stop but not a phrase.
    let short = text.chars().filter(|c| c.is_alphabetic()).count() <= 2 && text.ends_with('.');
    let ends = text.ends_with([',', ';', ':', '.', '!', '?', '，', '；', '。']) && !short;
    // A phrase that would leave one or two words alone at the end of the sentence takes them too.
    let left = words.len() - index - 1;
    let long = left > 2
      && (group.len() >= PHRASE_WORDS
        || group.first().is_some_and(|first| u64::from(word.end_ms.saturating_sub(first.start_ms)) >= PHRASE_MS));
    if ends || long {
      close(&mut group, &mut out);
    }
  }
  close(&mut group, &mut out);
  // Each phrase stays up until the next begins, so the captions never flicker off mid-sentence.
  for index in 1..out.len() {
    let next = out[index].start_ms;
    if out[index - 1].end_ms < next {
      out[index - 1].end_ms = next;
    }
  }
  if out.is_empty() { vec![cue.clone()] } else { out }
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
  write_with(format, cues, one_block)
}

/// Keeps the line breaks inside a cue, for text that was already wrapped.
pub fn write_lines(format: CaptionFormat, cues: &[Cue]) -> String {
  write_with(format, cues, |text| text.lines().map(one_block).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n"))
}

fn write_with(format: CaptionFormat, cues: &[Cue], tidy: impl Fn(&str) -> String) -> String {
  let mut out = String::new();
  if format == CaptionFormat::Vtt {
    out.push_str("WEBVTT\n\n");
  }
  for (index, cue) in cues.iter().enumerate() {
    let text = tidy(&cue.text);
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
  fn phrases_follow_the_words() {
    let word = |from, to, start_ms, end_ms| WordTime { from, to, start_ms, end_ms };
    let text = "Hello there, my friend. How are you?";
    let words = [
      word(0, 5, 0, 300),
      word(6, 12, 300, 600),
      word(13, 15, 800, 900),
      word(16, 23, 900, 1300),
      word(24, 27, 1600, 1800),
      word(28, 31, 1800, 1900),
      word(32, 36, 1900, 2300),
    ];
    let cues = phrases(&cue(10_000, 12_500, text), &words);
    let got: Vec<(u64, u64, &str)> = cues.iter().map(|cue| (cue.start_ms, cue.end_ms, cue.text.as_str())).collect();
    assert_eq!(
      got,
      [(10_000, 10_800, "Hello there,"), (10_800, 11_600, "my friend."), (11_600, 12_300, "How are you?")]
    );
    let text = "Dr. Smith waited.";
    let words = [word(0, 3, 0, 300), word(4, 9, 300, 700), word(10, 17, 700, 1200)];
    let cues = phrases(&cue(0, 1_300, text), &words);
    assert_eq!(cues.iter().map(|cue| cue.text.as_str()).collect::<Vec<_>>(), ["Dr. Smith waited."]);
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
