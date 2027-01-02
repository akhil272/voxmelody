//! Words with their times, the lines they make, and keeping the times right while lines are edited.

use serde::{Deserialize, Serialize};

/// A pause this long ends a line, and a longer one a paragraph.
const LINE_PAUSE_MS: u64 = 1_200;
const PARAGRAPH_PAUSE_MS: u64 = 2_500;
/// Lines stay short enough to read, click and edit.
const LONGEST_LINE: usize = 220;
const LONGEST_LINE_MS: u64 = 15_000;
/// A comma is as good a place to break a long line as a pause this much longer.
const COMMA_MS: u64 = 400;
/// Without a model for paragraphs, one ends at the first sentence after this many characters.
const PARAGRAPH: usize = 500;
/// A word's stop is not the end of a sentence when the next word goes on in small letters, unless
/// there is a pause like this.
const SENTENCE_PAUSE_MS: u64 = 600;
const ABBREVIATIONS: [&str; 14] = ["mr", "mrs", "ms", "dr", "st", "vs", "etc", "prof", "jr", "sr", "fig", "inc", "ltd", "approx"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Word {
  pub text: String,
  pub start_ms: u64,
  pub end_ms: u64,
  /// Written without a space before it.
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub join: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
  pub id: u32,
  pub start_ms: u64,
  pub end_ms: u64,
  pub text: String,
  /// Starts a paragraph.
  #[serde(default)]
  pub paragraph: bool,
  pub words: Vec<Word>,
}

impl Line {
  fn new(id: u32, paragraph: bool, words: Vec<Word>) -> Self {
    let (start_ms, end_ms) = (words.first().map_or(0, |word| word.start_ms), words.last().map_or(0, |word| word.end_ms));
    Self { id, start_ms, end_ms, text: join(&words), paragraph, words }
  }
}

/// The words as they are written.
pub fn join(words: &[Word]) -> String {
  let mut out = String::new();
  for word in words {
    if !out.is_empty() && !word.join {
      out.push(' ');
    }
    out.push_str(&word.text);
  }
  out
}

/// Scripts written without spaces, where every character can stand alone.
pub fn is_unspaced(c: char) -> bool {
  matches!(c as u32,
    0x0E00..=0x0EFF | 0x1000..=0x109F | 0x1780..=0x17FF | 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x3FFFF)
}

/// Marks that belong to the character before them: vowels and tones, never a word of their own.
fn is_attached(c: char) -> bool {
  !c.is_alphanumeric() || matches!(c as u32, 0x0E30..=0x0E3A | 0x0E47..=0x0E4E | 0x0EB0..=0x0EBC | 0x0EC8..=0x0ECD | 0x102B..=0x103E | 0x17B4..=0x17D3 | 0x3099..=0x309A | 0x30FC)
}

fn ends_sentence(word: &Word, next: &Word) -> bool {
  let text = word.text.trim_end_matches(['"', '\'', ')', ']', '»', '”', '’', '」', '』', '）']);
  if text.ends_with(['?', '!', '…', '。', '？', '！', '।', '॥', '؟', '۔']) {
    return true;
  }
  let Some(stem) = text.strip_suffix('.') else { return false };
  if next.start_ms.saturating_sub(word.end_ms) >= SENTENCE_PAUSE_MS {
    return true;
  }
  let letters: String = stem.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_lowercase).collect();
  let initial = letters.chars().count() == 1 && stem.chars().count() == 1;
  let goes_on = next.text.chars().next().is_some_and(char::is_lowercase);
  !initial && !goes_on && !ABBREVIATIONS.contains(&letters.as_str())
}

/// Where to break a line that is too long: the longest pause or a comma, past its first third.
fn best_break(words: &[Word]) -> usize {
  let quality = |index: usize| {
    let pause = words[index].start_ms.saturating_sub(words[index - 1].end_ms);
    pause + if words[index - 1].text.ends_with([',', ';', ':', '，', '、', '；', '،']) { COMMA_MS } else { 0 }
  };
  let first = (words.len() / 3).max(1);
  (first..words.len()).max_by_key(|index| (quality(*index), *index)).unwrap_or(words.len())
}

