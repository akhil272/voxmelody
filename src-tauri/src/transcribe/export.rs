//! Transcripts as plain text, subtitles and JSON.

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::store::Transcript;
use super::text::{self, Line, Word};
use crate::export::captions::{self, CaptionFormat, Cue};

/// Subtitles go on a little after the last word, so they can be read.
const SHORTEST_CUE_MS: u64 = 1_000;
/// A shorter hole between two subtitles would only flicker.
const FLICKER_MS: u64 = 300;
/// A pause inside a line that starts a new subtitle.
const CUE_PAUSE_MS: u64 = 700;
/// How far from the middle a comma is still the better place to break, as a part of a subtitle.
const COMMA_SHARE: f64 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TranscriptFormat {
  Txt,
  Srt,
  Vtt,
  Json,
}

impl TranscriptFormat {
  pub fn extension(self) -> &'static str {
    match self {
      Self::Txt => "txt",
      Self::Srt => "srt",
      Self::Vtt => "vtt",
      Self::Json => "json",
    }
  }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SubtitleStyle {
  /// Up to two lines, for films and wide videos.
  #[default]
  Standard,
  /// A few words at a time, for vertical videos.
  Short,
}

struct Limits {
  /// Characters in one line of a subtitle; a wide character counts as two.
  line: usize,
  lines: usize,
  longest_ms: u64,
}

impl SubtitleStyle {
  fn limits(self) -> Limits {
    match self {
      Self::Standard => Limits { line: 42, lines: 2, longest_ms: 6_500 },
      Self::Short => Limits { line: 24, lines: 1, longest_ms: 2_500 },
    }
  }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportChoices {
  pub format: TranscriptFormat,
  #[serde(default)]
  pub style: SubtitleStyle,
  /// Plain text says when each line was spoken.
  #[serde(default)]
  pub times: bool,
}

fn width(text: &str) -> usize {
  text.chars().map(|c| if text::is_unspaced(c) || matches!(c as u32, 0xAC00..=0xD7A3 | 0xFF00..=0xFF60) { 2 } else { 1 }).sum()
}

/// Two lines of about the same length, when one is not enough.
fn wrap(words: &[Word], limits: &Limits) -> String {
  let whole = text::join(words);
  if limits.lines < 2 || width(&whole) <= limits.line || words.len() < 2 {
    return whole;
  }
  let longer = |index: &usize| width(&text::join(&words[..*index])).max(width(&text::join(&words[*index..])));
  let middle = (1..words.len()).min_by_key(longer).unwrap_or(1);
  format!("{}\n{}", text::join(&words[..middle]), text::join(&words[middle..]))
}

fn length_ms(words: &[Word]) -> u64 {
  words.last().map_or(0, |word| word.end_ms).saturating_sub(words.first().map_or(0, |word| word.start_ms))
}

fn fits(words: &[Word], limits: &Limits) -> bool {
  length_ms(words) <= limits.longest_ms && wrap(words, limits).lines().all(|line| width(line) <= limits.line)
}

/// A line's words in subtitles of about the same length, so none ends with a single word alone.
fn split(words: &[Word], limits: &Limits) -> Vec<Vec<Word>> {
  let pause = |index: &usize| words[*index].start_ms.saturating_sub(words[*index - 1].end_ms) >= CUE_PAUSE_MS;
  let cut = if let Some(index) = (1..words.len()).find(pause) {
    index
  } else if words.len() < 2 || fits(words, limits) {
    return vec![words.to_vec()];
  } else {
    let total = width(&text::join(words));
    let parts = total.div_ceil(limits.line * limits.lines).max(length_ms(words).div_ceil(limits.longest_ms) as usize).max(2);
    // An odd number of parts leaves more on the second side.
    let target = total as f64 * (parts / 2) as f64 / parts as f64;
    let distance = |index: &usize| {
      let comma = words[*index - 1].text.ends_with([',', ';', ':', '，', '、', '；', '،']);
      let away = (width(&text::join(&words[..*index])) as f64 - target).abs();
      away - if comma { COMMA_SHARE * total as f64 / parts as f64 } else { 0.0 }
    };
    (1..words.len()).min_by(|a, b| distance(a).total_cmp(&distance(b))).unwrap_or(1)
  };
  let (first, second) = words.split_at(cut);
  [split(first, limits), split(second, limits)].concat()
}

fn cues(lines: &[Line], style: SubtitleStyle) -> Vec<Cue> {
  let limits = style.limits();
  let mut cues: Vec<Cue> = lines
    .iter()
    .flat_map(|line| split(&line.words, &limits))
    .filter_map(|words| {
      let (first, last) = (words.first()?, words.last()?);
      Some(Cue { start_ms: first.start_ms, end_ms: last.end_ms, text: wrap(&words, &limits), speaker: None })
    })
    .collect();
  for index in 0..cues.len() {
    let next = cues.get(index + 1).map_or(u64::MAX, |cue| cue.start_ms);
    let cue = &mut cues[index];
    cue.end_ms = cue.end_ms.max(cue.start_ms + SHORTEST_CUE_MS);
    if next.saturating_sub(cue.end_ms) < FLICKER_MS {
      cue.end_ms = next;
    }
    cue.end_ms = cue.end_ms.min(next).max(cue.start_ms);
  }
  cues
}

fn clock(ms: u64) -> String {
  let (hours, minutes, seconds) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1_000 % 60);
  if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes:02}:{seconds:02}") }
}

