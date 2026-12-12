//! Pronunciation: words said another way, for one project or for all of them. Rules change the
//! text sent to the engine, so they change take keys and only sentences with the word render again.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

const FILE: &str = "pronunciation.json";
const TEMPORARY: &str = "pronunciation.part";
const MAX_WORD: usize = 100;
const MAX_SAY: usize = 200;
/// More rules than this in one list are refused.
pub const MAX_RULES: usize = 2_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
  /// One word or a few, as written in scripts.
  pub word: String,
  /// How it should be said, spelled for the voice.
  pub say: String,
  /// Only the same capitals match; otherwise any.
  #[serde(default)]
  pub match_case: bool,
}

impl Rule {
  pub fn is_valid(&self) -> bool {
    let word = self.word.trim();
    let say = self.say.trim();
    !word.is_empty()
      && !say.is_empty()
      && word.chars().count() <= MAX_WORD
      && say.chars().count() <= MAX_SAY
      && !word.contains(['\n', '\r'])
      && !say.contains(['\n', '\r'])
  }

  /// The same word, whatever its capitals unless both match case.
  pub fn same_word(&self, other: &Self) -> bool {
    if self.match_case && other.match_case { self.word == other.word } else { self.word.to_lowercase() == other.word.to_lowercase() }
  }

  /// Bytes of `text` at its start that match the word, or none.
  fn matches_at(&self, text: &str) -> Option<usize> {
    if self.match_case {
      return text.starts_with(&self.word).then_some(self.word.len());
    }
    let mut rest = text.char_indices();
    for wanted in self.word.chars() {
      let (_, found) = rest.next()?;
      if !found.to_lowercase().eq(wanted.to_lowercase()) {
        return None;
      }
    }
    Some(rest.next().map_or(text.len(), |(index, _)| index))
  }
}

/// Letters and digits make words; anything else ends one.
fn is_word(character: char) -> bool {
  character.is_alphanumeric()
}

/// Where whole-word matches of a rule start and end in `text`.
fn find(text: &str, rule: &Rule, from: usize) -> Option<(usize, usize)> {
  let starts_word = rule.word.chars().next().is_some_and(is_word);
  let ends_word = rule.word.chars().next_back().is_some_and(is_word);
  let mut previous = text[..from].chars().next_back();
  for (index, character) in text[from..].char_indices() {
    let start = from + index;
    let boundary_before = !starts_word || previous.is_none_or(|before| !is_word(before));
    if boundary_before && let Some(length) = rule.matches_at(&text[start..]) {
      let end = start + length;
      if !ends_word || text[end..].chars().next().is_none_or(|after| !is_word(after)) {
        return Some((start, end));
      }
    }
    previous = Some(character);
  }
  None
}

#[cfg(test)]
fn contains(text: &str, rule: &Rule) -> bool {
  find(text, rule, 0).is_some()
}

/// The text as it should be spoken: each whole-word match replaced, longest words first,
/// in one pass so a replacement is never replaced again. Earlier lists win over later ones.
pub fn apply(text: &str, lists: &[&[Rule]]) -> String {
  let mut rules: Vec<&Rule> = Vec::new();
  for rule in lists.iter().flat_map(|list| list.iter()) {
    if rule.is_valid() && !rules.iter().any(|other| other.same_word(rule)) {
      rules.push(rule);
    }
  }
  if rules.is_empty() {
    return text.to_string();
  }
  rules.sort_by_key(|rule| std::cmp::Reverse(rule.word.chars().count()));
  let mut spoken = String::with_capacity(text.len());
  let mut cursor = 0;
  loop {
    // The earliest match; the longest rule wins at the same place.
    let next = rules.iter().filter_map(|rule| find(text, rule, cursor).map(|found| (found, *rule))).min_by_key(|((start, _), _)| *start);
    let Some(((start, end), rule)) = next else { break };
    spoken.push_str(&text[cursor..start]);
    spoken.push_str(rule.say.trim());
    cursor = end;
  }
  spoken.push_str(&text[cursor..]);
  spoken
}

/// Rules for every project, in `pronunciation.json` beside `preferences.json`.
pub struct Words {
  file: PathBuf,
  lock: Mutex<()>,
}

impl Words {
  pub fn new(dir: PathBuf) -> Self {
    Self { file: dir.join(FILE), lock: Mutex::new(()) }
  }

  pub fn load(&self) -> Vec<Rule> {
    fs::read(&self.file).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default()
  }

  /// Reads, changes and writes the list in one step.
  pub fn change<T>(&self, change: impl FnOnce(&mut Vec<Rule>) -> T) -> std::io::Result<T> {
    let _guard = self.lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut rules = self.load();
    let result = change(&mut rules);
    let temporary = self.file.with_file_name(TEMPORARY);
    fs::write(&temporary, serde_json::to_vec_pretty(&rules)?)?;
    fs::rename(temporary, &self.file)?;
    Ok(result)
  }
}

/// Puts a rule in a list, replacing any for the same word.
pub fn put(list: &mut Vec<Rule>, rule: Rule) -> bool {
  list.retain(|other| !other.same_word(&rule));
  if list.len() >= MAX_RULES {
    return false;
  }
  list.push(rule);
  true
}

#[cfg(test)]
mod tests {
  use super::*;

  fn rule(word: &str, say: &str) -> Rule {
    Rule { word: word.into(), say: say.into(), match_case: false }
  }

  #[test]
  fn replaces_whole_words_ignoring_case() {
    let rules = [rule("VoxMelody", "Vox Melody"), rule("GIF", "jif")];
    let said = apply("voxmelody's GIFs and a gif. VoxMelodyX", &[&rules]);
    assert_eq!(said, "Vox Melody's GIFs and a jif. VoxMelodyX");
  }

  #[test]
  fn longest_first_and_never_twice() {
    let rules = [rule("New York", "Noo York"), rule("York", "Yorrk"), rule("Noo", "nope")];
    assert_eq!(apply("New York and York.", &[&rules]), "Noo York and Yorrk.");
  }

  #[test]
  fn earlier_lists_win_and_case_can_matter() {
    let project = [rule("SQL", "sequel")];
    let all = [rule("sql", "S Q L"), Rule { word: "Bill".into(), say: "Will".into(), match_case: true }];
    assert_eq!(apply("SQL by Bill, not bill.", &[&project, &all]), "sequel by Will, not bill.");
    assert!(contains("Ask about sql.", &project[0]) && !contains("sqlite", &project[0]));
  }

  #[test]
  fn handles_symbols_and_other_scripts() {
    let rules = [rule("C++", "C plus plus"), rule("नमस्ते", "namaste")];
    assert_eq!(apply("I like C++. नमस्ते!", &[&rules]), "I like C plus plus. namaste!");
    assert!(!rule(" ", "x").is_valid() && !rule("a\nb", "x").is_valid());
  }

  #[test]
  fn stores_all_project_words() {
    let dir = tempfile::tempdir().unwrap();
    let words = Words::new(dir.path().into());
    assert!(words.load().is_empty());
    words.change(|list| put(list, rule("Gif", "jif"))).unwrap();
    words.change(|list| put(list, rule("gif", "gif"))).unwrap();
    assert_eq!(words.load(), [rule("gif", "gif")]);
  }
}
