//! A recording that is still being made. The app writes it to a file and says when there is more.

use std::sync::mpsc::Receiver;
use std::time::Instant;

use tinyasr::{DEFAULT_CONTEXT_SCORE, Options, Session, lid};

use crate::audio::{Audio, RATE};
use crate::protocol::{Code, Event, Live, Request, emit, heard};
use crate::recogniser::{Recogniser, phrases};

const PIECE: usize = RATE;
/// Seconds of speech after which the language is checked again; later answers are better.
const CHECKS: [f32; 5] = [1.0, 2.0, 5.0, 10.0, 20.0];
/// The language model hears 30 seconds; a little more leaves room for pauses.
const KEPT: usize = 45 * RATE;

/// How sure the language must be before switching, given how much speech was heard.
fn minimum(speech_seconds: f32) -> f32 {
  match speech_seconds {
    seconds if seconds < 2.0 => 0.85,
    seconds if seconds < 5.0 => 0.75,
    _ => 0.6,
  }
}

/// Listens for the language until enough speech was heard.
struct Ear<'a> {
  detector: Option<&'a lid::Model>,
  languages: &'a [&'a str],
  /// The start of the recording.
  start: Vec<f32>,
  done: usize,
}

impl Ear<'_> {
  /// Another language than `current`, once it is sure. `from` is where the samples start in the
  /// recording, which is read again from the beginning after a switch.
  fn hear(&mut self, samples: &[f32], from: usize, current: &str) -> Option<String> {
    let detector = self.detector.filter(|_| self.done < CHECKS.len())?;
    let fresh = samples.get(self.start.len().checked_sub(from)?..)?;
    if fresh.is_empty() || self.start.len() >= KEPT {
      return None;
    }
    self.start.extend(fresh);
    // Silence is cheap to rule out before the speech is measured.
    if (self.start.len() as f32) < CHECKS[self.done] * RATE as f32 {
      return None;
    }
    let speech = detector.speech(&self.start)?.len() as f32 / RATE as f32;
    if speech < CHECKS[self.done] {
      return None;
    }
    while self.done < CHECKS.len() && CHECKS[self.done] <= speech {
      self.done += 1;
    }
    let (language, probability) = detector.detect(&self.start, self.languages)?;
    (probability >= minimum(speech) && !language.eq_ignore_ascii_case(current)).then_some(language)
  }
}

enum Step {
  More,
  Finish,
}

/// Waits for the next step; several "more" in a row are one.
fn next(requests: &Receiver<String>) -> Result<Step, Code> {
  let parse = |line: String| match serde_json::from_str(&line) {
    Ok(Request::More) => Ok(Step::More),
    Ok(Request::Finish) => Ok(Step::Finish),
    _ => Err(Code::Request),
  };
  let mut step = parse(requests.recv().map_err(|_| Code::Request)?)?;
  while matches!(step, Step::More) {
    let Ok(line) = requests.try_recv() else { break };
    step = parse(line)?;
  }
  Ok(step)
}

fn report(events: Vec<tinyasr::Event>) {
  for event in events {
    match event {
      tinyasr::Event::Commit(words) => emit(&Event::Words { words: heard(words) }),
      tinyasr::Event::Partial { mut open, tail } => {
        open.extend(tail);
        emit(&Event::Partial { words: heard(open) });
      }
      // Only sent with a paragraph model, which live text does without.
      tinyasr::Event::Replace(_) | tinyasr::Event::Eou { .. } => {}
    }
  }
}

pub fn run(recogniser: &mut Recogniser, request: &Live, requests: &Receiver<String>) -> Result<(), Code> {
  let mut audio = Audio::open(&request.audio)?;
  let languages: Vec<&str> = request.packs.iter().flat_map(|pack| &pack.languages).map(String::as_str).collect();
  let detector = match &request.detector {
    Some(path) if languages.len() > 1 => Some(recogniser.detector(path, &request.vad, request.threads)?),
    _ => None,
  };
  let mut ear = Ear { detector: detector.as_deref(), languages: &languages, start: Vec::new(), done: 0 };
  let mut language = request.language.clone();
  let mut finishing = false;
  'language: loop {
    let pack = request.packs.iter().find(|pack| pack.languages.iter().any(|code| code.eq_ignore_ascii_case(&language)));
    let models = recogniser.models(&pack.ok_or(Code::Request)?.model, &request.vad, None, request.threads)?;
    let started = Instant::now();
    let options = Options { clock: Some(Box::new(move || started.elapsed().as_secs_f64())), ..Options::default() };
    let mut session = Session::new(&models, &language, options).map_err(|_| Code::Request)?;
    session.set_context_phrases(&phrases(&request.vocabulary), DEFAULT_CONTEXT_SCORE);
    // Tells the app which language the first words are in, and clears them after a switch.
    emit(&Event::Restart { language: &language });
    loop {
      loop {
        let from = audio.position();
        let piece = audio.next(PIECE)?;
        if piece.is_empty() {
          break;
        }
        if let Some(heard) = ear.hear(&piece, from, &language) {
          language = heard;
          audio.rewind()?;
          continue 'language;
        }
        report(session.push(&piece));
      }
      if finishing {
        report(session.finish());
        return Ok(());
      }
      finishing = matches!(next(requests)?, Step::Finish);
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn needs_less_certainty_with_more_speech() {
    assert_eq!([1.0, 2.0, 4.9, 5.0, 20.0].map(minimum), [0.85, 0.75, 0.75, 0.6, 0.6]);
  }

  #[test]
  fn joins_steps_and_stops_at_finish() {
    let (sender, requests) = std::sync::mpsc::channel();
    for op in ["more", "more", "finish", "more"] {
      sender.send(format!("{{\"op\":\"{op}\"}}")).unwrap();
    }
    assert!(matches!(next(&requests), Ok(Step::Finish)));
    assert!(matches!(next(&requests), Ok(Step::More)));
    sender.send("{}".into()).unwrap();
    assert!(next(&requests).is_err());
  }
}