fn seconds(ms: u64) -> f64 {
  ms as f64 / 1000.0
}

pub fn write(transcript: &Transcript, lines: &[Line], choices: ExportChoices) -> String {
  match choices.format {
    TranscriptFormat::Txt if choices.times => {
      let times = lines.iter().enumerate().map(|(index, line)| {
        let gap = if line.paragraph && index > 0 { "\n" } else { "" };
        format!("{gap}[{}] {}\n", clock(line.start_ms), line.text)
      });
      times.collect()
    }
    TranscriptFormat::Txt => format!("{}\n", text::script(lines)),
    TranscriptFormat::Srt => captions::write_lines(CaptionFormat::Srt, &cues(lines, choices.style)),
    TranscriptFormat::Vtt => captions::write_lines(CaptionFormat::Vtt, &cues(lines, choices.style)),
    TranscriptFormat::Json => {
      let word = |word: &Word| json!({ "word": word.text, "start": seconds(word.start_ms), "end": seconds(word.end_ms) });
      let line = |line: &Line| {
        json!({
          "start": seconds(line.start_ms),
          "end": seconds(line.end_ms),
          "text": line.text,
          "words": line.words.iter().map(word).collect::<Vec<_>>(),
        })
      };
      let all = json!({
        "title": transcript.title,
        "language": transcript.language,
        "duration": seconds(transcript.duration_ms),
        "text": text::script(lines),
        "segments": lines.iter().map(line).collect::<Vec<_>>(),
      });
      format!("{all:#}\n")
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn sample(text: &str) -> Vec<Line> {
    let words = text.split(' ').enumerate().map(|(index, text)| {
      let start_ms = index as u64 * 400;
      Word { text: text.into(), start_ms, end_ms: start_ms + 300, join: false }
    });
    text::lines(words.collect())
  }

  fn choices(format: TranscriptFormat, style: SubtitleStyle, times: bool) -> ExportChoices {
    ExportChoices { format, style, times }
  }

  #[test]
  fn writes_text() {
    let lines = sample("Hello there. How are you?");
    let transcript = Transcript::default();
    let text = |times| write(&transcript, &lines, choices(TranscriptFormat::Txt, SubtitleStyle::Standard, times));
    assert_eq!(text(false), "Hello there. How are you?\n");
    assert_eq!(text(true), "[00:00] Hello there.\n[00:00] How are you?\n");
  }

  #[test]
  fn subtitles_fit_their_style() {
    let long = "When the sun went down behind the hills the whole village came out to the square, and for a while nobody said anything at all because it was so beautiful";
    let lines = sample(long);
    for style in [SubtitleStyle::Standard, SubtitleStyle::Short] {
      let (found, limits) = (cues(&lines, style), style.limits());
      assert!(found.len() > 1);
      for (index, cue) in found.iter().enumerate() {
        assert!(cue.text.lines().count() <= limits.lines && cue.text.lines().all(|line| width(line) <= limits.line), "{}", cue.text);
        assert!(cue.text.split_whitespace().count() > 1, "{}", cue.text);
        assert!(cue.end_ms > cue.start_ms && found.get(index + 1).is_none_or(|next| cue.end_ms <= next.start_ms));
      }
      let whole: Vec<_> = found.iter().flat_map(|cue| cue.text.split_whitespace()).collect();
      assert_eq!(whole.join(" "), long);
    }
    let srt = write(&Transcript::default(), &sample("Hello there."), choices(TranscriptFormat::Srt, SubtitleStyle::Standard, false));
    assert_eq!(srt, "1\n00:00:00,000 --> 00:00:01,000\nHello there.\n\n");
  }

  #[test]
  fn json_has_words() {
    let json = write(&Transcript::default(), &sample("Hello there."), choices(TranscriptFormat::Json, SubtitleStyle::Standard, false));
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["segments"][0]["words"][1]["word"], "there.");
    assert_eq!(value["segments"][0]["words"][1]["start"], 0.4);
  }
}
