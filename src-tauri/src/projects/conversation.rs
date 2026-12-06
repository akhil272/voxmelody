//! Natural conversation (Phase 22, D089): a dialogue's lines are spoken together by one model, a
//! window at a time, then cut back into one take per sentence at the word times the listening
//! check finds. Takes, joins, captions and export keep working on sentences as before.

use std::ops::Range;
use std::path::PathBuf;

use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};

use super::store::{Projects, Settings, TakeInfo, Window, now_ms, run_key, take_key};
use crate::audio::{CHANNELS, wav};
use crate::listening::listener::{self, Listener};
use crate::listening::{WordTime, time_words};
use crate::models::manager::ModelManager;
use crate::models::manifest::{self, PackKind};
use crate::voice::commands::{Voicing, synthesize};
use crate::voice::engine::{Conversation, Turn, VoiceEngine};
use crate::voice::error::VoiceError;

/// The tool pack that speaks conversations.
pub const PACK: &str = "conversation";
/// Each speaker's voice is given to the conversation model as this line, spoken in that voice.
const SAMPLE_LINE: &str = "Hello, and thanks for having me. I've been looking forward to this conversation all week, \
                           so let's get started.";
/// Sentences one pass speaks at most; longer runs are split at a change of speaker.
const MAX_WINDOW_SENTENCES: usize = 12;
/// A window's audio is cut this far into the silence between two sentences, as a share of it.
const CUT_AT: f32 = 0.5;
/// The language the conversation is heard in when its voices do not say.
const DEFAULT_LANGUAGE: &str = "en";

/// The conversation model's files, so new weights render the conversation again.
pub fn model_files() -> Vec<String> {
  manifest::find(PACK).map(|pack| pack.files.iter().map(|file| file.sha256.clone()).collect()).unwrap_or_default()
}

/// Speakers one conversation holds.
pub fn speakers() -> usize {
  manifest::find(PACK).and_then(|pack| pack.conversation.as_ref()).map_or(1, |model| model.speakers as usize)
}

/// A sentence's key in Natural conversation: its key alone, marked as spoken in a conversation.
pub fn natural_key(key: &str, files: &[String]) -> String {
  let fields = serde_json::json!(["conversation", key, files]);
  hex::encode(Sha256::digest(fields.to_string().as_bytes()))
}

/// What choosing a window needs to know about a sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
  pub speaker: Option<u32>,
  /// Locked sentences never change, so a window stops at them.
  pub locked: bool,
  /// Its audio is out of date.
  pub stale: bool,
  /// Has words to say; a line such as "* * *" is spoken alone.
  pub speaks: bool,
  pub chapter: usize,
}

/// The sentences to speak together for the out-of-date sentence at `at`: the run of out-of-date
/// sentences from it, split at a change of speaker when long; an edit within one speaker's turn also
/// brings in the turns either side, so the reply around it follows the change.
pub fn window(lines: &[Line], at: usize, max_speakers: usize) -> Range<usize> {
  let fits = |index: usize| {
    let line = lines[index];
    !line.locked && line.speaks && line.chapter == lines[at].chapter
  };
  if at >= lines.len() || !fits(at) {
    return at..(at + 1).min(lines.len());
  }
  let turn_starts = |range: &Range<usize>| range.clone().skip(1).filter(|index| lines[*index].speaker != lines[index - 1].speaker).count();
  let mut end = at + 1;
  while end < lines.len() && end - at < MAX_WINDOW_SENTENCES && fits(end) && lines[end].stale {
    end += 1;
  }
  // A long run stops where a speaker's turn starts, so no turn is cut in two.
  if end < lines.len()
    && fits(end)
    && lines[end].stale
    && lines[end].speaker == lines[end - 1].speaker
    && let Some(start) = (at + 1..end).rev().find(|index| lines[*index].speaker != lines[index - 1].speaker)
  {
    end = start;
  }
  let mut start = at;
  if turn_starts(&(start..end)) == 0 {
    // The turn before: back over the rest of this speaker's lines, then the other speaker's.
    let speaker = lines[at].speaker;
    while start > 0 && fits(start - 1) && lines[start - 1].speaker == speaker && end - start < MAX_WINDOW_SENTENCES {
      start -= 1;
    }
    if start > 0 && fits(start - 1) {
      let before = lines[start - 1].speaker;
      while start > 0 && fits(start - 1) && lines[start - 1].speaker == before && end - start < MAX_WINDOW_SENTENCES {
        start -= 1;
      }
    }
    // And the turn after.
    while end < lines.len() && fits(end) && lines[end].speaker == speaker && end - start < MAX_WINDOW_SENTENCES {
      end += 1;
    }
    if end < lines.len() && fits(end) {
      let after = lines[end].speaker;
      while end < lines.len() && fits(end) && lines[end].speaker == after && end - start < MAX_WINDOW_SENTENCES {
        end += 1;
      }
    }
  }
  // No more speakers than the model holds.
  let mut speakers: Vec<Option<u32>> = Vec::new();
  for (index, line) in lines.iter().enumerate().take(end).skip(start) {
    if !speakers.contains(&line.speaker) {
      if speakers.len() == max_speakers {
        return start..index.max(at + 1);
      }
      speakers.push(line.speaker);
    }
  }
  start..end
}