/// Lines of about a sentence each. Words that are only a line break start a paragraph.
pub fn lines(words: Vec<Word>) -> Vec<Line> {
  let marked = words.iter().any(|word| word.text.trim().is_empty());
  let mut lines: Vec<Line> = Vec::new();
  let mut current: Vec<Word> = Vec::new();
  let mut paragraph = true;
  let mut length = 0;
  let mut since = 0;
  let close = |current: &mut Vec<Word>, paragraph: &mut bool, since: &mut usize, lines: &mut Vec<Line>| {
    if !current.is_empty() {
      let line = Line::new(lines.len() as u32 + 1, std::mem::take(paragraph), std::mem::take(current));
      *since += line.text.chars().count();
      lines.push(line);
    }
  };
  for word in words {
    if word.text.trim().is_empty() {
      close(&mut current, &mut paragraph, &mut since, &mut lines);
      (paragraph, length, since) = (true, 0, 0);
      continue;
    }
    if let Some(last) = current.last() {
      let pause = word.start_ms.saturating_sub(last.end_ms);
      let first = current.first().map_or(0, |first| first.start_ms);
      if pause >= LINE_PAUSE_MS || ends_sentence(last, &word) {
        close(&mut current, &mut paragraph, &mut since, &mut lines);
        length = 0;
        if pause >= PARAGRAPH_PAUSE_MS || (!marked && since >= PARAGRAPH) {
          (paragraph, since) = (true, 0);
        }
      } else if length + word.text.chars().count() > LONGEST_LINE || word.end_ms.saturating_sub(first) > LONGEST_LINE_MS {
        let rest = current.split_off(best_break(&current));
        close(&mut current, &mut paragraph, &mut since, &mut lines);
        current = rest;
        length = join(&current).chars().count();
      }
    }
    length += word.text.chars().count() + usize::from(!word.join);
    current.push(word);
  }
  close(&mut current, &mut paragraph, &mut since, &mut lines);
  lines
}

/// The words of a text: parts between spaces, and single characters in scripts without spaces.
/// The second value is true for a word written without a space before it.
fn split_words(text: &str) -> Vec<(String, bool)> {
  let mut out: Vec<(String, bool)> = Vec::new();
  for part in text.split_whitespace() {
    let mut previous: Option<char> = None;
    for c in part.chars() {
      let alone = previous.is_some_and(|previous| !is_attached(c) && (is_unspaced(c) || is_unspaced(previous)));
      match out.last_mut().filter(|_| previous.is_some() && !alone) {
        Some((word, _)) => word.push(c),
        None => out.push((c.to_string(), previous.is_some())),
      }
      if previous.is_none() || !is_attached(c) {
        previous = Some(c);
      }
    }
  }
  out
}

/// Gives each part of a stretch of time its share by length.
fn share(parts: Vec<(String, bool)>, start_ms: u64, end_ms: u64) -> impl Iterator<Item = Word> {
  let total: usize = parts.iter().map(|(text, _)| text.chars().count()).sum();
  let at = move |counted: usize| start_ms + end_ms.saturating_sub(start_ms) * counted as u64 / total.max(1) as u64;
  let mut counted = 0;
  parts.into_iter().map(move |(text, join)| {
    let from = counted;
    counted += text.chars().count();
    Word { text, start_ms: at(from), end_ms: at(counted), join }
  })
}

/// What makes two words the same: their letters, whatever the case and the marks around them.
fn key(text: &str) -> String {
  let letters: String = text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
  if letters.is_empty() { text.to_string() } else { letters }
}

