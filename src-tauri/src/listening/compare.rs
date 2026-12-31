//! Compares a script sentence with what the listening model heard. Both sides are reduced to
//! plain words, with numbers as digits since recognisers write them that way: "forty-nine" and
//! "49" agree, and "twenty twenty-six" becomes "20 26", which agrees with "2026" once joined.

use serde::{Deserialize, Serialize};

/// One place where the take did not say what the script says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Difference {
  /// The script's words here, normalised; empty when a word was added.
  pub script: String,
  /// What was heard instead; empty when words were left out.
  pub heard: String,
}

const UNITS: [&str; 20] = [
  "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen",
  "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
const ORDINALS: [(&str, u64); 7] =
  [("first", 1), ("second", 2), ("third", 3), ("fifth", 5), ("eighth", 8), ("ninth", 9), ("twelfth", 12)];
/// Words that only shape how a number or price is read.
const FILLER: [&str; 8] = ["a", "the", "o", "oh", "cents", "cent", "pence", "penny"];
/// Sounds Ming makes where a script has them in brackets; they are not words to hear.
const SOUNDS: [&str; 4] = ["[laughter]", "[sigh]", "[cough]", "[breathing]"];
/// British spellings, compared as American ones.
const SPELLINGS: [(&str, &str); 10] = [
  ("harbour", "harbor"),
  ("neighbour", "neighbor"),
  ("colour", "color"),
  ("favourite", "favorite"),
  ("centre", "center"),
  ("theatre", "theater"),
  ("grey", "gray"),
  ("metre", "meter"),
  ("travelled", "traveled"),
  ("realise", "realize"),
];
const SHORT: [(&str, &str); 10] = [
  ("dr", "doctor"),
  ("mr", "mister"),
  ("mrs", "missus"),
  ("st", "saint"),
  ("vs", "versus"),
  ("ok", "okay"),
  ("percent", "%"),
  ("dollar", "dollars"),
  ("pound", "pounds"),
  ("euro", "euros"),
];
/// Two words this alike count as the same, so a recogniser's spelling of a name is not a misreading.
const ALIKE: f64 = 0.8;

fn unit(word: &str) -> Option<u64> {
  UNITS.iter().position(|unit| *unit == word).map(|value| value as u64)
}

fn ten(word: &str) -> Option<u64> {
  TENS.iter().position(|ten| !ten.is_empty() && *ten == word).map(|value| value as u64 * 10)
}

fn scale(word: &str) -> Option<u64> {
  match word {
    "thousand" => Some(1_000),
    "million" => Some(1_000_000),
    "billion" => Some(1_000_000_000),
    _ => None,
  }
}

fn ordinal(word: &str) -> Option<u64> {
  if let Some((_, value)) = ORDINALS.iter().find(|(name, _)| *name == word) {
    return Some(*value);
  }
  if let Some(stem) = word.strip_suffix("ieth") {
    return ten(&format!("{stem}y"));
  }
  word.strip_suffix("th").and_then(unit)
}

#[derive(Clone, Copy, PartialEq)]
enum Last {
  None,
  Unit,
  Teen,
  Tens,
  Hundred,
  Scale,
}

/// Runs of number words as digits; "nineteen thirty two" becomes "19 32".
fn numbers(tokens: Vec<String>) -> Vec<String> {
  let mut out = Vec::new();
  let (mut total, mut part, mut active, mut last) = (0u64, 0u64, false, Last::None);
  let flush = |out: &mut Vec<String>, total: &mut u64, part: &mut u64, active: &mut bool, last: &mut Last| {
    if *active {
      out.push((*total + *part).to_string());
    }
    (*total, *part, *active, *last) = (0, 0, false, Last::None);
  };
  let starts_number = |word: Option<&String>| word.is_some_and(|word| unit(word).is_some() || ten(word).is_some());
  let mut list = tokens.into_iter().peekable();
  while let Some(word) = list.next() {
    if let Some(value) = unit(&word) {
      if matches!(last, Last::Unit | Last::Teen) || (last == Last::Tens && value >= 10) {
        flush(&mut out, &mut total, &mut part, &mut active, &mut last);
      }
      part += value;
      last = if value >= 10 { Last::Teen } else { Last::Unit };
      active = true;
    } else if let Some(value) = ten(&word) {
      if matches!(last, Last::Tens | Last::Unit | Last::Teen) {
        flush(&mut out, &mut total, &mut part, &mut active, &mut last);
      }
      part += value;
      (last, active) = (Last::Tens, true);
    } else if word == "hundred" && active {
      part = part.max(1) * 100;
      last = Last::Hundred;
    } else if let Some(size) = scale(&word).filter(|_| active) {
      total += part.max(1) * size;
      (part, last) = (0, Last::Scale);
    } else if let Some(value) = ordinal(&word) {
      if matches!(last, Last::Unit | Last::Teen) || (last == Last::Tens && value >= 10) {
        flush(&mut out, &mut total, &mut part, &mut active, &mut last);
      }
      // An ordinal is compared as its number: recognisers write "November 25" for "25th".
      out.push((total + part + value).to_string());
      (total, part, active, last) = (0, 0, false, Last::None);
    } else if word == "and"
      && (active || out.last().is_some_and(|last| ["dollars", "pounds", "euros"].contains(&last.as_str())))
      && starts_number(list.peek())
    {
      // "one hundred and fifty", "forty-nine dollars and ninety-nine cents".
      continue;
    } else {
      flush(&mut out, &mut total, &mut part, &mut active, &mut last);
      out.push(word);
    }
  }
  flush(&mut out, &mut total, &mut part, &mut active, &mut last);
  out
}

fn currency(sign: char) -> Option<&'static str> {
  match sign {
    '$' => Some("dollars"),
    '£' => Some("pounds"),
    '€' => Some("euros"),
    _ => None,
  }
}

