//! Writes numbers the way they are said, for models that misread digits. English only; anything
//! not recognised is left as written.

use std::borrow::Cow;

const UNITS: [&str; 20] = [
  "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen",
  "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
const SCALES: [(u64, &str); 3] = [(1_000_000_000, "billion"), (1_000_000, "million"), (1_000, "thousand")];
const ORDINALS: [(&str, &str); 7] = [
  ("one", "first"),
  ("two", "second"),
  ("three", "third"),
  ("five", "fifth"),
  ("eight", "eighth"),
  ("nine", "ninth"),
  ("twelve", "twelfth"),
];
const FRACTIONS: [(&str, &str); 5] =
  [("1/2", "one half"), ("1/3", "one third"), ("2/3", "two thirds"), ("1/4", "one quarter"), ("3/4", "three quarters")];
/// A currency's sign, one and many of it, and one and many of its hundredths.
const CURRENCIES: [(char, [&str; 4]); 3] = [
  ('$', ["dollar", "dollars", "cent", "cents"]),
  ('£', ["pound", "pounds", "penny", "pence"]),
  ('€', ["euro", "euros", "cent", "cents"]),
];
/// Larger numbers are left as written.
const LARGEST: u64 = 999_999_999_999;

/// The text as a model reads it best. Phonon misreads only euros and fractions; Ming misreads
/// dates, times and prices too.
pub fn prepare<'a>(family: &str, language: &str, text: &'a str) -> Cow<'a, str> {
  let every = match family {
    "ming3_tts" => true,
    "gradium_phonon" => false,
    _ => return Cow::Borrowed(text),
  };
  if !language.starts_with("en") {
    return Cow::Borrowed(text);
  }
  let words: Vec<&str> = text.split(' ').collect();
  let spelled = words.iter().enumerate().map(|(index, word)| {
    let after_number = index > 0 && !words[index - 1].is_empty() && words[index - 1].bytes().all(|byte| byte.is_ascii_digit());
    let before_noon = words.get(index + 1).is_some_and(|next| is_half_of_day(next));
    spell(word, after_number, before_noon, every).map_or(Cow::Borrowed(*word), Cow::Owned)
  });
  Cow::Owned(spelled.collect::<Vec<_>>().join(" "))
}

fn is_half_of_day(word: &str) -> bool {
  let letters: String = word.chars().filter(|c| c.is_alphanumeric()).collect();
  letters.eq_ignore_ascii_case("am") || letters.eq_ignore_ascii_case("pm")
}

/// One word with its punctuation kept, or none when it is read well as written.
fn spell(word: &str, after_number: bool, before_noon: bool, every: bool) -> Option<String> {
  let is_core = |c: char| c.is_alphanumeric() || c == '%' || CURRENCIES.iter().any(|(sign, _)| *sign == c);
  let start = word.find(is_core)?;
  let (last, end) = word.char_indices().rfind(|(_, c)| is_core(*c)).map(|(at, c)| (at, at + c.len_utf8()))?;
  let (prefix, core, suffix) = (&word[..start], &word[start..end.max(last)], &word[end..]);
  // A minus sign or a leading point belongs to the number, which is then left alone.
  if prefix.ends_with(['-', '.', '−']) {
    return None;
  }
  let said = if let Some((_, said)) = FRACTIONS.iter().find(|(written, _)| *written == core) {
    Some(if after_number { format!("and {said}") } else { (*said).to_string() })
  } else if core.starts_with('€') || (every && core.starts_with(['$', '£'])) {
    price(core)
  } else if every {
    time(core, before_noon).or_else(|| ordinal(core)).or_else(|| plain(core))
  } else {
    None
  }?;
  Some(format!("{prefix}{said}{suffix}"))
}