/// Where each sentence's audio starts and ends in a window of `length` samples at `rate`: halfway
/// through the silence between one sentence's last word and the next one's first. `texts` are the
/// sentences, and `words` the script words of their texts joined by spaces, timed.
pub fn cuts(texts: &[&str], words: &[WordTime], length: usize, rate: u32) -> Vec<Range<usize>> {
  let mut bounds = Vec::with_capacity(texts.len());
  let mut offset = 0u32;
  for text in texts {
    let width = text.encode_utf16().count() as u32;
    let inside: Vec<&WordTime> = words.iter().filter(|word| word.from >= offset && word.from < offset + width).collect();
    bounds.push(inside.first().map(|first| first.start_ms).zip(inside.last().map(|last| last.end_ms)));
    offset += width + 1;
  }
  let total_ms = (length as u64 * 1000 / u64::from(rate.max(1))) as u32;
  // A sentence no word was found in shares the time around it by its length.
  let characters: Vec<u32> = texts.iter().map(|text| text.chars().count().max(1) as u32).collect();
  let all: u32 = characters.iter().sum();
  let mut cut_ms = vec![0u32; texts.len() + 1];
  cut_ms[texts.len()] = total_ms;
  let mut before = 0u32;
  for index in 1..texts.len() {
    let guess = (u64::from(total_ms) * u64::from(characters[..index].iter().sum::<u32>()) / u64::from(all.max(1))) as u32;
    let cut = match (bounds[index - 1], bounds[index]) {
      (Some((_, end)), Some((start, _))) if start >= end => end + ((start - end) as f32 * CUT_AT) as u32,
      (Some((_, end)), Some((start, _))) => (end + start) / 2,
      (Some((_, end)), None) => end.max(guess),
      (None, Some((start, _))) => start.min(guess),
      (None, None) => guess,
    };
    before = cut.clamp(before, total_ms);
    cut_ms[index] = before;
  }
  let sample = |ms: u32| ((u64::from(ms) * u64::from(rate) / 1000) as usize).min(length);
  cut_ms.windows(2).map(|pair| sample(pair[0])..sample(pair[1])).collect()
}

/// The speakers of a window in the order they first speak, and each line's turn.
fn turns(lines: &[(Option<u32>, String)]) -> (Vec<Option<u32>>, Vec<Turn>) {
  let mut speakers: Vec<Option<u32>> = Vec::new();
  let mut turns: Vec<Turn> = Vec::new();
  let mut last = None;
  for (speaker, text) in lines {
    let number = speakers.iter().position(|known| known == speaker).unwrap_or_else(|| {
      speakers.push(*speaker);
      speakers.len() - 1
    }) as u32;
    match turns.last_mut() {
      Some(turn) if last == Some(number) => {
        turn.text.push(' ');
        turn.text.push_str(text);
      }
      _ => turns.push(Turn { speaker: number, text: text.clone() }),
    }
    last = Some(number);
  }
  (speakers, turns)
}

/// The sentences of a project as a window is chosen from them.
pub fn lines(project: &super::store::Project) -> Vec<Line> {
  let stale: std::collections::HashSet<usize> = project.out_of_date().into_iter().map(|(index, _)| index).collect();
  let starts: Vec<usize> = project.chapter_starts().into_iter().map(|(index, _)| index).collect();
  project
    .sentences
    .iter()
    .enumerate()
    .map(|(index, sentence)| Line {
      speaker: sentence.speaker,
      locked: sentence.own.locked.is_some(),
      stale: stale.contains(&index),
      speaks: sentence.text.chars().any(char::is_alphanumeric),
      chapter: starts.iter().filter(|first| **first <= index).count(),
    })
    .collect()
}