/// Splits text into lowercase words, digits, and "%", with prices, ordinals and grouped digits made plain.
fn tokens(text: &str) -> Vec<String> {
  let text: String = text.to_lowercase().replace(['’', '‘'], "'").chars().filter_map(indic).collect();
  let text = ranges(&text).replace(['-', '–', '—', '/'], " ");
  let chars: Vec<char> = text.chars().collect();
  let mut out: Vec<String> = Vec::new();
  let mut index = 0;
  while index < chars.len() {
    let c = chars[index];
    if let Some(currency) = currency(c).filter(|_| chars.get(index + 1).is_some_and(char::is_ascii_digit)) {
      // "$49.99" says "49 dollars 99".
      let (whole, next) = digits(&chars, index + 1);
      out.push(whole);
      out.push(currency.into());
      index = next;
      if chars.get(index) == Some(&'.') && chars.get(index + 1).is_some_and(char::is_ascii_digit) {
        let (cents, next) = digits(&chars, index + 1);
        out.push(cents);
        index = next;
      }
    } else if c.is_ascii_digit() {
      let (number, next) = digits(&chars, index);
      index = next;
      // "25th", "1st": an ordinal, whatever its ending.
      let ending: String = chars[index..].iter().take(2).collect();
      if ["st", "nd", "rd", "th"].contains(&ending.as_str()) && !chars.get(index + 2).is_some_and(|c| c.is_alphanumeric()) {
        out.push(number);
        index += 2;
      } else if chars.get(index) == Some(&'%') {
        out.push(number);
        out.push("%".into());
        index += 1;
      } else {
        out.push(number);
      }
    } else if in_word(c) {
      let start = index;
      while index < chars.len() && in_word(chars[index]) {
        index += 1;
      }
      let word: String = chars[start..index].iter().collect::<String>().trim_matches('\'').to_string();
      if !word.is_empty() {
        out.push(word);
      }
    } else {
      index += 1;
    }
  }
  out
}

/// Indian scripts are written with marks that recognisers drop or swap: the nukta goes, the
/// chandrabindu reads as the anusvara, and Devanagari digits become ASCII ones.
fn indic(c: char) -> Option<char> {
  match c {
    '\u{093C}' | '\u{09BC}' | '\u{0A3C}' | '\u{0ABC}' => None,
    '\u{0901}' => Some('\u{0902}'),
    '\u{0966}'..='\u{096F}' => char::from_digit(c as u32 - 0x0966, 10),
    _ => Some(c),
  }
}

/// Letters, apostrophes, and the vowel signs and viramas of Indian scripts, which Rust does not count as letters.
fn in_word(c: char) -> bool {
  c.is_alphabetic() || c == '\'' || (('\u{0900}'..='\u{0DFF}').contains(&c) && !matches!(c, '\u{0964}' | '\u{0965}'))
}

