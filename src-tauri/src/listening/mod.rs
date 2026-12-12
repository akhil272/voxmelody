//! The listening check: hears each take back, flags sentences that may not match the script, and
//! times each word (Phase 19). Results are stored with the take, so each is computed once.

pub mod commands;
pub mod compare;
pub mod listener;

use serde::{Deserialize, Serialize};

pub use compare::Difference;

/// The pack that hears takes.
pub const PACK: &str = "listening";
/// Bumped when the comparison changes, so stored results are made again.
pub const VERSION: u32 = 1;
/// A sample this close to full scale is clipped.
const CLIPPED: f32 = 0.999;
/// More clipped samples than this in a take is audible.
const CLIPPED_SAMPLES: usize = 8;
/// Quieter than this is silence.
const SILENT: f32 = 0.003;
/// A pause inside a sentence longer than this is unexpected.
const LONG_SILENCE_SECONDS: f32 = 1.6;

/// What was heard in a take.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Heard {
  pub version: u32,
  /// What the model heard, as it wrote it.
  pub text: String,
  /// Where it differs from the take's script.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub differences: Vec<Difference>,
  /// Each script word and when it is said.
  #[serde(default)]
  pub words: Vec<WordTime>,
  /// Some samples hit full scale.
  #[serde(default)]
  pub clipped: bool,
  /// A pause inside the sentence is far longer than the voice's own.
  #[serde(default)]
  pub long_silence: bool,
}

impl Heard {
  /// Something to check: words differ, or the audio clips or stops for too long.
  pub fn is_flagged(&self) -> bool {
    !self.differences.is_empty() || self.clipped || self.long_silence
  }
}

/// What the page shows about a flagged sentence.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Flag {
  pub heard: String,
  pub differences: Vec<Difference>,
  pub clipped: bool,
  pub long_silence: bool,
}

impl From<&Heard> for Flag {
  fn from(heard: &Heard) -> Self {
    Self {
      heard: heard.text.clone(),
      differences: heard.differences.clone(),
      clipped: heard.clipped,
      long_silence: heard.long_silence,
    }
  }
}

/// A word of the sentence: where it is in the text, in UTF-16 units as the editor counts, and when.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WordTime {
  pub from: u32,
  pub to: u32,
  pub start_ms: u32,
  pub end_ms: u32,
}

/// A word the model heard and when.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeardWord {
  pub word: String,
  pub start_ms: u32,
  pub end_ms: u32,
}

/// A word as compared for timing: letters and digits only, small number words as digits.
fn plain(word: &str) -> String {
  let lower: String = word.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
  let names = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
  names.iter().position(|name| *name == lower).map_or(lower, |value| value.to_string())
}

/// The script's words with their places in the text, in UTF-16 units.
fn script_words(text: &str) -> Vec<(u32, u32, String)> {
  let mut out = Vec::new();
  let mut offset = 0u32;
  let mut start: Option<(u32, String)> = None;
  for c in text.chars() {
    let width = c.len_utf16() as u32;
    if c.is_whitespace() {
      if let Some((from, word)) = start.take() {
        out.push((from, offset, word));
      }
    } else {
      start.get_or_insert_with(|| (offset, String::new())).1.push(c);
    }
    offset += width;
  }
  if let Some((from, word)) = start {
    out.push((from, offset, word));
  }
  // Punctuation alone, such as a dash, is not a word to time.
  out.retain(|(_, _, word)| word.chars().any(char::is_alphanumeric));
  out
}