/// A speaker's voice as a sample the conversation model can follow: the sample line spoken in it,
/// kept with the project's takes and made again only when the voice changes.
async fn sample(app: &AppHandle, project: &str, settings: &Settings) -> Result<PathBuf, VoiceError> {
  let voice = Settings { delivery: None, ..settings.clone() };
  let key = hex::encode(Sha256::digest(format!("sample:{}", take_key(SAMPLE_LINE, &voice)).as_bytes()));
  let path = app.state::<Projects>().take_path(project, &key).map_err(|_| VoiceError::Output)?;
  if tokio::fs::try_exists(&path).await.unwrap_or(false) {
    return Ok(path);
  }
  let partial = path.with_extension("part");
  let voicing =
    Voicing { model: &voice.model, voice: &voice.voice, speed: voice.speed, pause: 1.0, threads: 0, steps: voice.steps, delivery: None };
  synthesize(app, &voicing, SAMPLE_LINE, &partial, |_| {}).await?;
  tokio::fs::rename(&partial, &path).await.map_err(|_| VoiceError::Output)?;
  Ok(path)
}

/// Speaks the sentences in `range` as one conversation and gives each its new take, cut from it.
pub async fn render_window(app: &AppHandle, id: &str, range: Range<usize>, report: impl Fn(f32)) -> Result<(), VoiceError> {
  let projects = app.state::<Projects>();
  let project = projects.load(id).map_err(|_| VoiceError::Request)?;
  let (dir, pack) = app.state::<ModelManager>().installed(PACK, PackKind::Tool).await.ok_or(VoiceError::NotInstalled)?;
  let model = pack.conversation.as_ref().ok_or(VoiceError::NotInstalled)?;
  let sentences: Vec<_> = project.sentences[range.clone()].to_vec();
  let keys: Vec<String> = project.keys()[range.clone()].to_vec();
  let spoken: Vec<(Option<u32>, String)> =
    sentences.iter().map(|sentence| (sentence.speaker, project.spoken(&sentence.text))).collect();
  let (speakers, turns) = turns(&spoken);
  // Each speaker's sample is spoken first, in their own voice.
  let mut samples = Vec::with_capacity(speakers.len());
  for speaker in &speakers {
    samples.push(sample(app, id, &project.voice_of(*speaker)).await?);
  }
  report(0.1);
  let work = samples.first().and_then(|path| path.parent()).ok_or(VoiceError::Output)?.to_path_buf();
  let first = project.voice_of(speakers[0]);
  let language = listener::language(app, &first.model, &first.voice).unwrap_or_else(|| DEFAULT_LANGUAGE.into());
  let seed = u64::from(rand_seed());
  let conversation =
    Conversation { dir: &dir, work: &work, model, samples: &samples, cpu_only: crate::preferences::read(app).avoid_graphics, seed };
  let plan = crate::load::current(app);
  let (audio, rate) =
    app.state::<VoiceEngine>().converse(&conversation, &turns, plan, |value| report(0.1 + value * 0.75)).await?;
  // Where each sentence is, from when its words are heard.
  let texts: Vec<&str> = spoken.iter().map(|(_, text)| text.as_str()).collect();
  let heard = app.state::<Listener>().time(app, &work, &audio, rate, &language).await.map_err(|code| {
    if code == "notInstalled" { VoiceError::NotInstalled } else { VoiceError::Engine }
  })?;
  let duration_ms = (audio.len() as u64 * 1000 / u64::from(rate)) as u32;
  let words = time_words(&texts.join(" "), &heard, duration_ms);
  let pieces = cuts(&texts, &words, audio.len(), rate);
  report(0.95);
  let window = Window { id: format!("{:x}", now_ms()), first: sentences[0].id, last: sentences[sentences.len() - 1].id };
  let mut fresh = Vec::with_capacity(sentences.len());
  for ((sentence, key), piece) in sentences.iter().zip(&keys).zip(pieces) {
    let mono = &audio[piece];
    let stereo: Vec<f32> = mono.iter().flat_map(|sample| [*sample; CHANNELS]).collect();
    let run = project.next_run(key);
    let take = run_key(key, run);
    let path = projects.take_path(id, &take).map_err(|_| VoiceError::Output)?;
    wav::write(&path, &stereo, rate).map_err(|_| VoiceError::Output)?;
    let info = TakeInfo {
      duration_ms: mono.len() as u64 * 1000 / u64::from(rate),
      created_ms: now_ms(),
      peaks: wav::peaks(mono, super::render::TAKE_BARS),
      base: if run == 0 { String::new() } else { key.clone() },
      run,
      text: sentence.text.clone(),
      settings: Some(project.settings_of(sentence)),
      window: Some(window.clone()),
      ..TakeInfo::default()
    };
    fresh.push((sentence.id, take, info));
  }
  projects
    .change(id, |project| {
      for (sentence, take, info) in fresh {
        project.add_take(sentence, &take, info, true);
      }
    })
    .map_err(|_| VoiceError::Output)?;
  Ok(())
}