/// The longest run of pairs that are the same in both lists, in order.
fn pairs(old: &[String], new: &[String]) -> Vec<(usize, usize)> {
  let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
  let (a, b) = (&old[head..], &new[head..]);
  let tail = a.iter().rev().zip(b.iter().rev()).take_while(|(a, b)| a == b).count();
  let (a, b) = (&a[..a.len() - tail], &b[..b.len() - tail]);
  let width = b.len() + 1;
  let mut best = vec![0u32; (a.len() + 1) * width];
  for i in (0..a.len()).rev() {
    for j in (0..b.len()).rev() {
      best[i * width + j] = if a[i] == b[j] {
        best[(i + 1) * width + j + 1] + 1
      } else {
        best[(i + 1) * width + j].max(best[i * width + j + 1])
      };
    }
  }
  let mut out: Vec<(usize, usize)> = (0..head).map(|index| (index, index)).collect();
  let (mut i, mut j) = (0, 0);
  while i < a.len() && j < b.len() {
    if a[i] == b[j] {
      out.push((head + i, head + j));
      (i, j) = (i + 1, j + 1);
    } else if best[(i + 1) * width + j] >= best[i * width + j + 1] {
      i += 1;
    } else {
      j += 1;
    }
  }
  out.extend((0..tail).map(|index| (old.len() - tail + index, new.len() - tail + index)));
  out
}

/// The words of an edited text. Words that are still there keep their times; the others share the
/// time between them.
fn retime(words: &[Word], text: &str) -> Vec<Word> {
  let (Some(first), Some(last)) = (words.first(), words.last()) else { return Vec::new() };
  let (start, end) = (first.start_ms, last.end_ms.max(first.start_ms));
  let old: Vec<Word> = words.iter().flat_map(|word| share(split_words(&word.text), word.start_ms, word.end_ms)).collect();
  let new = split_words(text);
  let keys = |texts: Vec<&str>| texts.into_iter().map(key).collect::<Vec<_>>();
  let same = pairs(&keys(old.iter().map(|word| word.text.as_str()).collect()), &keys(new.iter().map(|(text, _)| text.as_str()).collect()));
  let mut out: Vec<Word> = Vec::with_capacity(new.len());
  let mut new = new.into_iter();
  let mut from = start;
  for (old_index, new_index) in same {
    let Word { start_ms, end_ms, .. } = old[old_index];
    let added: Vec<_> = new.by_ref().take(new_index - out.len()).collect();
    out.extend(share(added, from, start_ms.max(from)));
    out.extend(new.next().map(|(text, join)| Word { text, start_ms, end_ms, join }));
    from = end_ms;
  }
  out.extend(share(new.collect(), from, end.max(from)));
  out
}

fn find(lines: &[Line], id: u32) -> Option<usize> {
  lines.iter().position(|line| line.id == id)
}

