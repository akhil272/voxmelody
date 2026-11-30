//! Splits a script into the sentences that are rendered one by one.
//! Line ends close a sentence; a blank line starts a paragraph.

#[path = "../../../shared/abbreviations.rs"]
mod abbreviations;
use abbreviations::ENGLISH_ABBREVIATIONS;

/// Longer sentences are split at a comma or semicolon near this many characters.
const LONG: usize = 300;
/// A split never leaves a piece shorter than this, when it can be helped.
const SHORTEST: usize = 60;
const ENDS: [char; 4] = ['.', '!', '?', '।'];
/// Full-width marks end a sentence with no space after them, as in Japanese and Chinese.
const WIDE_ENDS: [char; 3] = ['。', '！', '？'];
/// May follow the end of a sentence before the space, as in `"Stop."`.
const CLOSING: [char; 7] = ['"', '\'', '\u{201d}', '\u{2019}', ')', ']', '»'];
const BREAKS: [char; 2] = [',', ';'];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
  pub text: String,
  /// Starts a paragraph; the first segment always does.
  pub paragraph: bool,
}

pub fn split(script: &str) -> Vec<Segment> {
  let mut segments = Vec::new();
  let mut paragraph = true;
  for line in script.lines() {
    let line = line.trim();
    if line.is_empty() {
      paragraph = true;
      continue;
    }
    for sentence in sentences(line) {
      for piece in shorten(sentence) {
        segments.push(Segment { text: piece.to_string(), paragraph });
        paragraph = false;
      }
    }
  }
  segments
}

/// Whether the word that ends at a full stop is an abbreviation, such as "Dr." or "e.g.".
fn is_abbreviation(word: &str) -> bool {
  let word = word.trim_start_matches(|c: char| !c.is_alphanumeric());
  ENGLISH_ABBREVIATIONS.iter().any(|(short, _)| *short == word)
}

/// Sentences in one line, cut after an end mark and any closing quote that a space follows.
fn sentences(line: &str) -> Vec<&str> {
  let mut found = Vec::new();
  let mut start = 0;
  let chars: Vec<(usize, char)> = line.char_indices().collect();
  let mut index = 0;
  while index < chars.len() {
    let (_, c) = chars[index];
    index += 1;
    let wide = WIDE_ENDS.contains(&c);
    if !ENDS.contains(&c) && !wide {
      continue;
    }
    let ending = |c: char| ENDS.contains(&c) || WIDE_ENDS.contains(&c) || CLOSING.contains(&c) || c == '」';
    while index < chars.len() && ending(chars[index].1) {
      index += 1;
    }
    let end = chars.get(index).map_or(line.len(), |(at, _)| *at);
    let followed_by_space = wide || chars.get(index).is_none_or(|(_, next)| next.is_whitespace());
    let word = line[start..end].split_whitespace().next_back().unwrap_or_default();
    if followed_by_space && !(c == '.' && is_abbreviation(word.trim_end_matches(CLOSING))) {
      found.push(line[start..end].trim());
      start = end;
    }
  }
  found.push(line[start..].trim());
  found.into_iter().filter(|sentence| !sentence.is_empty()).collect()
}