/// Times each script word from the heard words: matching words take their times, and the rest
/// share the time between their neighbours by length.
pub fn time_words(text: &str, heard: &[HeardWord], duration_ms: u32) -> Vec<WordTime> {
  let script = script_words(text);
  if script.is_empty() {
    return Vec::new();
  }
  let a: Vec<String> = script.iter().map(|(_, _, word)| plain(word)).collect();
  let b: Vec<String> = heard.iter().map(|word| plain(&word.word)).collect();
  // Longest common subsequence: which script word each heard word is.
  let (n, m) = (a.len(), b.len());
  let mut table = vec![vec![0u32; m + 1]; n + 1];
  for i in (0..n).rev() {
    for j in (0..m).rev() {
      table[i][j] =
        if !a[i].is_empty() && a[i] == b[j] { table[i + 1][j + 1] + 1 } else { table[i + 1][j].max(table[i][j + 1]) };
    }
  }
  let mut matched: Vec<Option<usize>> = vec![None; n];
  let (mut i, mut j) = (0, 0);
  while i < n && j < m {
    if !a[i].is_empty() && a[i] == b[j] {
      matched[i] = Some(j);
      i += 1;
      j += 1;
    } else if table[i + 1][j] >= table[i][j + 1] {
      i += 1;
    } else {
      j += 1;
    }
  }
  let mut times: Vec<Option<(u32, u32)>> = matched.iter().map(|found| found.map(|j| (heard[j].start_ms, heard[j].end_ms))).collect();
  // Each run of unmatched script words fills the time between the matched words around it, or
  // the heard words in that gap when there are some.
  let mut index = 0;
  while index < n {
    if times[index].is_some() {
      index += 1;
      continue;
    }
    let end = (index..n).find(|k| times[*k].is_some()).unwrap_or(n);
    let before = index.checked_sub(1).and_then(|k| matched[k]);
    let after = matched.get(end).copied().flatten();
    let gap_words = &heard[before.map_or(0, |k| k + 1)..after.unwrap_or(m)];
    let (from, to) = match (gap_words.first(), gap_words.last()) {
      (Some(first), Some(last)) => (first.start_ms, last.end_ms),
      _ => (
        before.map_or(heard.first().map_or(0, |word| word.start_ms.min(duration_ms)), |k| heard[k].end_ms),
        after.map_or(heard.last().map_or(duration_ms, |word| word.end_ms.max(duration_ms.min(word.end_ms))), |k| heard[k].start_ms),
      ),
    };
    let to = to.max(from);
    let lengths: Vec<u32> = (index..end).map(|k| a[k].chars().count().max(1) as u32).collect();
    let total: u32 = lengths.iter().sum();
    let mut at = from;
    for (offset, length) in lengths.iter().enumerate() {
      let share = (to - from) * length / total.max(1);
      times[index + offset] = Some((at, at + share));
      at += share;
    }
    index = end;
  }
  script
    .iter()
    .zip(times)
    .map(|((from, to, _), time)| {
      let (start_ms, end_ms) = time.unwrap_or((0, 0));
      WordTime { from: *from, to: *to, start_ms, end_ms }
    })
    .collect()
}

/// Samples at full scale, where the take clips.
pub fn clipped(samples: &[f32]) -> bool {
  samples.iter().filter(|sample| sample.abs() >= CLIPPED).count() > CLIPPED_SAMPLES
}

/// A silence inside the speech, not at its ends, longer than the voices' own pauses.
pub fn long_silence(samples: &[f32], rate: u32) -> bool {
  let window = (rate as usize / 100).max(1);
  let loud: Vec<bool> = samples.chunks(window).map(|chunk| chunk.iter().any(|sample| sample.abs() > SILENT)).collect();
  let (Some(first), Some(last)) = (loud.iter().position(|x| *x), loud.iter().rposition(|x| *x)) else { return false };
  let limit = (LONG_SILENCE_SECONDS * 100.0) as usize;
  let mut run = 0;
  for is_loud in &loud[first..=last] {
    run = if *is_loud { 0 } else { run + 1 };
    if run > limit {
      return true;
    }
  }
  false
}

/// Everything known about a take from hearing it.
pub fn judge(script: &str, heard: &str, words: &[HeardWord], samples: &[f32], rate: u32) -> Heard {
  let duration_ms = (samples.len() as u64 * 1000 / u64::from(rate.max(1))) as u32;
  Heard {
    version: VERSION,
    text: heard.trim().to_string(),
    differences: compare::differences(script, heard),
    words: time_words(script, words, duration_ms),
    clipped: clipped(samples),
    long_silence: long_silence(samples, rate),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn word(word: &str, start_ms: u32, end_ms: u32) -> HeardWord {
    HeardWord { word: word.into(), start_ms, end_ms }
  }

  #[test]
  fn words_take_the_times_they_were_heard_at() {
    let heard = [word("Chapter", 0, 400), word("1.", 400, 700), word("The", 800, 900), word("train.", 900, 1400)];
    let times = time_words("Chapter one. The train.", &heard, 1500);
    assert_eq!(times.len(), 4);
    assert_eq!((times[1].from, times[1].to, times[1].start_ms, times[1].end_ms), (8, 12, 400, 700));
    assert_eq!((times[3].start_ms, times[3].end_ms), (900, 1400));
  }

  #[test]
  fn unheard_words_share_the_time_between_neighbours() {
    let heard = [word("Paid", 0, 300), word("Bruno", 300, 900), word("today", 1000, 1300)];
    let times = time_words("Paid $49.99 today", &heard, 1400);
    assert_eq!((times[1].start_ms, times[1].end_ms), (300, 900));
    // Positions count UTF-16 units, as the editor does.
    let times = time_words("😀 Café now", &[word("Café", 0, 300), word("now", 600, 900)], 1000);
    assert_eq!((times[0].from, times[0].to), (3, 7));
  }

  #[test]
  fn clipping_and_long_silences_are_found() {
    let mut samples = vec![0.2f32; 24_000];
    assert!(!clipped(&samples) && !long_silence(&samples, 24_000));
    samples[100..120].fill(1.0);
    assert!(clipped(&samples));
    let mut gap = vec![0.2f32; 12_000];
    gap.extend(vec![0.0f32; 48_000]);
    gap.extend(vec![0.2f32; 12_000]);
    assert!(long_silence(&gap, 24_000));
    // Silence at the ends is the voice's own.
    let mut ends = vec![0.0f32; 72_000];
    ends.extend(vec![0.2f32; 12_000]);
    assert!(!long_silence(&ends, 24_000));
  }
}