fn tidy(text: &str) -> String {
  text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Changes a line's text; an empty text removes the line. False when there is no such line.
pub fn edit(lines: &mut Vec<Line>, id: u32, text: &str) -> bool {
  let Some(index) = find(lines, id) else { return false };
  let text = tidy(text);
  if text.is_empty() {
    let removed = lines.remove(index);
    // The paragraph begins at the next line instead.
    if let Some(next) = lines.get_mut(index) {
      next.paragraph |= removed.paragraph;
    }
    return true;
  }
  let line = &mut lines[index];
  if line.text != text {
    line.words = retime(&line.words, &text);
    line.text = text;
  }
  true
}

/// Breaks a line in two: `before` and `after` are its text around the cursor, with any edits.
/// With nothing before the cursor, the line starts a paragraph instead. Returns the line to go on in.
pub fn split(lines: &mut Vec<Line>, id: u32, before: &str, after: &str) -> Option<u32> {
  let index = find(lines, id)?;
  let (before, after) = (tidy(before), tidy(after));
  if after.is_empty() {
    return None;
  }
  if before.is_empty() {
    lines[index].paragraph = true;
    return Some(id);
  }
  let new = lines.iter().map(|line| line.id).max().unwrap_or(0) + 1;
  let line = &mut lines[index];
  let words = retime(&line.words, &format!("{before} {after}"));
  let count = split_words(&before).len().min(words.len());
  let (first, second) = words.split_at(count);
  let second = Line { text: after, ..Line::new(new, false, second.to_vec()) };
  *line = Line { text: before, ..Line::new(line.id, line.paragraph, first.to_vec()) };
  lines.insert(index + 1, second);
  Some(new)
}

/// Joins a line to the one before it; one that starts a paragraph first joins that paragraph.
/// Returns the line to go on in.
pub fn merge(lines: &mut Vec<Line>, id: u32) -> Option<u32> {
  let index = find(lines, id).filter(|index| *index > 0)?;
  if lines[index].paragraph {
    lines[index].paragraph = false;
    return Some(id);
  }
  let line = lines.remove(index);
  let previous = &mut lines[index - 1];
  let joined = previous.text.chars().last().is_some_and(|c| is_unspaced(c) || "。？！，、".contains(c)) && line.text.chars().next().is_some_and(is_unspaced);
  previous.text = format!("{}{}{}", previous.text, if joined { "" } else { " " }, line.text);
  previous.end_ms = line.end_ms.max(previous.end_ms);
  let moved = line.words.into_iter().enumerate().map(|(index, word)| Word { join: if index == 0 { joined } else { word.join }, ..word });
  previous.words.extend(moved);
  Some(previous.id)
}

/// The whole text, with an empty line between paragraphs.
pub fn script(lines: &[Line]) -> String {
  let mut out = String::new();
  for line in lines {
    if !out.is_empty() {
      let unspaced = out.chars().last().is_some_and(|c| is_unspaced(c) || "。？！".contains(c));
      out.push_str(if line.paragraph { "\n\n" } else if unspaced { "" } else { " " });
    }
    out.push_str(&line.text);
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  fn word(text: &str, start_ms: u64, end_ms: u64) -> Word {
    Word { text: text.into(), start_ms, end_ms, join: false }
  }

  /// A word every half second, 400 ms long.
  fn words(text: &str) -> Vec<Word> {
    text.split(' ').enumerate().map(|(index, text)| word(text, index as u64 * 500, index as u64 * 500 + 400)).collect()
  }

  fn texts(lines: &[Line]) -> Vec<&str> {
    lines.iter().map(|line| line.text.as_str()).collect()
  }

  #[test]
  fn makes_a_line_of_each_sentence() {
    let found = lines(words("Hello there. Dr. Smith paid 3.5 dollars, e.g. cash. \"Really?\" Yes"));
    assert_eq!(texts(&found), ["Hello there.", "Dr. Smith paid 3.5 dollars, e.g. cash.", "\"Really?\"", "Yes"]);
    assert_eq!(found.iter().map(|line| line.id).collect::<Vec<_>>(), [1, 2, 3, 4]);
    assert_eq!((found[1].start_ms, found[1].end_ms), (1_000, 4_400));
    assert_eq!(found.iter().map(|line| line.paragraph).collect::<Vec<_>>(), [true, false, false, false]);
  }

  #[test]
  fn breaks_at_pauses_and_marked_paragraphs() {
    let heard = vec![word("one", 0, 300), word("two", 1_600, 1_900), word("three", 5_000, 5_300), word("\n\n", 5_300, 5_300), word("four", 5_400, 5_700)];
    let found = lines(heard);
    assert_eq!(texts(&found), ["one", "two", "three", "four"]);
    assert_eq!(found.iter().map(|line| line.paragraph).collect::<Vec<_>>(), [true, false, true, true]);
  }

  #[test]
  fn breaks_long_lines_at_a_comma() {
    let long = format!("{} end, {}", ["word"; 20].join(" "), ["more"; 20].join(" "));
    let found = lines(words(&long));
    assert!(found[0].text.ends_with("end,"), "{}", found[0].text);
    assert!(found.iter().all(|line| line.text.chars().count() <= LONGEST_LINE && line.end_ms - line.start_ms <= LONGEST_LINE_MS + 500));
    assert_eq!(script(&found), long);
  }

  #[test]
  fn long_speech_without_marks_gets_paragraphs() {
    let found = lines(words(&["This is a sentence of some length for the test."; 40].join(" ")));
    let paragraphs = found.iter().filter(|line| line.paragraph).count();
    assert!((3..=4).contains(&paragraphs), "{paragraphs}");
  }

  #[test]
  fn edits_keep_the_times_of_words_that_stay() {
    let mut found = lines(words("the quick brown fox jumps"));
    assert!(edit(&mut found, 1, "The  quick red and white fox jumps!"));
    let line = &found[0];
    assert_eq!(line.text, "The quick red and white fox jumps!");
    let times: Vec<_> = line.words.iter().map(|word| (word.text.as_str(), word.start_ms, word.end_ms)).collect();
    assert_eq!(times[0..2], [("The", 0, 400), ("quick", 500, 900)]);
    assert_eq!(times[5..], [("fox", 1_500, 1_900), ("jumps!", 2_000, 2_400)]);
    assert!(times[2].1 >= 900 && times[4].2 <= 1_500 && times[2].2 <= times[3].1);
    assert!(edit(&mut found, 1, " ") && found.is_empty());
    assert!(!edit(&mut found, 9, "x"));
  }

  #[test]
  fn splits_and_merges() {
    let mut found = lines(words("one two three four"));
    assert_eq!(split(&mut found, 1, "one two", " three four"), Some(2));
    assert_eq!(texts(&found), ["one two", "three four"]);
    assert_eq!((found[0].end_ms, found[1].start_ms), (900, 1_000));
    assert_eq!(split(&mut found, 1, "one two", ""), None);
    assert_eq!(merge(&mut found, 2), Some(1));
    assert_eq!((texts(&found), found[0].end_ms, found[0].words.len()), (vec!["one two three four"], 1_900, 4));
    assert_eq!(merge(&mut found, 1), None);
    assert_eq!(split(&mut found, 1, "one two", "three four"), Some(2));
    // At the start of a line, Enter begins a paragraph and Backspace ends it before it joins lines.
    assert_eq!(split(&mut found, 2, "", "three four"), Some(2));
    assert!(found[1].paragraph);
    assert_eq!(merge(&mut found, 2), Some(2));
    assert!(!found[1].paragraph);
    assert_eq!(merge(&mut found, 2), Some(1));
    // In the middle of a word, each half takes its share of the time.
    assert_eq!(split(&mut found, 1, "one tw", "o three four"), Some(2));
    assert!(found[0].end_ms > 500 && found[0].end_ms <= found[1].start_ms && found[1].start_ms < 1_000);
  }

  #[test]
  fn writes_scripts_without_spaces() {
    let part = |text: &str, at: u64, join: bool| Word { join, ..word(text, at, at + 200) };
    let heard = vec![part("今天", 0, false), part("天气", 200, true), part("好。", 400, true), part("走吧。", 700, true)];
    let mut found = lines(heard);
    assert_eq!(texts(&found), ["今天天气好。", "走吧。"]);
    assert_eq!(script(&found), "今天天气好。走吧。");
    assert!(edit(&mut found, 1, "今天天气很好。"));
    assert_eq!(found[0].words.len(), 6);
    assert_eq!(join(&found[0].words), "今天天气很好。");
    assert_eq!(merge(&mut found, 2), Some(1));
    assert_eq!(found[0].text, "今天天气很好。走吧。");
  }

  #[test]
  fn paragraphs_move_on_when_their_first_line_goes() {
    let mut found = lines(words("One. Two."));
    assert!(edit(&mut found, 1, ""));
    assert!(found[0].paragraph);
  }
}