/// A new seed for each pass, so New take gives a different reading.
fn rand_seed() -> u32 {
  let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |age| age.subsec_nanos());
  nanos & 0x7fff_ffff
}

#[cfg(test)]
mod tests {
  use super::*;

  fn line(speaker: u32) -> Line {
    Line { speaker: Some(speaker), locked: false, stale: false, speaks: true, chapter: 0 }
  }

  /// A two-speaker podcast: turns of two lines each, A A B B A A B B.
  fn podcast() -> Vec<Line> {
    [0, 0, 1, 1, 0, 0, 1, 1].into_iter().map(line).collect()
  }

  #[test]
  fn an_edit_brings_in_the_turns_either_side() {
    let mut lines = podcast();
    lines[4].stale = true;
    assert_eq!(window(&lines, 4, 4), 2..8);
    // The first turn has none before it.
    let mut first = podcast();
    first[0].stale = true;
    assert_eq!(window(&first, 0, 4), 0..4);
  }

  #[test]
  fn a_lock_splits_the_window() {
    let mut lines = podcast();
    lines[4].stale = true;
    lines[3].locked = true;
    lines[7].locked = true;
    assert_eq!(window(&lines, 4, 4), 4..7);
    // A locked sentence is spoken alone.
    assert_eq!(window(&lines, 3, 4), 3..4);
  }

  #[test]
  fn a_first_render_takes_whole_turns_up_to_the_limit() {
    let mut lines: Vec<Line> = (0..20).map(|index| line((index / 3 % 2) as u32)).collect();
    lines.iter_mut().for_each(|line| line.stale = true);
    let first = window(&lines, 0, 4);
    // 12 would cut a turn; it stops where the fifth turn starts.
    assert_eq!(first, 0..12);
    let mut long: Vec<Line> = (0..20).map(|index| line((index / 5 % 2) as u32)).collect();
    long.iter_mut().for_each(|line| line.stale = true);
    assert_eq!(window(&long, 0, 4), 0..10);
  }

  #[test]
  fn stops_at_chapters_silent_lines_and_extra_speakers() {
    let mut lines = podcast();
    lines.iter_mut().for_each(|line| line.stale = true);
    lines[4].chapter = 1;
    assert_eq!(window(&lines, 0, 4), 0..4);
    let mut quiet = podcast();
    quiet.iter_mut().for_each(|line| line.stale = true);
    quiet[2].speaks = false;
    assert_eq!(window(&quiet, 0, 4), 0..2);
    let mut crowd: Vec<Line> = (0..6).map(line).collect();
    crowd.iter_mut().for_each(|line| line.stale = true);
    assert_eq!(window(&crowd, 0, 4), 0..4);
  }

  #[test]
  fn cuts_halfway_through_the_silence_between_sentences() {
    let texts = ["Hello there.", "Hi."];
    // "Hello" 0-400 ms, "there." 400-800, then "Hi." 1200-1500, in 2 s at 1 kHz.
    let words = [
      WordTime { from: 0, to: 5, start_ms: 0, end_ms: 400 },
      WordTime { from: 6, to: 12, start_ms: 400, end_ms: 800 },
      WordTime { from: 13, to: 16, start_ms: 1200, end_ms: 1500 },
    ];
    assert_eq!(cuts(&texts, &words, 2000, 1000), [0..1000, 1000..2000]);
    // Without word times the sentences share the audio by length.
    assert_eq!(cuts(&texts, &[], 1500, 1000), [0..1200, 1200..1500]);
  }

  #[test]
  fn turns_join_a_speakers_lines_and_number_speakers_in_order() {
    let lines = [(Some(7), "A.".to_string()), (Some(7), "B.".to_string()), (Some(2), "C.".to_string()), (Some(7), "D.".to_string())];
    let (speakers, turns) = turns(&lines);
    assert_eq!(speakers, [Some(7), Some(2)]);
    let said: Vec<(u32, &str)> = turns.iter().map(|turn| (turn.speaker, turn.text.as_str())).collect();
    assert_eq!(said, [(0, "A. B."), (1, "C."), (0, "D.")]);
  }

  #[test]
  fn natural_keys_differ_from_sentence_keys() {
    let files = vec!["abc".to_string()];
    assert_ne!(natural_key("key", &files), "key");
    assert_ne!(natural_key("key", &files), natural_key("key", &[]));
  }
}