/// "3-2" as "3 to 2", as a score or a range is read.
fn ranges(text: &str) -> String {
  let chars: Vec<char> = text.chars().collect();
  let mut out = String::with_capacity(text.len());
  for (index, c) in chars.iter().enumerate() {
    let before = chars[..index].iter().rev().find(|c| !c.is_whitespace());
    let after = chars[index + 1..].iter().find(|c| !c.is_whitespace());
    if matches!(c, '-' | '–') && before.is_some_and(char::is_ascii_digit) && after.is_some_and(char::is_ascii_digit) {
      out.push_str(" to ");
    } else {
      out.push(*c);
    }
  }
  out
}

/// Digits from `start`, with group commas dropped ("1,250"), as a number without leading zeros.
fn digits(chars: &[char], start: usize) -> (String, usize) {
  let mut index = start;
  let mut number = String::new();
  while index < chars.len() {
    if chars[index].is_ascii_digit() {
      number.push(chars[index]);
      index += 1;
    } else if chars[index] == ','
      && chars.get(index + 1..index + 4).is_some_and(|group| group.iter().all(char::is_ascii_digit))
      && !chars.get(index + 4).is_some_and(char::is_ascii_digit)
    {
      index += 1;
    } else {
      break;
    }
  }
  let trimmed = number.trim_start_matches('0');
  (if trimmed.is_empty() { "0".into() } else { trimmed.into() }, index)
}

/// The words compared: lowercase, numbers as digits, spellings and abbreviations made one way.
pub fn words(text: &str) -> Vec<String> {
  let list: Vec<String> = tokens(text)
    .into_iter()
    .map(|token| {
      let token = SHORT.iter().find(|(short, _)| *short == token).map_or(token, |(_, long)| (*long).to_string());
      SPELLINGS.iter().find(|(british, _)| *british == token).map_or(token, |(_, american)| (*american).to_string())
    })
    .collect();
  let mut list = numbers(list);
  // "am" after a time is "a.m.", read as "m" once "a" is dropped.
  for index in 1..list.len() {
    if list[index] == "am" && list[index - 1].bytes().all(|byte| byte.is_ascii_digit()) {
      list[index] = "m".into();
    }
  }
  list.into_iter().filter(|word| !FILLER.contains(&word.as_str())).collect()
}

/// How alike two words are, from 0 to 1: twice the matching characters over both lengths.
fn likeness(a: &str, b: &str) -> f64 {
  let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
  if a.is_empty() && b.is_empty() {
    return 1.0;
  }
  // Longest common subsequence, which is close to what a reader counts as the same letters.
  let mut row = vec![0usize; b.len() + 1];
  for x in &a {
    let mut diagonal = 0;
    for (j, y) in b.iter().enumerate() {
      let above = row[j + 1];
      row[j + 1] = if x == y { diagonal + 1 } else { row[j + 1].max(row[j]) };
      diagonal = above;
    }
  }
  2.0 * row[b.len()] as f64 / (a.len() + b.len()) as f64
}

fn alike(a: &str, b: &str) -> bool {
  a.chars().next() == b.chars().next() && likeness(a, b) >= ALIKE
}

/// The places where the heard words differ from the script's, ignoring spelling, spacing and how numbers are written.
pub fn differences(script: &str, heard: &str) -> Vec<Difference> {
  let script = SOUNDS.iter().fold(script.to_lowercase(), |text, sound| text.replace(sound, " "));
  let (a, b) = (words(&script), words(heard));
  let mut found = Vec::new();
  for (left, right) in changes(&a, &b) {
    // "fisher man" and "fisherman"; "20 26" and "2026".
    if left.concat() == right.concat() {
      continue;
    }
    if left.len() == right.len() && left.iter().zip(&right).all(|(x, y)| alike(x, y)) {
      continue;
    }
    found.push(Difference { script: left.join(" "), heard: right.join(" ") });
  }
  found
}