fn price(core: &str) -> Option<String> {
  let sign = core.chars().next()?;
  let (_, [one, many, small, smalls]) = CURRENCIES.iter().find(|(symbol, _)| *symbol == sign)?;
  let amount = &core[sign.len_utf8()..];
  let (whole, part) = amount.split_once('.').map_or((amount, None), |(whole, part)| (whole, Some(part)));
  let whole = grouped(whole)?;
  let large = format!("{} {}", number(whole), if whole == 1 { one } else { many });
  match part {
    None | Some("00") => Some(large),
    Some(part) if part.len() == 2 => {
      let cents = digits(part)?;
      let small = format!("{} {}", number(cents), if cents == 1 { small } else { smalls });
      Some(if whole == 0 { small } else { format!("{large} and {small}") })
    }
    Some(_) => None,
  }
}

/// "7:45" as "seven forty-five", also with "am" or "pm" joined to it.
fn time(core: &str, before_noon: bool) -> Option<String> {
  let lower = core.to_ascii_lowercase();
  let joined = lower.strip_suffix("am").map(|rest| (rest, "A M")).or_else(|| lower.strip_suffix("pm").map(|rest| (rest, "P M")));
  let (clock, half) = joined.map_or((core, None), |(rest, half)| (rest, Some(half)));
  let said = match clock.split_once(':') {
    Some((hour, minute)) if minute.len() == 2 => {
      let (hour, minute) = (digits(hour).filter(|hour| *hour < 24)?, digits(minute).filter(|minute| *minute < 60)?);
      match minute {
        0 if half.is_some() || before_noon => number(hour),
        0 => format!("{} o'clock", number(hour)),
        1..=9 => format!("{} oh {}", number(hour), number(minute)),
        _ => format!("{} {}", number(hour), number(minute)),
      }
    }
    Some(_) => return None,
    // "5pm"; a plain number is not a time.
    None => {
      half?;
      number(digits(clock).filter(|hour| (1..=12).contains(hour))?)
    }
  };
  Some(half.map_or(said.clone(), |half| format!("{said} {half}")))
}

/// "25th" as "twenty-fifth".
fn ordinal(core: &str) -> Option<String> {
  let ending = core.len().checked_sub(2).filter(|at| core.is_char_boundary(*at))?;
  if !["st", "nd", "rd", "th"].contains(&&core[ending..]) {
    return None;
  }
  let said = number(grouped(&core[..ending])?);
  let split = said.rfind([' ', '-']).map_or(0, |at| at + 1);
  let (rest, last) = said.split_at(split);
  let last = if let Some((_, ordinal)) = ORDINALS.iter().find(|(name, _)| *name == last) {
    (*ordinal).to_string()
  } else if let Some(stem) = last.strip_suffix('y') {
    format!("{stem}ieth")
  } else {
    format!("{last}th")
  };
  Some(format!("{rest}{last}"))
}

/// Whole numbers, decimals, percentages and years.
fn plain(core: &str) -> Option<String> {
  let (amount, percent) = core.strip_suffix('%').map_or((core, ""), |amount| (amount, " percent"));
  if let Some((whole, part)) = amount.split_once('.') {
    digits(part)?;
    let part: Vec<&str> = part.bytes().map(|digit| UNITS[usize::from(digit - b'0')]).collect();
    return Some(format!("{} point {}{percent}", number(grouped(whole)?), part.join(" ")));
  }
  let value = grouped(amount)?;
  // Codes such as "007" keep their digits.
  if amount.len() > 1 && amount.starts_with('0') {
    return None;
  }
  let said = if percent.is_empty() && amount.len() == 4 && (1100..=2099).contains(&value) { year(value) } else { number(value) };
  Some(format!("{said}{percent}"))
}

fn year(value: u64) -> String {
  let (century, rest) = (value / 100, value % 100);
  match rest {
    _ if (2000..2010).contains(&value) => number(value),
    0 => format!("{} hundred", number(century)),
    1..=9 => format!("{} oh {}", number(century), number(rest)),
    _ => format!("{} {}", number(century), number(rest)),
  }
}

