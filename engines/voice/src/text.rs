#[path = "../../../shared/abbreviations.rs"]
mod abbreviations;
use abbreviations::ENGLISH_ABBREVIATIONS;

pub fn is_english(language: &str) -> bool {
  language == "en" || language.starts_with("en-")
}

/// Cleans text so the speech library reads every word.
pub fn prepare(text: &str, language: &str) -> String {
  let clean: String = text
    .chars()
    .map(|c| match c {
      '\u{2018}' | '\u{2019}' => '\'',
      '\u{201c}' | '\u{201d}' => '"',
      '\u{2013}' | '\u{2014}' => ',',
      '\n' => '\n',
      c if c.is_control() || c.is_whitespace() => ' ',
      c => c,
    })
    .collect();
  clean
    .lines()
    .map(|line| prepare_line(line, language))
    .filter(|line| !line.is_empty())
    .collect::<Vec<_>>()
    .join(" ")
}

fn prepare_line(line: &str, language: &str) -> String {
  let words: Vec<&str> = line.split_whitespace().collect();
  let mut spoken: Vec<String> = Vec::with_capacity(words.len());
  for (index, word) in words.iter().enumerate() {
    spoken.push(if is_english(language) { expand(word, index + 1 == words.len()) } else { (*word).into() });
  }
  let mut line = spoken.join(" ");
  // Keeps headings and list items from running into the next line.
  if line.chars().next_back().is_some_and(char::is_alphanumeric) {
    line.push('.');
  }
  line
}

fn expand(word: &str, ends_line: bool) -> String {
  let start = word.find(char::is_alphanumeric).unwrap_or(0);
  let (prefix, core) = word.split_at(start);
  for (short, long) in ENGLISH_ABBREVIATIONS {
    if let Some(rest) = core.strip_prefix(short).filter(|rest| !rest.starts_with(char::is_alphanumeric)) {
      let stop = if ends_line && rest.is_empty() { "." } else { "" };
      return format!("{prefix}{long}{rest}{stop}");
    }
  }
  word.into()
}

/// "$49.99" as "49 dollars 99" and "$6" as "6 dollars": models read the sign as "dollar" before
/// the number and the cents as a decimal, as the listening check heard (Phase 19).
pub fn spell_prices(text: &str) -> String {
  text.split(' ').map(|word| spell_price(word).unwrap_or_else(|| word.into())).collect::<Vec<_>>().join(" ")
}

fn spell_price(word: &str) -> Option<String> {
  let (prefix, amount) = word.split_once('$')?;
  let digits = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
  let Some((whole, rest)) = amount.split_once('.').filter(|(_, rest)| rest.starts_with(|c: char| c.is_ascii_digit())) else {
    // Whole dollars, with any closing punctuation kept: "$6," and "($20)".
    let end = amount.find(|c: char| !c.is_ascii_digit() && c != ',').unwrap_or(amount.len());
    let (whole, suffix) = amount.split_at(end);
    let is_price = prefix.chars().all(|c| !c.is_alphanumeric())
      && digits(&whole.replace(',', ""))
      && !whole.ends_with(',')
      && !suffix.starts_with(char::is_alphanumeric);
    return is_price.then(|| format!("{prefix}{whole} dollars{suffix}"));
  };
  let (cents, suffix) = rest.split_at_checked(2)?;
  // "$1.2345" and "$2.50M" are not prices in cents.
  let is_price = prefix.chars().all(|c| !c.is_alphanumeric())
    && digits(&whole.replace(',', ""))
    && digits(cents)
    && !suffix.starts_with(char::is_alphanumeric);
  is_price.then(|| format!("{prefix}{whole} dollars {cents}{suffix}"))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn english(text: &str) -> String {
    prepare(text, "en-us")
  }

  #[test]
  fn expands_abbreviations() {
    assert_eq!(english("Dr. Smith (Mr. Jones) vs. cats, etc."), "Doctor Smith (Mister Jones) versus cats, et cetera.");
    assert_eq!(english("e.g., tea"), "for example, tea.");
    assert_eq!(english("The end etc.\nNext"), "The end et cetera. Next.");
  }

  #[test]
  fn leaves_other_words_and_languages_alone() {
    assert_eq!(english("Mr.Big Drive. $49.99"), "Mr.Big Drive. $49.99.");
    assert_eq!(prepare("El Dr. Niño", "es"), "El Dr. Niño.");
  }

  #[test]
  fn removes_control_characters_and_smart_punctuation() {
    assert_eq!(english("it\u{2019}s\0 \u{201c}fine\u{201d}\t\r\nok!"), "it's \"fine\" ok!");
    assert_eq!(english(" \n\0 "), "");
  }

  #[test]
  fn separates_headings() {
    assert_eq!(english("Chapter One\n\nIt began"), "Chapter One. It began.");
  }

  #[test]
  fn spells_prices() {
    assert_eq!(spell_prices("Now ($49.99), was $1,200.50."), "Now (49 dollars 99), was 1,200 dollars 50.");
    assert_eq!(spell_prices("$20 each, $6. ($1,500)"), "20 dollars each, 6 dollars. (1,500 dollars)");
    for other in ["$2.50M", "$1.2345", "US$4.50", "$.50", "a$b.cd", "$é.éé", "$20M", "$"] {
      assert_eq!(spell_prices(other), other);
    }
  }
}