/// The runs that differ between two word lists, from a shortest edit: each a run of script words and the heard words in their place.
fn changes<'a>(a: &'a [String], b: &'a [String]) -> Vec<(Vec<&'a str>, Vec<&'a str>)> {
  // Longest common subsequence table, then a walk that groups the gaps between matches.
  let (n, m) = (a.len(), b.len());
  let mut table = vec![vec![0u32; m + 1]; n + 1];
  for i in (0..n).rev() {
    for j in (0..m).rev() {
      table[i][j] = if a[i] == b[j] { table[i + 1][j + 1] + 1 } else { table[i + 1][j].max(table[i][j + 1]) };
    }
  }
  let (mut i, mut j) = (0, 0);
  let mut runs = Vec::new();
  let mut current: (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
  while i < n || j < m {
    if i < n && j < m && a[i] == b[j] {
      if !current.0.is_empty() || !current.1.is_empty() {
        runs.push(std::mem::take(&mut current));
      }
      i += 1;
      j += 1;
    } else if j < m && (i == n || table[i][j + 1] >= table[i + 1][j]) {
      current.1.push(&b[j]);
      j += 1;
    } else {
      current.0.push(&a[i]);
      i += 1;
    }
  }
  if !current.0.is_empty() || !current.1.is_empty() {
    runs.push(current);
  }
  runs
}

#[cfg(test)]
mod tests {
  use super::*;

  fn same(script: &str, heard: &str) -> bool {
    differences(script, heard).is_empty()
  }

  #[test]
  fn numbers_agree_however_they_are_written() {
    assert!(same(
      "Dr. Smith paid $49.99 on November 25th, 2026 at 7:45 AM for 3 tickets, and 1,250 lanterns.",
      "Doctor Smith paid forty-nine dollars and ninety-nine cents on November twenty-fifth, twenty twenty-six, at seven forty-five a.m. for three tickets and one thousand two hundred and fifty lanterns."
    ));
    assert!(same("Chapter one. The morning train arrived.", "Chapter 1. The morning train arrived."));
    assert!(same("The bridge was built in 1932.", "The bridge was built in nineteen thirty-two."));
    assert!(same("The library added four hundred new books.", "The library added 400 new books."));
    assert!(same("It rose by fifteen percent.", "It rose by 15%."));
    assert!(same("Our flight leaves at 6:30.", "Our flight leaves at six thirty."));
    assert!(same("Each ticket costs $12.50.", "Each ticket costs twelve dollars fifty."));
    assert!(same("It opens at nine and closes at five.", "It opens at 9 and closes at 5."));
    assert!(same("The final score was three to two.", "The final score was 3-2."));
    assert!(same("It arrives on November 25th.", "It arrives on November 25."));
    assert!(same("We left at 7:45 AM.", "We left at seven forty five AM."));
    assert!(same("The room was €120, down from £150.50.", "The room was one hundred and twenty euros, down from £150 and fifty pence."));
    assert!(same("That was close. [Laughter] Try again.", "That was close. Try again."));
  }

  #[test]
  fn spelling_and_spacing_are_not_misreadings() {
    assert!(same("The harbour was silent.", "The harbor was silent."));
    assert!(same("The fishermen mend their nets.", "The fisher men mend their nets."));
    assert!(same("Maria arrived.", "Mariah arrived."));
  }

  #[test]
  fn hindi_marks_are_not_misreadings() {
    assert!(same(
      "आज सुबह बाज़ार में बहुत भीड़ थी, और मेरी माँ ने ताज़ी सब्ज़ियाँ खरीदीं।",
      "आज सुबह बाजार में बहुत भीड़ थी और मेरी मां ने ताजी सब्जियां खरीदी."
    ));
    assert!(!same("मेरी माँ ने सब्ज़ियाँ खरीदीं।", "मेरी बहन ने सब्ज़ियाँ खरीदीं।"));
  }

  #[test]
  fn misreadings_are_found() {
    assert_eq!(
      differences("Chapter one. The morning train arrived.", "After one, the morning train arrived."),
      vec![Difference { script: "chapter".into(), heard: "after".into() }]
    );
    assert_eq!(differences("Dr. Smith paid $49.99.", "Doctor Smith paid Bruno.").len(), 1);
    assert_eq!(
      differences("He walked home.", "And he walked home."),
      vec![Difference { script: String::new(), heard: "and".into() }]
    );
    assert_eq!(
      differences("He forgot his umbrella.", "He forgot his old umbrella."),
      vec![Difference { script: String::new(), heard: "old".into() }]
    );
    assert_eq!(
      differences("She waited for her brother.", "She waited for her."),
      vec![Difference { script: "brother".into(), heard: String::new() }]
    );
  }
}