/// ASCII digits alone.
fn digits(text: &str) -> Option<u64> {
  let valid = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
  valid.then(|| text.parse().ok()).flatten().filter(|value| *value <= LARGEST)
}

/// Digits, with commas between groups of three allowed.
fn grouped(text: &str) -> Option<u64> {
  let mut groups = text.split(',');
  let first = groups.next()?;
  let rest: Vec<&str> = groups.collect();
  if rest.iter().any(|group| group.len() != 3) || (!rest.is_empty() && first.len() > 3) {
    return None;
  }
  digits(&format!("{first}{}", rest.concat()))
}

fn number(value: u64) -> String {
  let index = |value: u64| usize::try_from(value).unwrap_or_default();
  if value < 20 {
    return UNITS[index(value)].into();
  }
  if value < 100 {
    let ten = TENS[index(value / 10)];
    return if value.is_multiple_of(10) { ten.into() } else { format!("{ten}-{}", UNITS[index(value % 10)]) };
  }
  if value < 1000 {
    let hundreds = format!("{} hundred", UNITS[index(value / 100)]);
    return if value.is_multiple_of(100) { hundreds } else { format!("{hundreds} and {}", number(value % 100)) };
  }
  let (size, name) = SCALES.into_iter().find(|(size, _)| value >= *size).unwrap_or((1_000, "thousand"));
  let (whole, rest) = (format!("{} {name}", number(value / size)), value % size);
  match rest {
    0 => whole,
    1..100 => format!("{whole} and {}", number(rest)),
    _ => format!("{whole} {}", number(rest)),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn ming(text: &str) -> String {
    prepare("ming3_tts", "en-us", text).into_owned()
  }

  #[test]
  fn spells_dates_times_and_prices() {
    assert_eq!(
      ming("On November 25th, 2026, at 7:45 AM."),
      "On November twenty-fifth, twenty twenty-six, at seven forty-five AM."
    );
    assert_eq!(ming("It costs $49.99 now, or $6 for students."), "It costs forty-nine dollars and ninety-nine cents now, or six dollars for students.");
    assert_eq!(ming("(£1.01) €120, $0.50"), "(one pound and one penny) one hundred and twenty euros, fifty cents");
    assert_eq!(ming("7:00 7:00 PM 7:05 5pm 9:30am"), "seven o'clock seven PM seven oh five five P M nine thirty A M");
    assert_eq!(ming("1st 2nd 12th 20th 101st"), "first second twelfth twentieth one hundred and first");
  }

  #[test]
  fn spells_numbers_and_years() {
    assert_eq!(ming("1,250 tickets, 12.5% more than in 1999."), "one thousand two hundred and fifty tickets, twelve point five percent more than in nineteen ninety-nine.");
    assert_eq!(ming("1900 1905 2000 2006 1066"), "nineteen hundred nineteen oh five two thousand two thousand and six one thousand and sixty-six");
    assert_eq!(ming("Add 1 1/2 cups and 3/4 more"), "Add one and one half cups and three quarters more");
    assert_eq!(ming("3,000,001"), "three million and one");
  }

  #[test]
  fn leaves_other_text_alone() {
    let kept = "221B 555-0142 007 -5 .5 1,25 25:99 MP3 $20M US$4 v1.2.3 [Laughter] café é 9999999999999";
    assert_eq!(ming(kept), kept);
    assert_eq!(prepare("ming3_tts", "de", "Um 7:45"), "Um 7:45");
    assert_eq!(prepare("zonos3", "en-us", "At 7:45"), "At 7:45");
  }

  #[test]
  fn phonon_needs_only_euros_and_fractions() {
    let said = prepare("gradium_phonon", "en-gb", "€120, £150 and 1/2 cup at 7:45 in 2026");
    assert_eq!(said, "one hundred and twenty euros, £150 and one half cup at 7:45 in 2026");
  }
}