/// Splits a very long sentence at a comma or semicolon, or else at a space, near `LONG` characters.
fn shorten(sentence: &str) -> Vec<&str> {
  let mut pieces = Vec::new();
  let mut rest = sentence;
  while rest.chars().count() > LONG {
    let limit = rest.char_indices().nth(LONG).map_or(rest.len(), |(at, _)| at);
    let head = &rest[..limit];
    let after = |at: usize| at + head[at..].chars().next().map_or(1, char::len_utf8);
    let shortest = head.char_indices().nth(SHORTEST).map_or(0, |(at, _)| at);
    let cut = head
      .rmatch_indices(BREAKS)
      .map(|(at, _)| after(at))
      .find(|at| *at >= shortest && head[*at..].starts_with(char::is_whitespace))
      .or_else(|| head.rfind(char::is_whitespace).filter(|at| *at > 0))
      .unwrap_or(limit);
    pieces.push(rest[..cut].trim());
    rest = rest[cut..].trim_start();
  }
  pieces.push(rest);
  pieces.into_iter().filter(|piece| !piece.is_empty()).collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  fn texts(script: &str) -> Vec<String> {
    split(script).into_iter().map(|segment| segment.text).collect()
  }

  /// Nothing is lost or repeated: the same characters in the same order, ignoring spaces.
  fn assert_whole(script: &str) {
    let squeeze = |text: &str| text.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    assert_eq!(squeeze(&texts(script).concat()), squeeze(script), "{script}");
  }

  #[test]
  fn splits_sentences_and_keeps_abbreviations() {
    assert_eq!(texts("Dr. Smith arrived. He was late! Was he?"), ["Dr. Smith arrived.", "He was late!", "Was he?"]);
    assert_eq!(texts("Tea, e.g. green, etc. is fine."), ["Tea, e.g. green, etc. is fine."]);
    assert_eq!(texts("It costs 3.5 dollars. Then 4."), ["It costs 3.5 dollars.", "Then 4."]);
    assert_eq!(texts("Wait... what?! Fine."), ["Wait...", "what?!", "Fine."]);
  }

  #[test]
  fn keeps_quotes_with_their_sentence() {
    assert_eq!(texts("\"Stop.\" She left. (Quietly.) Done"), ["\"Stop.\"", "She left.", "(Quietly.)", "Done"]);
    assert_eq!(texts("He said \u{201c}go.\u{201d} Then"), ["He said \u{201c}go.\u{201d}", "Then"]);
  }

  #[test]
  fn lines_are_sentences_and_blank_lines_paragraphs() {
    let segments = split("Chapter One\n\nIt began. Slowly.\n- first\n- second\n\n\nEnd");
    let marks: Vec<(&str, bool)> = segments.iter().map(|s| (s.text.as_str(), s.paragraph)).collect();
    assert_eq!(
      marks,
      [
        ("Chapter One", true),
        ("It began.", true),
        ("Slowly.", false),
        ("- first", false),
        ("- second", false),
        ("End", true)
      ]
    );
    assert!(split("  \n\n ").is_empty());
  }

  #[test]
  fn other_languages() {
    assert_eq!(texts("नमस्ते। आप कैसे हैं? ठीक।"), ["नमस्ते।", "आप कैसे हैं?", "ठीक।"]);
    assert_eq!(texts("¿Qué tal? Bien. «Sí.» Vale"), ["¿Qué tal?", "Bien.", "«Sí.»", "Vale"]);
    assert_eq!(texts("こんにちは。元気です！「はい。」次"), ["こんにちは。", "元気です！", "「はい。」", "次"]);
  }

  #[test]
  fn splits_long_sentences_near_a_comma() {
    let clause = "a clause with several words in it";
    let long = vec![clause; 20].join(", ") + ".";
    let pieces = texts(&long);
    assert!(pieces.len() > 1);
    assert!(pieces.iter().all(|piece| piece.chars().count() <= LONG), "{pieces:?}");
    assert!(pieces[..pieces.len() - 1].iter().all(|piece| piece.ends_with(',')));
    let words = "word ".repeat(200);
    assert!(texts(&words).iter().all(|piece| piece.chars().count() <= LONG));
    let unbroken = "x".repeat(700);
    assert_eq!(texts(&unbroken).concat(), unbroken);
  }

  #[test]
  fn never_drops_or_repeats_text() {
    for script in [
      "Dr. Who? Mr. X. 3.5. 4.\n\nHeading\n* a.\n* b!",
      "\"Quoted.\"\u{201d}) Next... and? yes!? «no.»",
      "ends without a stop",
      "Price: $49.99. Done.\n\n\n  Indented line.  \n",
      &format!("{}. Short.", "long, ".repeat(120)),
      "नमस्ते। दुनिया।",
    ] {
      assert_whole(script);
    }
  }
}
